# ROADMAP

Estado al cerrar esta iteración. ✅ hecho y probado · 🟡 hecho, falta validación en hardware real · ⏳ pendiente.

## Fase 1 — Interfaz y dashboard ✅
- Shell Tauri 2 con barra de título propia, panel lateral, bandeja del sistema, instancia única.
- Dashboard: conexión, estadísticas, salida en vivo por dispositivo, perfiles rápidos, sensores, avisos de conflictos.

## Fase 2 — Conexión OpenRGB SDK ✅
- Cliente propio (`crates/openrgb-sdk`) para protocolos 0–5 según la especificación oficial.
- Negociación de versión (servidores v0 sin respuesta → v0), nombre de cliente, notificaciones, timeouts, límite de tamaño de paquete.
- Supervisor con reconexión automática y backoff exponencial (1 s → 15 s).
- Tests contra servidor de prueba en proceso y ✅ validado contra OpenRGB 0.9 oficial (compilado desde el código fuente, dispositivos de depuración: placa, RAM, GPU, teclado matricial de 152 LEDs, tira ARGB de 60): negociación v4, lectura completa, escritura verificada por relectura, reconexión automática y Global Sync desde la UI.
- Test reproducible en tu PC: `OPENRGB_LIVE=127.0.0.1:6742 cargo test -p openrgb-sdk --test live -- --ignored --nocapture`.

## Fase 3 — Detección y control de color ✅ / 🟡
- Vista de dispositivo con información real, zonas, LEDs, modos y compatibilidad.
- Color estático por zona, apagado, modos onboard validados, redimensionado de zonas, guardar en dispositivo (protocolo 3+).
- 🟡 Pendiente de probar con MSI Z390 Edge AC, G.Skill Trident Z, T-Force Delta y GPUs concretas.

## Fase 4 — Effects Engine ✅
- 23 efectos, parámetros comunes (colores, velocidad, intensidad, tamaño, dirección, brillo, saturación, transición).
- Layout espacial real (matrices de OpenRGB, zonas apiladas). Global Sync con reloj único.
- ⏳ Editor visual de posiciones (colocar dispositivos en un lienzo 2D para Global Sync).

## Fase 5 — Perfiles ✅
- 8 perfiles iniciales; CRUD, duplicar, export/import JSON versionado; activación al inicio, por horario y por proceso.
- Perfiles del servidor OpenRGB (listar/cargar/guardar/borrar).

## Fase 6 — Hardware Monitor ✅ / ⏳
- CPU/RAM (sysinfo), GPU NVIDIA (NVML), LibreHardwareMonitor (CPU temp en Windows, GPUs AMD/Intel).
- Reglas sensor → colores con umbrales, asignables a dispositivos o Global Sync.
- ⏳ FPS mediante PresentMon (requiere integración ETW; hoy se muestra como no disponible).

## Fase 7 — Plugin Store y API ✅
- 8 plugins oficiales con permisos y dependencias.
- API v1 para terceros: módulos WebAssembly aislados (wasmi), combustible por frame, límite de memoria,
  imports concedidos solo por permiso, SHA‑256, versión semver, paquetes `.ccplugin` planos.
- ⏳ Registro remoto de plugins (catálogo online firmado). Hoy la instalación de terceros es desde archivo.
- ⏳ Firma criptográfica de autor (ed25519) además del checksum.

## Fase 8 — Audio Reactive ✅ / 🟡
- WASAPI loopback vía cpal, selección de dispositivo, ganancia, suavizado, 5 efectos.
- 🟡 Validar latencia y AGC con varios dispositivos de salida.

## Fase 9 — Instalador Windows 11 ✅ (CI)
- NSIS (por usuario, inglés/español) + MSI; WebView2 bootstrapper. Construido en `windows-latest` por GitHub Actions.
- ⏳ Firma de código (certificado Authenticode) y actualizaciones automáticas (tauri-plugin-updater).
- ⏳ Opción de instalador para lanzar OpenRGB en modo servidor al iniciar sesión (solo con consentimiento).

## Siguientes mejoras
- Protocolo 6 de OpenRGB (IDs únicos, modos por zona) cuando se publique oficialmente.
- Captura de pantalla con DXGI Desktop Duplication (mejor rendimiento y juegos a pantalla completa).
- Localización completa de la UI (es/en).
