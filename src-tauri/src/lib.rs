//! CHROMA CORE desktop shell: wires the engine to the UI through Tauri IPC.

mod commands;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use chroma_engine::conflicts::Conflict;
use chroma_engine::engine::Engine;
use chroma_engine::plugins::{builtin, PluginManager};
use chroma_engine::profiles::Profiles;
use chroma_engine::scheduler::{AutoSwitcher, Decision};
use chroma_engine::store::Store;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, WindowEvent};

pub struct AppState {
    pub engine: Engine,
    pub store: Arc<Store>,
    pub plugins: Arc<PluginManager>,
    pub conflicts: Arc<Mutex<Vec<Conflict>>>,
    pub switcher: Arc<Mutex<AutoSwitcher>>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UiSettings {
    pub close_to_tray: bool,
    pub start_minimized: bool,
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

async fn quit(app: AppHandle) {
    let st = app.state::<AppState>();
    st.engine.shutdown().await;
    st.engine.shared().audio.stop();
    app.exit(0);
}

fn spawn_background(app: &AppHandle) {
    let st = app.state::<AppState>();
    let engine = st.engine.clone();

    // Engine events -> UI.
    let a = app.clone();
    let mut rx = engine.subscribe();
    tauri::async_runtime::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(ev) => {
                    let _ = a.emit("engine", ev);
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            }
        }
    });

    // Sensors (1 Hz) and audio levels (30 Hz) -> UI.
    let a = app.clone();
    let e = engine.clone();
    let plugins = st.plugins.clone();
    tauri::async_runtime::spawn(async move {
        let mut tick = 0u32;
        loop {
            tokio::time::sleep(Duration::from_millis(33)).await;
            tick = tick.wrapping_add(1);
            if let Some(f) = e.shared().audio.features() {
                let _ = a.emit("audio", f);
            }
            if tick % 30 == 0 && plugins.is_enabled(builtin::HW_MONITOR) {
                let _ = a.emit("metrics", e.shared().monitor.snapshot());
            }
        }
    });

    // Conflicting RGB software + automatic profile activation (every 5 s).
    let a = app.clone();
    let store = st.store.clone();
    let plugins = st.plugins.clone();
    let conflicts = st.conflicts.clone();
    let switcher = st.switcher.clone();
    tauri::async_runtime::spawn(async move {
        let mut sys = sysinfo::System::new();
        loop {
            sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
            let found = chroma_engine::conflicts::detect(&sys);
            let changed = {
                let mut g = conflicts.lock().unwrap();
                let changed = g.len() != found.len();
                *g = found.clone();
                changed
            };
            if changed {
                let _ = a.emit("conflicts", found);
            }
            let game = plugins.is_enabled(builtin::GAME_SYNC);
            let sched = plugins.is_enabled(builtin::SCHEDULER);
            if game || sched {
                let running = chroma_engine::conflicts::running_processes(&sys);
                let profiles = Profiles { store: &store }.list().unwrap_or_default();
                let (_, current) = engine.lighting();
                let decision = switcher.lock().unwrap().tick(&profiles, &running, chrono_now(), current.as_deref(), game, sched);
                if let Decision::Activate(id) = decision {
                    if let Some(p) = profiles.into_iter().find(|p| p.id == id) {
                        if let Err(err) = engine.set_lighting(p.lighting, Some(p.id)).await {
                            tracing::warn!("auto-activation failed: {err}");
                        }
                    }
                }
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    });
}

fn chrono_now() -> chroma_engine::profiles::LocalTime {
    chroma_engine::profiles::local_now()
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Open CHROMA CORE", true, None::<&str>)?;
    let restore = MenuItem::with_id(app, "restore", "Restore original lighting", true, None::<&str>)?;
    let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &restore, &PredefinedMenuItem::separator(app)?, &quit_i])?;
    TrayIconBuilder::with_id("main")
        .icon(app.default_window_icon().cloned().expect("icon"))
        .tooltip("CHROMA CORE")
        .menu(&menu)
        .on_menu_event(|app, ev| match ev.id.as_ref() {
            "show" => show_main(app),
            "restore" => {
                let a = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = a.state::<AppState>().engine.restore_recovery(None).await;
                });
            }
            "quit" => {
                let a = app.clone();
                tauri::async_runtime::spawn(quit(a));
            }
            _ => {}
        })
        .build(app)?;
    Ok(())
}

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data)?;
            let store = Arc::new(Store::open(&data.join("chroma-core.db")).map_err(|e| e.to_string())?);
            Profiles { store: &store }.seed_builtins().map_err(|e| e.to_string())?;
            let plugins = Arc::new(PluginManager::new(data.join("plugins"), store.clone()).map_err(|e| e.to_string())?);
            let engine = Engine::new(store.clone(), plugins.clone());
            let monitor_settings = store.get("monitor.settings").ok().flatten().unwrap_or_default();
            engine.shared().monitor.set_settings(monitor_settings);
            engine.shared().monitor.start();
            let audio: chroma_engine::audio::AudioSettings = store.get("audio.settings").ok().flatten().unwrap_or_default();
            if audio.enabled && plugins.is_enabled(builtin::AUDIO) {
                engine.shared().audio.start(audio);
            }
            app.manage(AppState {
                engine: engine.clone(),
                store: store.clone(),
                plugins,
                conflicts: Arc::new(Mutex::new(Vec::new())),
                switcher: Arc::new(Mutex::new(AutoSwitcher::default())),
            });
            // Engine tasks must run inside Tauri's tokio runtime.
            let e = engine.clone();
            let s2 = store.clone();
            tauri::async_runtime::spawn(async move {
                e.start();
                // Profile marked "activate on startup" wins over the last state.
                let startup = Profiles { store: &s2 }.list().unwrap_or_default().into_iter().find(|p| p.auto.on_startup);
                if let Some(p) = startup {
                    let _ = e.set_lighting(p.lighting, Some(p.id)).await;
                }
            });
            build_tray(app.handle())?;
            spawn_background(app.handle());
            let ui: UiSettings = store.get("ui.settings").ok().flatten().unwrap_or_default();
            if ui.start_minimized {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let ui: UiSettings = app.state::<AppState>().store.get("ui.settings").ok().flatten().unwrap_or_default();
                api.prevent_close();
                if ui.close_to_tray {
                    let _ = window.hide();
                } else {
                    tauri::async_runtime::spawn(quit(app.clone()));
                }
            }
        })
        .invoke_handler(commands::handler())
        .run(tauri::generate_context!())
        .expect("error while running CHROMA CORE");
}
