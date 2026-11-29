//! IPC commands. Every input from the UI is validated by the engine before
//! anything reaches hardware. See docs/IPC.md for the contract.

use std::path::PathBuf;

use chroma_effects::EffectSpec;
use chroma_engine::audio::{self, AudioSettings};
use chroma_engine::engine::EngineSettings;
use chroma_engine::lighting::DeviceAssignment;
use chroma_engine::monitor::MonitorSettings;
use chroma_engine::plugins::{builtin, PluginManager};
use chroma_engine::profiles::{AutoActivation, Profile, Profiles};
use serde::Serialize;
use tauri::State;

use crate::{AppState, UiSettings};

type R<T> = Result<T, String>;

fn e<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

// ---- status / settings ------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: &'static str,
    platform: &'static str,
    data_dir: String,
    plugin_api: String,
    max_sdk_protocol: u32,
}

#[tauri::command]
fn app_info(app: tauri::AppHandle) -> AppInfo {
    use tauri::Manager;
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        platform: std::env::consts::OS,
        data_dir: app.path().app_data_dir().map(|p| p.display().to_string()).unwrap_or_default(),
        plugin_api: chroma_engine::plugins::PLUGIN_API_VERSION.to_string(),
        max_sdk_protocol: chroma_engine::OPENRGB_MAX_PROTOCOL,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusView {
    connection: chroma_engine::engine::ConnectionStatus,
    protocol: Option<u32>,
    conflicts: Vec<chroma_engine::conflicts::Conflict>,
}

#[tauri::command]
fn get_status(s: State<'_, AppState>) -> StatusView {
    StatusView {
        connection: s.engine.status(),
        protocol: s.engine.protocol_version(),
        conflicts: s.conflicts.lock().map(|c| c.clone()).unwrap_or_default(),
    }
}

#[tauri::command]
fn connect_now(s: State<'_, AppState>) {
    s.engine.connect_now();
}

#[tauri::command]
fn get_engine_settings(s: State<'_, AppState>) -> EngineSettings {
    s.engine.settings()
}

#[tauri::command]
fn set_engine_settings(s: State<'_, AppState>, settings: EngineSettings) -> R<EngineSettings> {
    s.engine.set_settings(settings).map_err(e)
}

#[tauri::command]
fn get_ui_settings(s: State<'_, AppState>) -> UiSettings {
    s.store.get("ui.settings").ok().flatten().unwrap_or_default()
}

#[tauri::command]
fn set_ui_settings(s: State<'_, AppState>, settings: UiSettings) -> R<()> {
    s.store.set("ui.settings", &settings).map_err(e)
}

// ---- devices ------------------------------------------------------------------

#[tauri::command]
fn list_devices(s: State<'_, AppState>) -> Vec<chroma_engine::engine::DeviceView> {
    s.engine.devices()
}

#[tauri::command]
async fn rescan_devices(s: State<'_, AppState>) -> R<()> {
    s.engine.rescan().await.map_err(e)
}

#[tauri::command]
async fn set_assignment(s: State<'_, AppState>, key: String, assignment: Option<DeviceAssignment>) -> R<()> {
    s.engine.assign(&key, assignment).await.map_err(e)
}

#[tauri::command]
async fn set_global_sync(s: State<'_, AppState>, spec: Option<EffectSpec>) -> R<()> {
    s.engine.set_global_sync(spec).await.map_err(e)
}

#[tauri::command]
async fn set_sync_member(s: State<'_, AppState>, key: String, member: bool) -> R<()> {
    s.engine.set_sync_member(&key, member).await.map_err(e)
}

#[tauri::command]
async fn resize_zone(s: State<'_, AppState>, key: String, zone: usize, size: u32) -> R<()> {
    s.engine.resize_zone(&key, zone, size).await.map_err(e)
}

#[tauri::command]
async fn save_mode_to_device(s: State<'_, AppState>, key: String) -> R<()> {
    s.engine.save_mode_to_device(&key).await.map_err(e)
}

#[tauri::command]
async fn restore_recovery(s: State<'_, AppState>, keys: Option<Vec<String>>) -> R<usize> {
    s.engine.restore_recovery(keys).await.map_err(e)
}

#[tauri::command]
async fn capture_recovery(s: State<'_, AppState>) -> R<usize> {
    s.engine.capture_recovery().await.map_err(e)
}

// ---- effects ------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectView {
    #[serde(flatten)]
    info: chroma_effects::EffectInfo,
    required_plugin: Option<&'static str>,
    available: bool,
    plugin_id: Option<String>,
}

