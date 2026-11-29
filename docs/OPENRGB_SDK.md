# Integración con OpenRGB SDK

Fuente: especificación oficial `Documentation/OpenRGBSDK.md` del repositorio de OpenRGB (GitLab), revisada para esta implementación.

## Versiones

| Protocolo | OpenRGB | Añade | Soporte |
|---|---|---|---|
| 0 | 0.3 | protocolo base | ✅ |
| 1 | 0.5 | versionado, vendor | ✅ |
| 2 | 0.6 | perfiles del servidor | ✅ |
| 3 | 0.7 | brillo en modos, `SaveMode` | ✅ |
| 4 | 0.9 | segmentos de zona, plugins | ✅ |
| 5 | 1.0rc1 | flags de zona/controlador, nombres alternativos de LED, rescan | ✅ |
| 6 | 1.0 (marcado como *no publicado*) | IDs únicos, modos por zona, ACKs… | ⏳ intencionadamente no negociado |

Negociación: el cliente envía `REQUEST_PROTOCOL_VERSION (40)` con su máximo (5); el servidor responde con el suyo;
se usa el mínimo. Un servidor v0 no responde → tras 1,5 s se asume v0.

## Formato

- Cabecera de 16 bytes: `"ORGB"`, `device` u32, `id` u32, `size` u32 (little‑endian).
- Cadenas: u16 de longitud (incluye NUL) + bytes.
- Color: 4 bytes `R, G, B, 0`.
- Campos `data_size` cuentan sus propios 4 bytes.
- Tamaño máximo aceptado por paquete: 64 MiB (protección de memoria).

## Paquetes usados

| ID | Nombre | Uso |
|---|---|---|
| 0 | REQUEST_CONTROLLER_COUNT | enumerar |
| 1 | REQUEST_CONTROLLER_DATA | datos completos (modos, zonas, matriz, segmentos, LEDs, colores) |
| 40 | REQUEST_PROTOCOL_VERSION | negociación |
| 50 | SET_CLIENT_NAME | "CHROMA CORE" visible en OpenRGB |
| 100 | DEVICE_LIST_UPDATED | (servidor) recarga con *debounce* de 400 ms |
| 140 | REQUEST_RESCAN_DEVICES | botón Rescan (v5) |
| 150–153 | PROFILE list/save/load/delete | perfiles del servidor (v2) |
| 1000 | RESIZEZONE | zonas ARGB |
| 1050 | UPDATELEDS | streaming de efectos |
| 1100 | SETCUSTOMMODE | pasar a Direct antes de transmitir |
| 1101 | UPDATEMODE | modos onboard / recuperación |
| 1102 | SAVEMODE | "Guardar en dispositivo" (v3) |

Tras `LOAD_PROFILE` la especificación indica que el cliente debe releer los controladores: el engine lo hace.

## Compatibilidad de dispositivos

- **Full**: tiene un modo `Direct` (o `Custom`/`Static`) con `HAS_PER_LED_COLOR` y LEDs → todos los efectos y Global Sync.
- **Onboard only**: sin modo Direct → solo modos hardware. Global Sync usa un modo equivalente si existe.
- **Not controllable**: sin modos ni LEDs.

## Plugins de OpenRGB

Los plugins de OpenRGB son bibliotecas Qt/C++ (`Q_DECLARE_INTERFACE`, IID `com.OpenRGBPluginInterface`,
`OPENRGB_PLUGIN_API_VERSION 3` en 0.9) que reciben un `ResourceManager*` dentro del proceso de OpenRGB y
dibujan widgets Qt. **No pueden cargarse en CHROMA CORE** (otro proceso, otro toolkit, acceso directo al
ResourceManager). Siguen funcionando dentro de OpenRGB en paralelo; para evitar conflictos, no apliques
efectos del Effects Plugin de OpenRGB a los mismos dispositivos que gestiona CHROMA CORE.
Las capacidades equivalentes (efectos, audio, ambient, sincronización con sensores, programación) se
ofrecen como plugins propios de CHROMA CORE.

## Reconexión y errores

- Desconexión detectada por EOF del lector o por comprobación cada 2 s.
- Backoff 1 → 2 → 4 → 8 → 15 s; botón "Connect" fuerza un intento.
- Cambiar host/puerto/nombre fuerza reconexión.
- Un error de comando se notifica a la UI y aborta el resto del lote (no se sigue escribiendo a ciegas).
