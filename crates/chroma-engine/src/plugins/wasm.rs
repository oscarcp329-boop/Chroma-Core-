//! Sandboxed WebAssembly effect runtime (Plugin API v1).
//!
//! Exports required from the module:
//!   memory
//!   cc_init(led_count: i32) -> i32       // returns pointer to an RGB buffer (led_count*3 bytes)
//!   cc_render(time: f64, dt: f32, speed: f32, intensity: f32, size: f32,
//!             color0: i32, color1: i32)  // colours packed 0x00RRGGBB
//! Optional export:
//!   cc_position(index: i32, x: f32, y: f32)  // called after cc_init for every LED
//! Optional imports (module "chroma"), each gated by a permission:
//!   audio_level() -> f32, audio_band(i: i32) -> f32         [audio.read]
//!   metric(id_ptr: i32, id_len: i32) -> f32  (NaN = n/a)    [sensors.read]
//!
//! Every call runs with a fuel budget and the store has a memory limit, so a
//! misbehaving plugin cannot freeze or exhaust the app: it is stopped and
//! renders black.

use std::collections::HashMap;

use chroma_effects::{Effect, EffectParams, FrameInput, Layout, Rgb};
use wasmi::{Caller, Config, Engine, Instance, Linker, Memory, Module, Store, StoreLimits, StoreLimitsBuilder, TypedFunc};

use super::manifest::{Manifest, Permission};
use crate::{EngineError, Result};

const FUEL_PER_FRAME: u64 = 20_000_000;
const MAX_MEMORY: usize = 32 * 1024 * 1024;
const MAX_LEDS: usize = 8192;

#[derive(Default)]
struct Host {
    audio_level: f32,
    bands: Vec<f32>,
    metrics: HashMap<String, f32>,
    limits: StoreLimits,
}

#[derive(Clone)]
pub struct CompiledEffect {
    engine: Engine,
    module: Module,
    audio: bool,
    sensors: bool,
}

fn perr(e: impl std::fmt::Display) -> EngineError {
    EngineError::Plugin(e.to_string())
}

impl CompiledEffect {
    pub fn compile(manifest: &Manifest, bytes: &[u8]) -> Result<Self> {
        let mut cfg = Config::default();
        cfg.consume_fuel(true);
        let engine = Engine::new(&cfg);
        let module = Module::new(&engine, bytes).map_err(|e| perr(format!("invalid WebAssembly: {e}")))?;
        let audio = manifest.permissions.contains(&Permission::AudioRead);
        let sensors = manifest.permissions.contains(&Permission::SensorsRead);
        for imp in module.imports() {
            let ok = imp.module() == "chroma"
                && match imp.name() {
                    "audio_level" | "audio_band" => audio,
                    "metric" => sensors,
                    _ => false,
                };
            if !ok {
                return Err(perr(format!(
                    "module imports {}::{} which is not granted by its permissions",
                    imp.module(),
                    imp.name()
                )));
            }
        }
        for name in ["memory", "cc_init", "cc_render"] {
            if !module.exports().any(|e| e.name() == name) {
                return Err(perr(format!("module does not export '{name}'")));
            }
        }
        let c = Self { engine, module, audio, sensors };
        // Prove it instantiates and initialises within limits.
        let mut inst = c.instantiate()?;
        inst.ensure(&Layout::linear(4))?;
        Ok(c)
    }

    pub fn instantiate(&self) -> Result<WasmEffect> {
        let host = Host { limits: StoreLimitsBuilder::new().memory_size(MAX_MEMORY).instances(1).build(), ..Default::default() };
        let mut store = Store::new(&self.engine, host);
        store.limiter(|h| &mut h.limits);
        let mut linker = <Linker<Host>>::new(&self.engine);
        if self.audio {
            linker.func_wrap("chroma", "audio_level", |c: Caller<'_, Host>| -> f32 { c.data().audio_level }).map_err(perr)?;
            linker
                .func_wrap("chroma", "audio_band", |c: Caller<'_, Host>, i: i32| -> f32 {
                    c.data().bands.get(i.max(0) as usize).copied().unwrap_or(0.0)
                })
                .map_err(perr)?;
        }
        if self.sensors {
            linker
                .func_wrap("chroma", "metric", |c: Caller<'_, Host>, ptr: i32, len: i32| -> f32 {
                    let Some(mem) = c.get_export("memory").and_then(|e| e.into_memory()) else { return f32::NAN };
                    let data = mem.data(&c);
                    let (p, l) = (ptr.max(0) as usize, len.clamp(0, 64) as usize);
                    let Some(bytes) = data.get(p..p + l) else { return f32::NAN };
                    let id = String::from_utf8_lossy(bytes);
                    c.data().metrics.get(id.as_ref()).copied().unwrap_or(f32::NAN)
                })
                .map_err(perr)?;
        }
        store.set_fuel(FUEL_PER_FRAME).map_err(perr)?;
        let instance: Instance = linker
            .instantiate(&mut store, &self.module)
            .map_err(perr)?
            .start(&mut store)
            .map_err(|e| perr(format!("plugin start failed: {e}")))?;
        let memory = instance.get_memory(&store, "memory").ok_or_else(|| perr("no memory export"))?;
        let init = instance.get_typed_func::<i32, i32>(&store, "cc_init").map_err(perr)?;
        let render = instance.get_typed_func::<(f64, f32, f32, f32, f32, i32, i32), ()>(&store, "cc_render").map_err(perr)?;
        let position = instance.get_typed_func::<(i32, f32, f32), ()>(&store, "cc_position").ok();
        Ok(WasmEffect { store, memory, init, render, position, buffer: None, failed: None })
    }
}