#[tauri::command]
fn list_effects(s: State<'_, AppState>) -> Vec<EffectView> {
    let mut v: Vec<EffectView> = chroma_effects::catalog()
        .into_iter()
        .map(|info| {
            let req = PluginManager::required_for_effect(info.id);
            EffectView { available: req.is_none_or(|r| s.plugins.is_enabled(r)), required_plugin: req, info, plugin_id: None }
        })
        .collect();
    let custom = s.plugins.is_enabled(builtin::CUSTOM_EFFECTS);
    for (id, name, desc) in s.plugins.plugin_effects() {
        let info = chroma_effects::EffectInfo {
            id: "plugin",
            name: Box::leak(name.into_boxed_str()),
            category: chroma_effects::EffectCategory::Plugin,
            description: Box::leak(desc.into_boxed_str()),
            requires: None,
            uses: &["colors", "speed", "intensity", "size", "brightness", "saturation", "transition"],
            defaults: chroma_effects::EffectParams { plugin: Some(id.clone()), ..Default::default() },
        };
        v.push(EffectView { info, required_plugin: Some(builtin::CUSTOM_EFFECTS), available: custom, plugin_id: Some(id) });
    }
    v
}

#[tauri::command]
fn preview_effect(s: State<'_, AppState>, id: String, spec: EffectSpec, leds: usize) -> R<Vec<[u8; 3]>> {
    s.engine.preview(&id, &spec, leds).map_err(e)
}

#[derive(serde::Deserialize)]
pub struct PreviewRequest {
    id: String,
    spec: EffectSpec,
    leds: usize,
}

/// Render one frame for many previews in a single IPC round-trip.
#[tauri::command]
fn preview_batch(s: State<'_, AppState>, requests: Vec<PreviewRequest>) -> Vec<Option<Vec<[u8; 3]>>> {
    requests.iter().take(64).map(|r| s.engine.preview(&r.id, &r.spec, r.leds).ok()).collect()
}

#[tauri::command]
fn get_lighting(s: State<'_, AppState>) -> serde_json::Value {
    let (l, p) = s.engine.lighting();
    serde_json::json!({ "lighting": l, "activeProfile": p })
}

// ---- profiles -------------------------------------------------------------------

#[tauri::command]
fn list_profiles(s: State<'_, AppState>) -> R<Vec<Profile>> {
    Profiles { store: &s.store }.list().map_err(e)
}

#[tauri::command]
fn save_profile(s: State<'_, AppState>, profile: Profile) -> R<Profile> {
    Profiles { store: &s.store }.save(profile).map_err(e)
}

#[tauri::command]
fn create_profile_from_current(s: State<'_, AppState>, name: String, description: String) -> R<Profile> {
    let (lighting, _) = s.engine.lighting();
    Profiles { store: &s.store }
        .save(Profile {
            id: String::new(),
            name,
            description,
            builtin: false,
            lighting,
            auto: AutoActivation::default(),
            created_at: String::new(),
            updated_at: String::new(),
        })
        .map_err(e)
}

#[tauri::command]
fn duplicate_profile(s: State<'_, AppState>, id: String) -> R<Profile> {
    Profiles { store: &s.store }.duplicate(&id).map_err(e)
}

#[tauri::command]
fn delete_profile(s: State<'_, AppState>, id: String) -> R<()> {
    Profiles { store: &s.store }.delete(&id).map_err(e)
}

#[tauri::command]
async fn activate_profile(s: State<'_, AppState>, id: String) -> R<()> {
    let p = Profiles { store: &s.store }.get(&id).map_err(e)?;
    s.engine.set_lighting(p.lighting, Some(p.id)).await.map_err(e)
}

#[tauri::command]
fn export_profile(s: State<'_, AppState>, id: String, path: PathBuf) -> R<()> {
    if path.extension().and_then(|x| x.to_str()) != Some("json") {
        return Err("profiles are exported as .json files".into());
    }
    let json = Profiles { store: &s.store }.export_json(&id).map_err(e)?;
    std::fs::write(path, json).map_err(e)
}

#[tauri::command]
fn import_profile(s: State<'_, AppState>, path: PathBuf) -> R<Profile> {
    let meta = std::fs::metadata(&path).map_err(e)?;
    if meta.len() > 2 * 1024 * 1024 {
        return Err("file too large".into());
    }
    let json = std::fs::read_to_string(path).map_err(e)?;
    Profiles { store: &s.store }.import_json(&json).map_err(e)
}

#[tauri::command]
fn restore_builtin_profiles(s: State<'_, AppState>) -> R<()> {
    Profiles { store: &s.store }.restore_builtins().map_err(e)
}

#[tauri::command]
async fn list_server_profiles(s: State<'_, AppState>) -> R<Vec<String>> {
    s.engine.server_profiles().await.map_err(e)
}

#[tauri::command]
async fn load_server_profile(s: State<'_, AppState>, name: String) -> R<()> {
    s.engine.server_profile_load(&name).await.map_err(e)
}

#[tauri::command]
async fn save_server_profile(s: State<'_, AppState>, name: String) -> R<()> {
    s.engine.server_profile_save(&name).await.map_err(e)
}

#[tauri::command]
async fn delete_server_profile(s: State<'_, AppState>, name: String) -> R<()> {
    s.engine.server_profile_delete(&name).await.map_err(e)
}

