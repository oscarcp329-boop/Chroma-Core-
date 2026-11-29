//! Device engine: owns the OpenRGB connection, the device list, and the
//! render loop that turns the [`LightingState`] into real LED updates.
//!
//! Safety rules enforced here:
//! * Only documented OpenRGB SDK commands are sent.
//! * Every command is validated against what the device reported
//!   (LED counts, zone sizes, mode indexes, speed/brightness ranges).
//! * The state each device had when first seen is kept as a recovery
//!   snapshot and can be restored at any time (and on exit, if enabled).
//! * Nothing is persisted to device flash unless the user explicitly
//!   asks for "Save to device".

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chroma_effects::{EffectInstance, EffectSpec, FrameInput, Layout, Requirement, Rgb};
use openrgb_sdk::{mode_flags, Client, Color, ColorMode, ConnectOptions, Mode, Notification};
use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, watch, Notify};

use crate::audio::AudioHub;
use crate::device::{build_layout, Compatibility, DeviceInfo};
use crate::lighting::{DeviceAssignment, HardwareModeSettings, LightingState};
use crate::monitor::MonitorHub;
use crate::plugins::PluginManager;
use crate::screen::ScreenHub;
use crate::store::Store;
use crate::{EngineError, Result};

// ---------------------------------------------------------------------------
// Public types

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EngineSettings {
    pub host: String,
    pub port: u16,
    pub client_name: String,
    pub auto_connect: bool,
    /// Render loop rate (10..60).
    pub fps: u32,
    /// Per-device rate limits for slow buses (device key -> fps).
    pub device_fps: BTreeMap<String, u32>,
    pub restore_on_exit: bool,
}

impl Default for EngineSettings {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".into(),
            port: openrgb_sdk::DEFAULT_PORT,
            client_name: "CHROMA CORE".into(),
            auto_connect: true,
            fps: 30,
            device_fps: BTreeMap::new(),
            restore_on_exit: false,
        }
    }
}