pub struct WasmEffect {
    store: Store<Host>,
    memory: Memory,
    init: TypedFunc<i32, i32>,
    render: TypedFunc<(f64, f32, f32, f32, f32, i32, i32), ()>,
    position: Option<TypedFunc<(i32, f32, f32), ()>>,
    /// (led count, pointer, layout fingerprint)
    buffer: Option<(usize, usize, u64)>,
    failed: Option<String>,
}

fn refuel(store: &mut Store<Host>) {
    // Reset the budget to exactly one frame's worth.
    let _ = store.set_fuel(FUEL_PER_FRAME);
}

fn fingerprint(l: &Layout) -> u64 {
    let mut h = l.len() as u64;
    for p in l.points.iter().take(64) {
        h = h.wrapping_mul(31).wrapping_add((p.x * 1000.0) as u64).wrapping_mul(31).wrapping_add((p.y * 1000.0) as u64);
    }
    h
}

impl WasmEffect {
    fn ensure(&mut self, layout: &Layout) -> Result<usize> {
        let n = layout.len().min(MAX_LEDS);
        let fp = fingerprint(layout);
        if let Some((count, ptr, f)) = self.buffer {
            if count == n && f == fp {
                return Ok(ptr);
            }
        }
        refuel(&mut self.store);
        let ptr = self.init.call(&mut self.store, n as i32).map_err(|e| perr(format!("cc_init: {e}")))?;
        let ptr = usize::try_from(ptr).map_err(|_| perr("cc_init returned a negative pointer"))?;
        if ptr.checked_add(n * 3).is_none_or(|end| end > self.memory.data(&self.store).len()) {
            return Err(perr("cc_init returned a buffer outside linear memory"));
        }
        if let Some(pos) = self.position.clone() {
            for (i, p) in layout.points.iter().take(n).enumerate() {
                refuel(&mut self.store);
                pos.call(&mut self.store, (i as i32, p.x, p.y)).map_err(|e| perr(format!("cc_position: {e}")))?;
            }
        }
        self.buffer = Some((n, ptr, fp));
        Ok(ptr)
    }

    fn try_render(&mut self, i: &FrameInput, l: &Layout, p: &EffectParams, out: &mut [Rgb]) -> Result<()> {
        let ptr = self.ensure(l)?;
        let h = self.store.data_mut();
        if let Some(a) = &i.audio {
            h.audio_level = a.level;
            h.bands = a.bands.clone();
        } else {
            h.audio_level = 0.0;
            h.bands.clear();
        }
        h.metrics = i.metrics.clone();
        let pack = |c: Rgb| ((c.r as i32) << 16) | ((c.g as i32) << 8) | c.b as i32;
        refuel(&mut self.store);
        self.render
            .call(&mut self.store, (i.time, i.dt, p.speed, p.intensity, p.size, pack(p.color(0)), pack(p.color(1))))
            .map_err(|e| perr(format!("cc_render: {e}")))?;
        let n = out.len().min(MAX_LEDS);
        let data = self.memory.data(&self.store);
        let buf = data.get(ptr..ptr + n * 3).ok_or_else(|| perr("output buffer out of bounds"))?;
        for (o, c) in out.iter_mut().zip(buf.chunks_exact(3)) {
            *o = Rgb::new(c[0], c[1], c[2]);
        }
        Ok(())
    }

    pub fn error(&self) -> Option<&str> {
        self.failed.as_deref()
    }
}

impl Effect for WasmEffect {
    fn render(&mut self, i: &FrameInput, l: &Layout, p: &EffectParams, out: &mut [Rgb]) {
        if self.failed.is_none() {
            if let Err(e) = self.try_render(i, l, p, out) {
                tracing::warn!("plugin effect stopped: {e}");
                self.failed = Some(e.to_string());
            }
        }
        if self.failed.is_some() {
            out.iter_mut().for_each(|c| *c = Rgb::BLACK);
        }
    }
}