// ---- monitor ------------------------------------------------------------------

#[tauri::command]
fn get_metrics(s: State<'_, AppState>) -> Vec<chroma_engine::monitor::Metric> {
    s.engine.shared().monitor.snapshot()
}

#[tauri::command]
fn get_monitor_settings(s: State<'_, AppState>) -> MonitorSettings {
    s.engine.shared().monitor.settings()
}

#[tauri::command]
fn set_monitor_settings(s: State<'_, AppState>, settings: MonitorSettings) -> R<MonitorSettings> {
    let settings = settings.normalized();
    s.store.set("monitor.settings", &settings).map_err(e)?;
    s.engine.shared().monitor.set_settings(settings.clone());
    Ok(settings)
}

// ---- audio --------------------------------------------------------------------

#[tauri::command]
fn list_audio_devices() -> Vec<audio::AudioDeviceInfo> {
    audio::list_devices()
}

#[tauri::command]
fn get_audio_status(s: State<'_, AppState>) -> audio::AudioStatus {
    s.engine.shared().audio.status()
}

#[tauri::command]
fn get_audio_settings(s: State<'_, AppState>) -> AudioSettings {
    s.store.get("audio.settings").ok().flatten().unwrap_or_default()
}

#[tauri::command]
fn set_audio_settings(s: State<'_, AppState>, mut settings: AudioSettings) -> R<()> {
    if settings.enabled && !s.plugins.is_enabled(builtin::AUDIO) {
        return Err("install the Audio Visualizer plugin first".into());
    }
    settings.gain = if settings.gain.is_finite() { settings.gain.clamp(0.0, 100.0) } else { 0.0 };
    settings.smoothing = if settings.smoothing.is_finite() { settings.smoothing.clamp(0.0, 100.0) } else { 50.0 };
    s.store.set("audio.settings", &settings).map_err(e)?;
    if settings.enabled {
        s.engine.shared().audio.start(settings);
    } else {
        s.engine.shared().audio.stop();
    }
    Ok(())
}

// ---- plugins ------------------------------------------------------------------

#[tauri::command]
fn list_plugins(s: State<'_, AppState>) -> Vec<chroma_engine::plugins::PluginListing> {
    s.plugins.list()
}

#[tauri::command]
fn set_plugin_installed(s: State<'_, AppState>, id: String, installed: bool) -> R<()> {
    s.plugins.set_builtin_installed(&id, installed).map_err(e)?;
    if !installed && id == builtin::AUDIO {
        s.engine.shared().audio.stop();
    }
    if !installed && id == builtin::AMBIENT {
        s.engine.shared().screen.set_demand(false);
    }
    Ok(())
}

#[tauri::command]
fn inspect_plugin_package(s: State<'_, AppState>, path: PathBuf) -> R<chroma_engine::plugins::package::PackagePreview> {
    s.plugins.inspect(&path).map_err(e)
}

#[tauri::command]
fn install_plugin_package(s: State<'_, AppState>, path: PathBuf, permissions: Vec<String>) -> R<chroma_engine::plugins::PluginListing> {
    if !s.plugins.is_enabled(builtin::CUSTOM_EFFECTS) {
        return Err("install the Custom Effects Plugin first".into());
    }
    s.plugins.install(&path, &permissions).map_err(e)
}

#[tauri::command]
fn uninstall_plugin(s: State<'_, AppState>, id: String) -> R<()> {
    s.plugins.uninstall(&id).map_err(e)
}

#[tauri::command]
fn plugin_screenshot(s: State<'_, AppState>, id: String) -> R<Option<String>> {
    use base64::Engine as _;
    let Some(p) = s.plugins.screenshot_path(&id) else { return Ok(None) };
    let bytes = std::fs::read(&p).map_err(e)?;
    let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("png").to_ascii_lowercase();
    let mime = match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        _ => "image/png",
    };
    Ok(Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))))
}

pub fn handler() -> impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        app_info,
        get_status,
        connect_now,
        get_engine_settings,
        set_engine_settings,
        get_ui_settings,
        set_ui_settings,
        list_devices,
        rescan_devices,
        set_assignment,
        set_global_sync,
        set_sync_member,
        resize_zone,
        save_mode_to_device,
        restore_recovery,
        capture_recovery,
        list_effects,
        preview_effect,
        preview_batch,
        get_lighting,
        list_profiles,
        save_profile,
        create_profile_from_current,
        duplicate_profile,
        delete_profile,
        activate_profile,
        export_profile,
        import_profile,
        restore_builtin_profiles,
        list_server_profiles,
        load_server_profile,
        save_server_profile,
        delete_server_profile,
        get_metrics,
        get_monitor_settings,
        set_monitor_settings,
        list_audio_devices,
        get_audio_status,
        get_audio_settings,
        set_audio_settings,
        list_plugins,
        set_plugin_installed,
        inspect_plugin_package,
        install_plugin_package,
        uninstall_plugin,
        plugin_screenshot,
    ]
}