impl EngineSettings {
    pub fn validated(mut self) -> Result<Self> {
        self.host = self.host.trim().to_string();
        if self.host.is_empty() || self.host.len() > 253 || self.host.contains(char::is_whitespace) {
            return Err(EngineError::Invalid("invalid host".into()));
        }
        if self.port == 0 {
            return Err(EngineError::Invalid("invalid port".into()));
        }
        self.client_name = self.client_name.chars().filter(|c| !c.is_control()).take(64).collect();
        if self.client_name.is_empty() {
            self.client_name = "CHROMA CORE".into();
        }
        self.fps = self.fps.clamp(10, 60);
        for v in self.device_fps.values_mut() {
            *v = (*v).clamp(1, 60);
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum ConnectionStatus {
    Disconnected,
    #[serde(rename_all = "camelCase")]
    Connecting { address: String, attempt: u32 },
    #[serde(rename_all = "camelCase")]
    Connected { address: String, protocol: u32 },
    #[serde(rename_all = "camelCase")]
    Error { address: String, message: String, retry_in_ms: Option<u64> },
}

/// How a device is currently being driven.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Drive {
    Unmanaged,
    GlobalSync,
    Effect,
    Static,
    HardwareMode,
    Off,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceView {
    #[serde(flatten)]
    pub info: DeviceInfo,
    pub drive: Drive,
    pub status: Option<String>,
    pub has_recovery: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceFrame {
    pub key: String,
    pub colors: Vec<[u8; 3]>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", content = "payload", rename_all = "camelCase")]
pub enum EngineEvent {
    Status(ConnectionStatus),
    DevicesChanged,
    LightingChanged { active_profile: Option<String> },
    Frames(Vec<DeviceFrame>),
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoverySnapshot {
    pub name: String,
    pub active_mode: i32,
    pub mode: Option<Mode>,
    pub colors: Vec<Color>,
}

// ---------------------------------------------------------------------------
// Internals

struct Renderer {
    current: EffectInstance,
    previous: Option<(EffectInstance, Instant, Duration)>,
    scratch: Vec<Rgb>,
}

impl Renderer {
    fn render(&mut self, input: &FrameInput, layout: &Layout, out: &mut [Rgb]) {
        self.current.render(input, layout, out);
        if let Some((prev, start, dur)) = &mut self.previous {
            let t = start.elapsed().as_secs_f32() / dur.as_secs_f32().max(0.001);
            if t >= 1.0 {
                self.previous = None;
            } else {
                self.scratch.resize(out.len(), Rgb::BLACK);
                prev.render(input, layout, &mut self.scratch);
                for (o, p) in out.iter_mut().zip(&self.scratch) {
                    *o = p.lerp(*o, t);
                }
            }
        }
    }
}

struct Slot {
    info: DeviceInfo,
    layout: Layout,
    drive: Drive,
    renderer: Option<Renderer>,
    /// Constant frame for ZoneColors / Off drives.
    static_frame: Option<Vec<Rgb>>,
    frame: Vec<Rgb>,
    last_sent: Option<Vec<Rgb>>,
    last_sent_at: Option<Instant>,
    custom_mode_set: bool,
    hw_applied: Option<HardwareModeSettings>,
    /// Onboard-mode change waiting to be sent.
    pending_hw: Option<HardwareModeSettings>,
    status: Option<String>,
}

#[derive(Default)]
struct Runtime {
    slots: Vec<Slot>,
    lighting: LightingState,
    active_profile: Option<String>,
    global: Option<Renderer>,
    global_members: Vec<usize>,
    global_layout: Layout,
    status: Option<ConnectionStatus>,
    previews: HashMap<String, (Renderer, Instant)>,
    preview_order: VecDeque<String>,
}

enum Cmd {
    CustomMode(u32),
    Leds(u32, Vec<Color>),
    Mode(u32, i32, Mode),
    SaveMode(u32, i32, Mode),
    Resize(u32, i32, i32),
}

pub struct Shared {
    rt: Mutex<Runtime>,
    client: Mutex<Option<Client>>,
    events: broadcast::Sender<EngineEvent>,
    settings: watch::Sender<EngineSettings>,
    reconnect: Notify,
    reload: Notify,
    store: Arc<Store>,
    pub plugins: Arc<PluginManager>,
    pub audio: AudioHub,
    pub monitor: MonitorHub,
    pub screen: ScreenHub,
    started: Instant,
}

#[derive(Clone)]
pub struct Engine {
    s: Arc<Shared>,
}

fn to_color(c: Rgb) -> Color {
    Color::new(c.r, c.g, c.b)
}

fn map_range(t: f32, a: u32, b: u32) -> u32 {
    let t = (t / 100.0).clamp(0.0, 1.0);
    (a as f64 + (b as f64 - a as f64) * t as f64).round() as u32
}

/// Build a validated `UpdateMode` payload for a hardware mode request.
pub fn build_hardware_mode(info: &DeviceInfo, s: &HardwareModeSettings) -> Result<(usize, Mode)> {
    let idx = info
        .find_mode(&s.mode)
        .ok_or_else(|| EngineError::Invalid(format!("{} has no mode named '{}'", info.name, s.mode)))?;
    let mut m = info.controller.modes[idx].clone();
    if let Some(v) = s.speed {
        if m.has(mode_flags::HAS_SPEED) {
            m.speed = map_range(v, m.speed_min, m.speed_max);
        }
    }
    if let Some(v) = s.brightness {
        if m.has(mode_flags::HAS_BRIGHTNESS) {
            m.brightness = map_range(v, m.brightness_min, m.brightness_max);
        }
    }
    if let Some(d) = s.direction {
        use openrgb_sdk::direction::*;
        let ok = match d {
            LEFT | RIGHT => m.has(mode_flags::HAS_DIRECTION_LR),
            UP | DOWN => m.has(mode_flags::HAS_DIRECTION_UD),
            HORIZONTAL | VERTICAL => m.has(mode_flags::HAS_DIRECTION_HV),
            _ => false,
        };
        if !ok {
            return Err(EngineError::Invalid(format!("mode '{}' does not support direction {d}", m.name)));
        }
        m.direction = d;
    }
    if !s.colors.is_empty() && m.has(mode_flags::HAS_MODE_SPECIFIC_COLOR) {
        let (lo, hi) = (m.colors_min.max(1) as usize, m.colors_max.max(m.colors_min).max(1) as usize);
        let mut cols: Vec<Color> = s.colors.iter().map(|c| to_color(*c)).collect();
        cols.truncate(hi);
        while cols.len() < lo {
            cols.push(cols[0]);
        }
        m.colors = cols;
        m.color_mode = ColorMode::ModeSpecific;
    } else if !s.colors.is_empty() && m.has(mode_flags::HAS_PER_LED_COLOR) {
        m.color_mode = ColorMode::PerLed;
    }
    Ok((idx, m))
}

/// Hardware mode names used when Global Sync reaches a device without Direct mode.
fn hardware_equivalent(kind: &str) -> &'static [&'static str] {
    match kind {
        "static" => &["Static"],
        "breathing" => &["Breathing"],
        "rainbow" => &["Rainbow", "Rainbow Wave", "Spectrum Cycle"],
        "color_cycle" | "spectrum" => &["Spectrum Cycle", "Color Cycle", "Cycle", "Rainbow"],
        "wave" | "gradient_wave" => &["Wave", "Color Wave"],
        "pulse" => &["Flashing", "Pulse"],
        _ => &[],
    }
}

impl Engine {
    pub fn new(store: Arc<Store>, plugins: Arc<PluginManager>) -> Self {
        let settings: EngineSettings = store.get("engine.settings").ok().flatten().unwrap_or_default();
        let lighting: LightingState = store.get("lighting.current").ok().flatten().unwrap_or_default();
        let active_profile: Option<String> = store.get("profile.active").ok().flatten();
        let (events, _) = broadcast::channel(256);
        let s = Arc::new(Shared {
            rt: Mutex::new(Runtime {
                lighting: lighting.validated().unwrap_or_default(),
                active_profile,
                ..Default::default()
            }),
            client: Mutex::new(None),
            events,
            settings: watch::channel(settings).0,
            reconnect: Notify::new(),
            reload: Notify::new(),
            store,
            plugins,
            audio: AudioHub::default(),
            monitor: MonitorHub::default(),
            screen: ScreenHub::default(),
            started: Instant::now(),
        });
        Self { s }
    }

    pub fn shared(&self) -> &Arc<Shared> {
        &self.s
    }

    /// Spawn the connection supervisor and render loop on the current runtime.
    pub fn start(&self) {
        let e = self.clone();
        tokio::spawn(async move { e.supervise().await });
        let e = self.clone();
        tokio::spawn(async move { e.render_loop().await });
    }

    pub fn subscribe(&self) -> broadcast::Receiver<EngineEvent> {
        self.s.events.subscribe()
    }

    fn emit(&self, e: EngineEvent) {
        let _ = self.s.events.send(e);
    }

    fn rt(&self) -> std::sync::MutexGuard<'_, Runtime> {
        self.s.rt.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn client(&self) -> Option<Client> {
        self.s.client.lock().ok().and_then(|c| c.clone()).filter(|c| c.is_connected())
    }

    fn require_client(&self) -> Result<Client> {
        self.client().ok_or(EngineError::NotConnected)
    }

    fn set_status(&self, st: ConnectionStatus) {
        self.rt().status = Some(st.clone());
        self.emit(EngineEvent::Status(st));
    }

    // ---- settings / status ------------------------------------------------

    pub fn settings(&self) -> EngineSettings {
        self.s.settings.borrow().clone()
    }

    pub fn set_settings(&self, s: EngineSettings) -> Result<EngineSettings> {
        let s = s.validated()?;
        self.s.store.set("engine.settings", &s)?;
        self.s.settings.send_replace(s.clone());
        Ok(s)
    }

    pub fn status(&self) -> ConnectionStatus {
        self.rt().status.clone().unwrap_or(ConnectionStatus::Disconnected)
    }

    pub fn protocol_version(&self) -> Option<u32> {
        self.client().map(|c| c.protocol_version())
    }

    /// Connect now (also used as "retry").
    pub fn connect_now(&self) {
        self.s.reconnect.notify_one();
    }

    // ---- connection supervisor ----------------------------------------------

    async fn supervise(&self) {
        let mut settings_rx = self.s.settings.subscribe();
        let mut attempt: u32 = 0;
        loop {
            let st = settings_rx.borrow_and_update().clone();
            let address = format!("{}:{}", st.host, st.port);
            if !st.auto_connect && attempt == 0 {
                self.set_status(ConnectionStatus::Disconnected);
                tokio::select! {
                    _ = self.s.reconnect.notified() => {}
                    _ = settings_rx.changed() => continue,
                }
            }
            attempt += 1;
            self.set_status(ConnectionStatus::Connecting { address: address.clone(), attempt });
            let opts = ConnectOptions {
                host: st.host.clone(),
                port: st.port,
                client_name: st.client_name.clone(),
                timeout: Duration::from_secs(4),
            };
            match Client::connect(&opts).await {
                Ok(client) => {
                    attempt = 0;
                    let mut notes = client.subscribe();
                    *self.s.client.lock().unwrap() = Some(client.clone());
                    self.set_status(ConnectionStatus::Connected { address: address.clone(), protocol: client.protocol_version() });
                    if let Err(e) = self.reload_devices(&client).await {
                        self.emit(EngineEvent::Error(format!("Reading devices failed: {e}")));
                    }
                    let mut health = tokio::time::interval(Duration::from_secs(2));
                    loop {
                        tokio::select! {
                            n = notes.recv() => match n {
                                Ok(Notification::DeviceListUpdated) | Err(broadcast::error::RecvError::Lagged(_)) => {
                                    // OpenRGB sends bursts while detecting; debounce.
                                    tokio::time::sleep(Duration::from_millis(400)).await;
                                    while let Ok(Notification::DeviceListUpdated) = notes.try_recv() {}
                                    if let Err(e) = self.reload_devices(&client).await {
                                        self.emit(EngineEvent::Error(format!("Reading devices failed: {e}")));
                                    }
                                }
                                Ok(Notification::Disconnected(_)) | Err(broadcast::error::RecvError::Closed) => break,
                            },
                            _ = self.s.reload.notified() => {
                                if let Err(e) = self.reload_devices(&client).await {
                                    self.emit(EngineEvent::Error(format!("Reading devices failed: {e}")));
                                }
                            }
                            r = settings_rx.changed() => {
                                if r.is_err() { return; }
                                let n = settings_rx.borrow().clone();
                                if n.host != st.host || n.port != st.port || n.client_name != st.client_name || !n.auto_connect {
                                    break;
                                }
                            }
                            _ = health.tick() => if !client.is_connected() { break },
                        }
                    }
                    *self.s.client.lock().unwrap() = None;
                    {
                        let mut rt = self.rt();
                        rt.slots.clear();
                        rt.global_members.clear();
                    }
                    self.emit(EngineEvent::DevicesChanged);
                    self.set_status(ConnectionStatus::Error {
                        address,
                        message: "Connection to OpenRGB lost".into(),
                        retry_in_ms: Some(1000),
                    });
                    tokio::time::sleep(Duration::from_millis(1000)).await;
                }
                Err(e) => {
                    let backoff = Duration::from_millis((1000u64 << attempt.min(4)).min(15_000));
                    let retry = st.auto_connect.then_some(backoff.as_millis() as u64);
                    self.set_status(ConnectionStatus::Error { address, message: e.to_string(), retry_in_ms: retry });
                    if !st.auto_connect {
                        attempt = 0;
                    }
                    tokio::select! {
                        _ = tokio::time::sleep(backoff), if st.auto_connect => {}
                        _ = self.s.reconnect.notified() => {}
                        _ = settings_rx.changed() => { attempt = 0; }
                    }
                }
            }
        }
    }

    async fn reload_devices(&self, client: &Client) -> Result<()> {
        let controllers = client.controllers().await?;
        let infos: Vec<DeviceInfo> = controllers.into_iter().map(DeviceInfo::from_controller).collect();
        // Recovery snapshot: the state each device had the first time we saw it.
        for d in &infos {
            if !self.s.store.recovery_exists(&d.key).unwrap_or(true) {
                let c = &d.controller;
                let snap = RecoverySnapshot {
                    name: d.name.clone(),
                    active_mode: c.active_mode,
                    mode: usize::try_from(c.active_mode).ok().and_then(|i| c.modes.get(i).cloned()),
                    colors: c.colors.clone(),
                };
                if let Ok(json) = serde_json::to_string(&snap) {
                    let _ = self.s.store.save_recovery(&d.key, &json, &crate::profiles::now());
                }
            }
        }
        {
            let mut rt = self.rt();
            let mut old: HashMap<String, Slot> = rt.slots.drain(..).map(|s| (s.info.key.clone(), s)).collect();
            rt.slots = infos
                .into_iter()
                .map(|info| {
                    let layout = build_layout(&info.controller);
                    let prev = old.remove(&info.key);
                    Slot {
                        frame: vec![Rgb::BLACK; info.led_count],
                        renderer: prev.and_then(|p| p.renderer),
                        layout,
                        info,
                        drive: Drive::Unmanaged,
                        static_frame: None,
                        last_sent: None,
                        last_sent_at: None,
                        custom_mode_set: false,
                        hw_applied: None,
                        pending_hw: None,
                        status: None,
                    }
                })
                .collect();
            self.reconcile(&mut rt);
        }
        self.emit(EngineEvent::DevicesChanged);
        self.flush_hardware().await;
        Ok(())
    }

    // ---- devices ------------------------------------------------------------

    pub fn devices(&self) -> Vec<DeviceView> {
        let rt = self.rt();
        let rec: std::collections::HashSet<String> =
            self.s.store.recovery().unwrap_or_default().into_iter().map(|(k, _, _)| k).collect();
        rt.slots
            .iter()
            .map(|s| DeviceView {
                info: s.info.clone(),
                drive: s.drive,
                status: s.status.clone(),
                has_recovery: rec.contains(&s.info.key),
            })
            .collect()
    }

    fn slot_index(rt: &Runtime, key: &str) -> Result<usize> {
        rt.slots.iter().position(|s| s.info.key == key).ok_or_else(|| EngineError::DeviceNotFound(key.into()))
    }

    /// Ask OpenRGB to re-read devices (and to rescan hardware when the server supports it).
    pub async fn rescan(&self) -> Result<()> {
        let c = self.require_client()?;
        if c.protocol_version() >= 5 {
            c.rescan_devices().await?;
        }
        self.s.reload.notify_one();
        Ok(())
    }

    /// Resize an addressable zone (ARGB header). Validated against min/max.
    pub async fn resize_zone(&self, key: &str, zone: usize, size: u32) -> Result<()> {
        let c = self.require_client()?;
        let index = {
            let rt = self.rt();
            let s = &rt.slots[Self::slot_index(&rt, key)?];
            let z = s.info.controller.zones.get(zone).ok_or_else(|| EngineError::Invalid("zone index out of range".into()))?;
            if !z.resizable() {
                return Err(EngineError::Invalid(format!("zone '{}' has a fixed size", z.name)));
            }
            if size < z.leds_min || size > z.leds_max {
                return Err(EngineError::Invalid(format!("size must be between {} and {}", z.leds_min, z.leds_max)));
            }
            s.info.index
        };
        self.exec(&c, vec![Cmd::Resize(index, zone as i32, size as i32)]).await;
        self.s.reload.notify_one();
        Ok(())
    }

    /// Persist the device's current hardware mode to its flash (explicit user action only).
    pub async fn save_mode_to_device(&self, key: &str) -> Result<()> {
        let c = self.require_client()?;
        if c.protocol_version() < 3 {
            return Err(EngineError::Unsupported("saving modes needs OpenRGB 0.7+ (protocol 3)".into()));
        }
        let cmd = {
            let rt = self.rt();
            let s = &rt.slots[Self::slot_index(&rt, key)?];
            let hw = s.hw_applied.clone().ok_or_else(|| EngineError::Invalid("apply a hardware mode first".into()))?;
            let (idx, mode) = build_hardware_mode(&s.info, &hw)?;
            if !mode.has(mode_flags::MANUAL_SAVE) {
                return Err(EngineError::Unsupported("this mode cannot be saved to the device".into()));
            }
            Cmd::SaveMode(s.info.index, idx as i32, mode)
        };
        self.exec(&c, vec![cmd]).await;
        Ok(())
    }

    // ---- lighting -------------------------------------------------------------

    pub fn lighting(&self) -> (LightingState, Option<String>) {
        let rt = self.rt();
        (rt.lighting.clone(), rt.active_profile.clone())
    }

    fn check_plugins(&self, l: &LightingState) -> Result<()> {
        if let Some(g) = &l.global_sync {
            self.s.plugins.check_effect(g)?;
        }
        for a in l.devices.values() {
            if let DeviceAssignment::Effect { spec } = a {
                self.s.plugins.check_effect(spec)?;
            }
        }
        Ok(())
    }

    /// Replace the whole lighting state (used by profiles).
    pub async fn set_lighting(&self, l: LightingState, profile: Option<String>) -> Result<()> {
        let l = l.validated()?;
        self.check_plugins(&l)?;
        {
            let mut rt = self.rt();
            rt.lighting = l;
            rt.active_profile = profile;
            self.reconcile(&mut rt);
        }
        self.after_lighting_change().await
    }

    /// Modify the lighting state; clears the "active profile" marker.
    pub async fn update_lighting(&self, f: impl FnOnce(&mut LightingState) -> Result<()>) -> Result<()> {
        let mut next = self.rt().lighting.clone();
        f(&mut next)?;
        self.set_lighting(next, None).await
    }

    /// Validate a per-device assignment against the real device before storing it.
    pub async fn assign(&self, key: &str, a: Option<DeviceAssignment>) -> Result<()> {
        {
            let rt = self.rt();
            let s = &rt.slots[Self::slot_index(&rt, key)?];
            match &a {
                Some(DeviceAssignment::Effect { .. }) | Some(DeviceAssignment::Off) if !s.info.supports_software_effects() => {
                    return Err(EngineError::Unsupported(format!(
                        "{} has no Direct mode; use one of its hardware modes instead",
                        s.info.name
                    )))
                }
                Some(DeviceAssignment::ZoneColors { colors }) => {
                    if !s.info.supports_software_effects() {
                        return Err(EngineError::Unsupported(format!("{} has no Direct mode", s.info.name)));
                    }
                    if colors.len() != s.info.controller.zones.len() {
                        return Err(EngineError::Invalid(format!(
                            "expected {} zone colours, got {}",
                            s.info.controller.zones.len(),
                            colors.len()
                        )));
                    }
                }
                Some(DeviceAssignment::HardwareMode { settings }) => {
                    build_hardware_mode(&s.info, settings)?;
                }
                _ => {}
            }
        }
        let key = key.to_string();
        self.update_lighting(move |l| {
            match a {
                Some(a) => {
                    l.devices.insert(key.clone(), a);
                    // A device given its own assignment leaves Global Sync.
                    if l.global_sync.is_some() {
                        l.sync_excluded.insert(key);
                    }
                }
                None => {
                    l.devices.remove(&key);
                }
            }
            Ok(())
        })
        .await
    }

    pub async fn set_global_sync(&self, spec: Option<EffectSpec>) -> Result<()> {
        self.update_lighting(move |l| {
            if spec.is_some() && l.global_sync.is_none() {
                l.sync_excluded.clear();
            }
            l.global_sync = spec;
            Ok(())
        })
        .await
    }

    pub async fn set_sync_member(&self, key: &str, member: bool) -> Result<()> {
        let key = key.to_string();
        self.update_lighting(move |l| {
            if member {
                l.sync_excluded.remove(&key);
            } else {
                l.sync_excluded.insert(key);
            }
            Ok(())
        })
        .await
    }

    async fn after_lighting_change(&self) -> Result<()> {
        let (lighting, profile) = self.lighting();
        self.s.store.set("lighting.current", &lighting)?;
        self.s.store.set("profile.active", &profile)?;
        self.update_input_demand();
        self.flush_hardware().await;
        self.emit(EngineEvent::LightingChanged { active_profile: profile });
        self.emit(EngineEvent::DevicesChanged);
        Ok(())
    }

    /// Start/stop screen and audio capture depending on what effects need.
    fn update_input_demand(&self) {
        let (lighting, _) = self.lighting();
        let catalog = chroma_effects::catalog();
        let mut kinds: Vec<&str> = lighting.global_sync.iter().map(|g| g.kind.as_str()).collect();
        for a in lighting.devices.values() {
            if let DeviceAssignment::Effect { spec } = a {
                kinds.push(&spec.kind);
            }
        }
        let needs = |r: Requirement| kinds.iter().any(|k| catalog.iter().any(|i| i.id == *k && i.requires == Some(r)));
        self.s.screen.set_demand(needs(Requirement::Screen) && self.s.plugins.is_enabled(crate::plugins::builtin::AMBIENT));
        if needs(Requirement::Audio) && !self.s.audio.status().running {
            let mut a: crate::audio::AudioSettings = self.s.store.get("audio.settings").ok().flatten().unwrap_or_default();
            if self.s.plugins.is_enabled(crate::plugins::builtin::AUDIO) {
                a.enabled = true;
                self.s.audio.start(a);
            }
        }
    }

    fn make_renderer(&self, spec: &EffectSpec, previous: Option<Renderer>) -> Result<Renderer> {
        let current = if spec.kind == "plugin" {
            let id = spec.params.plugin.clone().unwrap_or_default();
            EffectInstance::with_effect(spec.clone(), self.s.plugins.create_plugin_effect(&id)?)
        } else {
            EffectInstance::new(spec.clone())?
        };
        let dur = Duration::from_millis(spec.params.transition_ms as u64);
        let prev = previous.filter(|_| !dur.is_zero()).map(|p| (p.current, Instant::now(), dur));
        Ok(Renderer { current, previous: prev, scratch: Vec::new() })
    }

    /// Reuse the renderer when only parameters changed (keeps animation phase).
    fn update_renderer(&self, existing: Option<Renderer>, spec: &EffectSpec) -> Result<Renderer> {
        match existing {
            Some(mut r) if r.current.spec.kind == spec.kind && r.current.spec.params.plugin == spec.params.plugin => {
                r.current.set_params(spec.params.clone());
                Ok(r)
            }
            other => self.make_renderer(spec, other),
        }
    }

    /// Bring every slot in line with the lighting state (no I/O here).
    fn reconcile(&self, rt: &mut Runtime) {
        let lighting = rt.lighting.clone();
        // Global Sync renderer.
        rt.global = match &lighting.global_sync {
            Some(spec) => match self.update_renderer(rt.global.take(), spec) {
                Ok(r) => Some(r),
                Err(e) => {
                    self.emit(EngineEvent::Error(e.to_string()));
                    None
                }
            },
            None => None,
        };
        let mut members = Vec::new();
        for (i, slot) in rt.slots.iter_mut().enumerate() {
            let key = slot.info.key.clone();
            slot.status = None;
            let in_sync = lighting.in_sync(&key) && rt.global.is_some();
            let assignment = if in_sync { None } else { lighting.devices.get(&key).cloned() };
            let previous_drive = slot.drive;
            slot.static_frame = None;
            if in_sync {
                if slot.info.supports_software_effects() {
                    slot.drive = Drive::GlobalSync;
                    slot.renderer = None;
                    slot.hw_applied = None;
                    members.push(i);
                } else {
                    // Fall back to an equivalent onboard mode when one exists.
                    let g = lighting.global_sync.as_ref().unwrap();
                    let mode = hardware_equivalent(&g.kind).iter().find_map(|n| slot.info.find_mode(n).map(|_| *n));
                    match mode {
                        Some(m) => {
                            let hw = HardwareModeSettings {
                                mode: m.into(),
                                speed: Some(g.params.speed),
                                brightness: Some(g.params.brightness),
                                direction: None,
                                colors: g.params.colors.clone(),
                            };
                            slot.drive = Drive::HardwareMode;
                            slot.status = Some(format!("No Direct mode: using onboard '{m}' mode"));
                            if slot.hw_applied.as_ref() != Some(&hw) {
                                slot.hw_applied = None;
                                slot.static_frame = None;
                            }
                            slot.renderer = None;
                            slot_pending_hw(slot, hw);
                        }
                        None => {
                            slot.drive = Drive::Unmanaged;
                            slot.status = Some("Not compatible with this effect (no Direct mode, no equivalent onboard mode)".into());
                        }
                    }
                }
                continue;
            }
            match assignment {
                None => {
                    slot.drive = Drive::Unmanaged;
                    slot.renderer = None;
                    slot.hw_applied = None;
                }
                Some(DeviceAssignment::Effect { spec }) => match self.update_renderer(slot.renderer.take(), &spec) {
                    Ok(r) => {
                        slot.renderer = Some(r);
                        slot.drive = Drive::Effect;
                        slot.hw_applied = None;
                    }
                    Err(e) => {
                        slot.drive = Drive::Unmanaged;
                        slot.status = Some(e.to_string());
                    }
                },
                Some(DeviceAssignment::ZoneColors { colors }) => {
                    let mut f = Vec::with_capacity(slot.info.led_count);
                    for (zi, z) in slot.info.controller.zones.iter().enumerate() {
                        let c = colors.get(zi).copied().unwrap_or(Rgb::BLACK);
                        f.extend(std::iter::repeat_n(c, z.leds_count as usize));
                    }
                    f.resize(slot.info.led_count, colors.first().copied().unwrap_or(Rgb::BLACK));
                    slot.static_frame = Some(f);
                    slot.renderer = None;
                    slot.hw_applied = None;
                    slot.drive = Drive::Static;
                }
                Some(DeviceAssignment::Off) => {
                    slot.static_frame = Some(vec![Rgb::BLACK; slot.info.led_count]);
                    slot.renderer = None;
                    slot.hw_applied = None;
                    slot.drive = Drive::Off;
                }
                Some(DeviceAssignment::HardwareMode { settings }) => {
                    slot.renderer = None;
                    slot.drive = Drive::HardwareMode;
                    slot_pending_hw(slot, settings);
                }
            }
            if previous_drive == Drive::HardwareMode && slot.drive != Drive::HardwareMode {
                slot.custom_mode_set = false;
            }
            if matches!(slot.drive, Drive::Effect | Drive::Static | Drive::Off | Drive::GlobalSync) {
                slot.pending_hw = None;
            }
        }
        rt.global_layout = Layout::side_by_side(&members.iter().map(|&i| &rt.slots[i].layout).collect::<Vec<_>>());
        rt.global_members = members;
    }

    /// Send pending onboard-mode changes.
    async fn flush_hardware(&self) {
        let Some(c) = self.client() else { return };
        let mut cmds = Vec::new();
        {
            let mut rt = self.rt();
            for s in rt.slots.iter_mut() {
                if let Some(hw) = s.pending_hw.take() {
                    match build_hardware_mode(&s.info, &hw) {
                        Ok((idx, mode)) => {
                            cmds.push(Cmd::Mode(s.info.index, idx as i32, mode));
                            if hw.colors.len() == 1 && s.info.controller.modes[idx].color_mode == ColorMode::PerLed {
                                let col = to_color(hw.colors[0]);
                                cmds.push(Cmd::Leds(s.info.index, vec![col; s.info.led_count]));
                            }
                            s.hw_applied = Some(hw);
                            s.custom_mode_set = false;
                            s.last_sent = None;
                        }
                        Err(e) => s.status = Some(e.to_string()),
                    }
                }
            }
        }
        self.exec(&c, cmds).await;
    }

    async fn exec(&self, c: &Client, cmds: Vec<Cmd>) {
        for cmd in cmds {
            let r = match &cmd {
                Cmd::CustomMode(d) => c.set_custom_mode(*d).await,
                Cmd::Leds(d, cols) => c.update_leds(*d, cols).await,
                Cmd::Mode(d, i, m) => c.update_mode(*d, *i, m).await,
                Cmd::SaveMode(d, i, m) => c.save_mode(*d, *i, m).await,
                Cmd::Resize(d, z, n) => c.resize_zone(*d, *z, *n).await,
            };
            if let Err(e) = r {
                tracing::warn!("OpenRGB command failed: {e}");
                self.emit(EngineEvent::Error(format!("OpenRGB command failed: {e}")));
                break;
            }
        }
    }

    // ---- render loop --------------------------------------------------------

    fn frame_input(&self, dt: f32) -> FrameInput {
        FrameInput {
            time: self.s.started.elapsed().as_secs_f64(),
            dt,
            audio: self.s.audio.features(),
            metrics: if self.s.plugins.is_enabled(crate::plugins::builtin::HW_MONITOR) {
                self.s.monitor.values()
            } else {
                HashMap::new()
            },
            screen: self.s.screen.latest(),
        }
    }

    async fn render_loop(&self) {
        let mut last = Instant::now();
        let mut last_emit = Instant::now();
        loop {
            let fps = self.s.settings.borrow().fps.clamp(10, 60);
            tokio::time::sleep(Duration::from_secs_f32(1.0 / fps as f32)).await;
            let dt = last.elapsed().as_secs_f32().min(0.25);
            last = Instant::now();
            let Some(client) = self.client() else { continue };
            let input = self.frame_input(dt);
            let device_fps = self.s.settings.borrow().device_fps.clone();
            let emit_now = last_emit.elapsed() >= Duration::from_millis(66);
            let (cmds, frames) = {
                let mut rt = self.rt();
                let rt = &mut *rt;
                // Global Sync: one buffer, one clock, sliced per device.
                if let Some(g) = &mut rt.global {
                    let mut buf = vec![Rgb::BLACK; rt.global_layout.len()];
                    g.render(&input, &rt.global_layout, &mut buf);
                    let mut off = 0;
                    for &i in &rt.global_members {
                        let n = rt.slots[i].info.led_count;
                        if off + n <= buf.len() {
                            rt.slots[i].frame.copy_from_slice(&buf[off..off + n]);
                        }
                        off += n;
                    }
                }
                let mut cmds = Vec::new();
                let mut frames = Vec::new();
                for s in rt.slots.iter_mut() {
                    match s.drive {
                        Drive::Effect => {
                            if let Some(r) = &mut s.renderer {
                                r.render(&input, &s.layout, &mut s.frame);
                            }
                        }
                        Drive::Static | Drive::Off => {
                            if let Some(f) = &s.static_frame {
                                s.frame.clone_from(f);
                            }
                        }
                        Drive::GlobalSync => {}
                        Drive::HardwareMode | Drive::Unmanaged => continue,
                    }
                    if s.frame.len() != s.info.led_count || s.info.led_count == 0 {
                        continue;
                    }
                    let limit = device_fps.get(&s.info.key).copied().unwrap_or(fps);
                    let min_gap = Duration::from_secs_f32(1.0 / limit.max(1) as f32);
                    let due = s.last_sent_at.is_none_or(|t| t.elapsed() >= min_gap);
                    let changed = s.last_sent.as_ref() != Some(&s.frame);
                    // Periodic refresh: some controllers fall back to onboard modes.
                    let stale = s.last_sent_at.is_none_or(|t| t.elapsed() >= Duration::from_secs(2));
                    if due && (changed || stale) {
                        if !s.custom_mode_set {
                            cmds.push(Cmd::CustomMode(s.info.index));
                            s.custom_mode_set = true;
                        }
                        cmds.push(Cmd::Leds(s.info.index, s.frame.iter().map(|c| to_color(*c)).collect()));
                        s.last_sent = Some(s.frame.clone());
                        s.last_sent_at = Some(Instant::now());
                    }
                    if emit_now {
                        frames.push(DeviceFrame { key: s.info.key.clone(), colors: s.frame.iter().map(|c| [c.r, c.g, c.b]).collect() });
                    }
                }
                (cmds, frames)
            };
            if !cmds.is_empty() {
                self.exec(&client, cmds).await;
            }
            if emit_now {
                last_emit = Instant::now();
                self.emit(EngineEvent::Frames(frames));
            }
        }
    }

    // ---- previews (effect library / plugin store) ------------------------------

    /// Render one frame of `spec` on a virtual strip, with real inputs.
    /// Stateful per `id` so animations are continuous.
    pub fn preview(&self, id: &str, spec: &EffectSpec, leds: usize) -> Result<Vec<[u8; 3]>> {
        let leds = leds.clamp(1, 512);
        let mut rt = self.rt();
        let input = self.frame_input(1.0 / 30.0);
        let needs_new = rt.previews.get(id).is_none_or(|(r, _)| r.current.spec.kind != spec.kind || r.current.spec.params.plugin != spec.params.plugin);
        if needs_new {
            let r = self.make_renderer(spec, None)?;
            rt.previews.insert(id.to_string(), (r, Instant::now()));
            rt.preview_order.push_back(id.to_string());
            while rt.preview_order.len() > 48 {
                if let Some(old) = rt.preview_order.pop_front() {
                    rt.previews.remove(&old);
                }
            }
        }
        let (r, last) = rt.previews.get_mut(id).unwrap();
        r.current.set_params(spec.params.clone());
        let mut input = input;
        input.dt = last.elapsed().as_secs_f32().min(0.25);
        *last = Instant::now();
        let layout = Layout::linear(leds);
        let mut out = vec![Rgb::BLACK; leds];
        r.render(&input, &layout, &mut out);
        Ok(out.iter().map(|c| [c.r, c.g, c.b]).collect())
    }

    // ---- recovery -------------------------------------------------------------

    /// Restore devices to the state captured when CHROMA CORE first saw them.
    /// `keys` = None restores every connected device.
    pub async fn restore_recovery(&self, keys: Option<Vec<String>>) -> Result<usize> {
        let c = self.require_client()?;
        let snaps: HashMap<String, RecoverySnapshot> = self
            .s
            .store
            .recovery()?
            .into_iter()
            .filter_map(|(k, d, _)| serde_json::from_str(&d).ok().map(|s| (k, s)))
            .collect();
        let mut cmds = Vec::new();
        let mut restored = Vec::new();
        {
            let rt = self.rt();
            for s in &rt.slots {
                if keys.as_ref().is_some_and(|k| !k.contains(&s.info.key)) {
                    continue;
                }
                let Some(snap) = snaps.get(&s.info.key) else { continue };
                let idx = snap.active_mode;
                let valid = usize::try_from(idx)
                    .ok()
                    .and_then(|i| s.info.controller.modes.get(i))
                    .zip(snap.mode.as_ref())
                    .is_some_and(|(cur, saved)| cur.name == saved.name);
                if !valid {
                    continue;
                }
                cmds.push(Cmd::Mode(s.info.index, idx, snap.mode.clone().unwrap()));
                if snap.colors.len() == s.info.led_count && !snap.colors.is_empty() {
                    cmds.push(Cmd::Leds(s.info.index, snap.colors.clone()));
                }
                restored.push(s.info.key.clone());
            }
        }
        // Stop driving restored devices so the render loop doesn't overwrite them.
        let r2 = restored.clone();
        self.update_lighting(move |l| {
            for k in &r2 {
                l.devices.remove(k);
                if l.global_sync.is_some() {
                    l.sync_excluded.insert(k.clone());
                }
            }
            Ok(())
        })
        .await?;
        self.exec(&c, cmds).await;
        Ok(restored.len())
    }

    /// Re-capture the recovery snapshot from the devices' current state.
    pub async fn capture_recovery(&self) -> Result<usize> {
        let c = self.require_client()?;
        let ctrls = c.controllers().await?;
        let mut n = 0;
        for ctrl in ctrls {
            let key = crate::device::device_key(&ctrl);
            let snap = RecoverySnapshot {
                name: ctrl.name.clone(),
                active_mode: ctrl.active_mode,
                mode: usize::try_from(ctrl.active_mode).ok().and_then(|i| ctrl.modes.get(i).cloned()),
                colors: ctrl.colors.clone(),
            };
            self.s.store.save_recovery(&key, &serde_json::to_string(&snap)?, &crate::profiles::now())?;
            n += 1;
        }
        self.emit(EngineEvent::DevicesChanged);
        Ok(n)
    }

    /// Called on application exit.
    pub async fn shutdown(&self) {
        if self.settings().restore_on_exit {
            let _ = self.restore_recovery(None).await;
        }
    }

    // ---- OpenRGB server profiles ----------------------------------------------

    pub async fn server_profiles(&self) -> Result<Vec<String>> {
        Ok(self.require_client()?.profiles().await?)
    }

    pub async fn server_profile_load(&self, name: &str) -> Result<()> {
        let c = self.require_client()?;
        let p = c.profiles().await?;
        if !p.iter().any(|x| x == name) {
            return Err(EngineError::Invalid(format!("OpenRGB profile '{name}' does not exist")));
        }
        // Loading an OpenRGB profile hands every device back to OpenRGB.
        self.set_lighting(LightingState::default(), None).await?;
        c.load_profile(name).await?;
        self.s.reload.notify_one();
        Ok(())
    }

    pub async fn server_profile_save(&self, name: &str) -> Result<()> {
        let n = name.trim();
        if n.is_empty() || n.len() > 64 || n.chars().any(|c| c.is_control() || "/\\:*?\"<>|".contains(c)) {
            return Err(EngineError::Invalid("invalid profile name".into()));
        }
        Ok(self.require_client()?.save_profile(n).await?)
    }

    pub async fn server_profile_delete(&self, name: &str) -> Result<()> {
        Ok(self.require_client()?.delete_profile(name).await?)
    }

    pub fn store(&self) -> &Arc<Store> {
        &self.s.store
    }

    pub fn device_compatibility_summary(&self) -> (usize, usize, usize) {
        let rt = self.rt();
        let count = |c: Compatibility| rt.slots.iter().filter(|s| s.info.compatibility == c).count();
        (count(Compatibility::Full), count(Compatibility::HardwareModesOnly), count(Compatibility::NotControllable))
    }
}

fn slot_pending_hw(slot: &mut Slot, hw: HardwareModeSettings) {
    if slot.hw_applied.as_ref() != Some(&hw) {
        slot.pending_hw = Some(hw);
    }
}
