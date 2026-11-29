# Arquitectura

## Capas

| Capa | Crate / carpeta | Responsabilidad | Depende de |
|---|---|---|---|
| Protocolo | `crates/openrgb-sdk` | Codificar/decodificar paquetes del OpenRGB SDK, conexión TCP, negociación, notificaciones | tokio |
| Efectos | `crates/chroma-effects` | `Effect` trait, 23 efectos, layout espacial, parámetros saneados | — (sin hardware) |
| Runtime | `crates/chroma-engine` | Supervisor de conexión, dispositivos, Global Sync, render loop, validación, recuperación, perfiles, sensores, audio, pantalla, plugins | las dos anteriores |
| Shell | `src-tauri` | Comandos IPC, eventos, bandeja, ciclo de vida | chroma-engine, Tauri 2 |
| UI | `src` | React + TS + Tailwind | `@tauri-apps/api` |

El runtime no conoce Tauri: se prueba de punta a punta con un servidor SDK falso (`crates/chroma-engine/tests/engine.rs`).

## Adaptador de backend

`openrgb-sdk::Client` es el único código que habla con el hardware (a través de OpenRGB). El engine solo usa:

`controller_count`, `controller`, `set_custom_mode`, `update_leds`, `update_mode`, `save_mode`, `resize_zone`,
`rescan_devices`, `profiles`, `load/save/delete_profile`.

No existe ninguna ruta que envíe bytes arbitrarios: cada comando se construye a partir de estructuras tipadas.
Un backend futuro (p. ej. SDK oficial de un fabricante) se añadiría como otro adaptador con la misma superficie.

## Flujo de un frame

```
render_loop (tokio, 10–60 fps)
  ├─ FrameInput { time, dt, audio?, metrics, screen? }      (solo datos reales)
  ├─ Global Sync: un EffectInstance sobre Layout::side_by_side(miembros) → se trocea por dispositivo
  ├─ Dispositivos con efecto propio: su EffectInstance sobre su layout
  ├─ Static/Off: frame constante
  ├─ por dispositivo: ¿cambió? ¿toca según su límite de fps? ¿>2 s sin refrescar?
  │     └─ SET_CUSTOM_MODE (una vez) + UPDATE_LEDS(colores, len == led_count)
  └─ cada ~66 ms: evento "frames" para la vista en vivo de la UI
```

Los modos onboard (`HardwareMode`) no pasan por el bucle: se envían una sola vez como `UPDATE_MODE` cuando cambian.

## Estado de iluminación

`LightingState { globalSync, syncExcluded, devices: key → DeviceAssignment }` es exactamente el contenido de un perfil.
`DeviceAssignment` = `Effect | ZoneColors | HardwareMode | Off`. Sin asignación = el dispositivo queda como OpenRGB lo tenga.

Identidad estable de dispositivo: FNV‑1a de `vendor|name|location|serial` (los índices del servidor cambian entre sesiones).

## Validación (antes de tocar hardware)

- Efectos: tipo existente en el catálogo, parámetros acotados (`EffectParams::sanitized`), plugin requerido instalado.
- `ZoneColors`: tantos colores como zonas reporta el dispositivo.
- `Effect`/`Off`/`ZoneColors` solo en dispositivos con modo Direct.
- `HardwareMode`: el modo existe; velocidad/brillo mapeados al rango real (incluidos rangos invertidos); dirección permitida por los flags; nº de colores dentro de `colors_min..colors_max`.
- `ResizeZone`: zona redimensionable y tamaño en rango.
- `SaveMode`: protocolo ≥ 3, flag `MANUAL_SAVE`, solo por acción explícita.
- `UPDATE_LEDS`: siempre exactamente `led_count` colores.

## Recuperación

La primera vez que se ve un dispositivo se guarda `{active_mode, mode, colors}` en SQLite (`recovery`).
"Restore original" reenvía ese modo (verificando que el índice sigue apuntando a un modo con el mismo nombre) y,
si aplica, sus colores; además deja de gestionar ese dispositivo. Opción de restaurar todo al salir.

## Almacenamiento

SQLite en `%APPDATA%\com.chromacore.app\chroma-core.db` (WAL): `settings`, `profiles` (JSON por perfil),
`recovery`, `plugins`. Plugins de terceros en `%APPDATA%\com.chromacore.app\plugins\<id>\`.

## Hilos

| Tarea | Tipo | Frecuencia |
|---|---|---|
| Supervisor de conexión | tokio | eventos |
| Render loop | tokio | 10–60 fps |
| Monitor de sensores | hilo | 0.5–10 s |
| Captura de audio + análisis | hilo + callback WASAPI | ~60 Hz, solo si está activado |
| Captura de pantalla | hilo | 30 Hz, solo si hay un efecto Ambient activo |
| Conflictos + autoactivación | tokio | 5 s |

## Seguridad

- Sin comandos arbitrarios de hardware, sin SMBus, sin firmware, sin drivers.
- Sin privilegios elevados: CHROMA CORE corre como usuario normal (OpenRGB es quien necesita admin para SMBus).
- Tauri: CSP estricta, capacidades mínimas (`src-tauri/capabilities/default.json`), solo la ventana `main`.
- LibreHardwareMonitor: solo URLs `localhost`.
- Plugins: ver [PLUGIN_API.md](PLUGIN_API.md).
