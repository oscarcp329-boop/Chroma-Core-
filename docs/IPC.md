# Interfaz UI ↔ backend (Tauri IPC)

Todos los comandos devuelven `Result<T, string>`; el texto de error es apto para mostrar al usuario.
Tipos TypeScript equivalentes: `src/lib/types.ts`. Envoltorios: `src/lib/api.ts`. Implementación: `src-tauri/src/commands.rs`.

## Comandos

| Comando | Args | Devuelve |
|---|---|---|
| `app_info` | — | versión, plataforma, carpeta de datos, API de plugins, protocolo SDK máximo |
| `get_status` | — | conexión, protocolo, conflictos |
| `connect_now` | — | — |
| `get_engine_settings` / `set_engine_settings` | `settings` | `EngineSettings` (host, port, clientName, autoConnect, fps, deviceFps, restoreOnExit) |
| `get_ui_settings` / `set_ui_settings` | `settings` | `UiSettings` |
| `list_devices` | — | `DeviceView[]` |
| `rescan_devices` | — | — |
| `set_assignment` | `key`, `assignment \| null` | — |
| `set_global_sync` | `spec \| null` | — |
| `set_sync_member` | `key`, `member` | — |
| `resize_zone` | `key`, `zone`, `size` | — |
| `save_mode_to_device` | `key` | — |
| `restore_recovery` | `keys \| null` | nº restaurados |
| `capture_recovery` | — | nº capturados |
| `list_effects` | — | catálogo + disponibilidad + efectos de plugins |
| `preview_effect` / `preview_batch` | `id, spec, leds` / `requests[]` | colores `[r,g,b][]` |
| `get_lighting` | — | `{ lighting, activeProfile }` |
| `list_profiles`, `save_profile`, `create_profile_from_current`, `duplicate_profile`, `delete_profile`, `activate_profile`, `export_profile(path .json)`, `import_profile(path)`, `restore_builtin_profiles` | | |
| `list_server_profiles`, `load_server_profile`, `save_server_profile`, `delete_server_profile` | `name` | perfiles de OpenRGB |
| `get_metrics`, `get_monitor_settings`, `set_monitor_settings` | | |
| `list_audio_devices`, `get_audio_status`, `get_audio_settings`, `set_audio_settings` | | |
| `list_plugins`, `set_plugin_installed(id, installed)`, `inspect_plugin_package(path)`, `install_plugin_package(path, permissions)`, `uninstall_plugin(id)`, `plugin_screenshot(id)` | | |

## Eventos (backend → UI)

| Evento | Payload | Frecuencia |
|---|---|---|
| `engine` | `{type:"status",payload}` · `{type:"devicesChanged"}` · `{type:"lightingChanged",payload:{activeProfile}}` · `{type:"frames",payload:[{key,colors}]}` · `{type:"error",payload}` | según evento; frames ≈15/s |
| `metrics` | `Metric[]` | 1/s (si el plugin está instalado) |
| `audio` | `AudioFeatures` | 30/s (si hay captura) |
| `conflicts` | `Conflict[]` | cuando cambia |
