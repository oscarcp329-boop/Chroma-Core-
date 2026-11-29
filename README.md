# CHROMA CORE

Centro de control RGB para Windows con interfaz moderna, efectos personalizables y sistema de plugins.
Usa el **OpenRGB SDK** como backend de hardware: CHROMA CORE nunca escribe directamente en SMBus, USB
ni en drivers. OpenRGB detecta y controla los dispositivos, y CHROMA CORE le envía comandos documentados
y validados.

```
┌──────────────── CHROMA CORE (Tauri 2) ───────────────┐        ┌──────── OpenRGB ────────┐
│ React + TS UI  ──IPC──►  Rust engine                 │  TCP   │ SDK Server :6742        │
│                           ├─ openrgb-sdk (protocolo) ├───────►│ detección + drivers     │──► hardware
│                           ├─ chroma-effects (efectos)│        │ (SMBus, USB HID, …)     │
│                           ├─ perfiles (SQLite/JSON)  │        └─────────────────────────┘
│                           ├─ sensores, audio, pantalla
│                           └─ plugins (WASM aislado)  │
└──────────────────────────────────────────────────────┘
```

![Dashboard con Global Sync](docs/screenshots/dashboard-global-sync.png)

## Funcionalidades

| Área | Estado | Notas |
|---|---|---|
| Conexión OpenRGB SDK (protocolo 0–5) | ✅ | Negociación de versión, reconexión automática con backoff, notificaciones `DEVICE_LIST_UPDATED` |
| Detección de dispositivos | ✅ | Solo lo que OpenRGB reporta. Nombre, fabricante, modelo, bus, zonas, LEDs, modos, compatibilidad |
| Control de color por dispositivo / zona | ✅ | Validado contra el número real de zonas y LEDs |
| Modos hardware (onboard) | ✅ | Velocidad, brillo, dirección y colores mapeados a los rangos reales del modo; "Guardar en dispositivo" solo bajo petición explícita |
| Redimensionar zonas ARGB | ✅ | Dentro de `leds_min..leds_max` |
| **GLOBAL SYNC** | ✅ | Un efecto y un reloj sobre todos los dispositivos con modo Direct; los que solo tienen modos onboard reciben el modo equivalente (Static/Breathing/Rainbow/Wave…) o se marcan como no compatibles |
| Motor de efectos | ✅ | 7 básicos + 9 avanzados + Ambient + 5 de audio + Sensor Reactive; transiciones con fundido |
| Perfiles | ✅ | 8 iniciales, crear/editar/duplicar/borrar, export/import JSON, activación al inicio, por horario y por juego; perfiles del servidor OpenRGB |
| Monitor de hardware | ✅ | sysinfo (CPU/RAM), NVML (GPU NVIDIA), LibreHardwareMonitor opcional (temperatura CPU en Windows). FPS: sin fuente todavía, se muestra como no disponible |
| Audio reactivo | ✅ | WASAPI loopback (audio del sistema) o micrófono; FFT de 16 bandas, AGC y detección de beats |
| Plugin Store + API | ✅ | 8 plugins oficiales; plugins de terceros en WebAssembly aislado con permisos, verificación SHA‑256 y versión de API |
| Perfil de recuperación | ✅ | Estado original de cada dispositivo guardado la primera vez que se ve; restaurable en cualquier momento o al salir |
| Detección de conflictos | ✅ | Avisa si iCUE, Mystic Light, Armoury Crate, SignalRGB, etc. están en ejecución |
| Instalador Windows 11 | ✅ (CI) | NSIS + MSI generados por GitHub Actions (`.github/workflows/ci.yml`) |

## Requisitos

- Windows 10/11 x64 (WebView2 se instala automáticamente si falta).
- **OpenRGB 0.9 o superior** con el SDK Server activo (`SDK Server → Start Server`, o `OpenRGB.exe --server --startminimized`).
  Ejecútalo una vez como administrador para que detecte RAM y placa base por SMBus.
- Opcional: [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor) con *Remote Web Server* activo para la temperatura de la CPU.

## Desarrollo

```bash
npm install
npm run tauri dev          # app de escritorio con recarga en caliente
cargo test -p openrgb-sdk -p chroma-effects -p chroma-engine
npm run build              # typecheck + build del frontend
npx tauri build            # instalador (en Windows: target/release/bundle/{nsis,msi})
```

Empaquetar el plugin de ejemplo:

```bash
cargo run -p chroma-engine --example pack_plugin -- examples/plugins/plasma-gradient plasma-gradient.ccplugin
```

## Estructura

```
crates/openrgb-sdk     Cliente asíncrono independiente del protocolo OpenRGB SDK
crates/chroma-effects  Motor de efectos (sin dependencias de hardware)
crates/chroma-engine   Runtime: dispositivos, Global Sync, perfiles, sensores, audio, pantalla, plugins
src-tauri              Shell de escritorio: comandos IPC, bandeja, ventanas
src                    UI React + TypeScript + Tailwind
examples/plugins       Plugin WASM de ejemplo
docs/                  Arquitectura, protocolo, API de plugins, IPC, compatibilidad
```

Documentación: [ARCHITECTURE](docs/ARCHITECTURE.md) · [OPENRGB_SDK](docs/OPENRGB_SDK.md) · [PLUGIN_API](docs/PLUGIN_API.md) ·
[IPC](docs/IPC.md) · [HARDWARE_COMPATIBILITY](docs/HARDWARE_COMPATIBILITY.md) · [ROADMAP](ROADMAP.md)

## Principios

1. **Nada simulado.** Ningún dispositivo aparece si OpenRGB no lo reportó. Ningún sensor muestra un valor que no se leyó.
   Los efectos que dependen de audio, pantalla o sensores se quedan apagados si la fuente no existe.
2. **Seguridad del hardware.** Solo comandos documentados del SDK, validados contra lo que el dispositivo declara.
   Sin escrituras SMBus, sin firmware, sin instalar drivers. Nada se guarda en la memoria del dispositivo sin pedirlo.
3. **Estabilidad primero.** Reconexión automática, recuperación del estado original, límites de FPS por dispositivo.
