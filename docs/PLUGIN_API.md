# CHROMA CORE Plugin API v1

## Tipos de plugin

- **Oficiales (built-in)**: módulos de la aplicación. "Instalar" activa la función y sus permisos.
  Effects, Hardware Monitor, Audio Visualizer, Game Sync, Ambient Lighting, Temperature Sync, Profile Scheduler, Custom Effects.
- **Terceros**: efectos en **WebAssembly**, ejecutados en un intérprete aislado (wasmi). Requieren el *Custom Effects Plugin*.

## Paquete `.ccplugin`

ZIP **plano** (sin carpetas) con:

| Archivo | Obligatorio |
|---|---|
| `plugin.json` | sí |
| el `entry` (`*.wasm`) | sí |
| captura (`png/jpg/webp`, la indicada en `screenshot`) | no |
| `README.md`, `LICENSE`, `LICENSE.txt`, `effect.wat` | no |

Cualquier otro archivo, rutas con `..`, enlaces o carpetas → rechazado. Límites: 8 MiB por archivo, 20 MiB en total, 16 archivos.

## `plugin.json`

```json
{
  "id": "dev.example.plasma",
  "name": "Plasma",
  "description": "…",
  "author": "Tu nombre",
  "version": "1.0.0",
  "api": "^1.0",
  "kind": "effect",
  "permissions": ["effects.render"],
  "entry": "effect.wasm",
  "entrySha256": "<sha256 hex en minúsculas del .wasm>",
  "screenshot": "shot.png",
  "homepage": "https://…",
  "license": "MIT"
}
```

Reglas: `id` en DNS inverso, minúsculas, 3–64 caracteres; `com.chromacore.*` reservado; `version` semver;
`api` es un requisito semver que debe aceptar la API del host (1.0.0); campos desconocidos → rechazado.

## Permisos

| Permiso | Concede | Terceros |
|---|---|---|
| `effects.render` | calcular colores (obligatorio) | ✅ |
| `audio.read` | imports `audio_level`, `audio_band` (niveles analizados, nunca audio crudo) | ✅ |
| `sensors.read` | import `metric` | ✅ |
| `process.list`, `screen.capture` | — | ❌ solo oficiales |

El usuario ve los permisos antes de instalar; el backend exige que la lista aceptada coincida exactamente.

## ABI del módulo

Exports obligatorios:

```wat
(memory (export "memory") 1)
(func (export "cc_init") (param $led_count i32) (result i32))   ;; devuelve puntero a buffer RGB (led_count*3 bytes)
(func (export "cc_render")
  (param $time f64) (param $dt f32) (param $speed f32) (param $intensity f32) (param $size f32)
  (param $color1 i32) (param $color2 i32))                       ;; colores 0x00RRGGBB; escribe en el buffer
```

Export opcional: `cc_position(index i32, x f32, y f32)` — se llama tras `cc_init` con la posición normalizada (0..1) de cada LED.

Imports opcionales (módulo `"chroma"`), solo con su permiso:

```wat
(import "chroma" "audio_level" (func (result f32)))                 ;; audio.read, 0..1
(import "chroma" "audio_band"  (func (param i32) (result f32)))     ;; audio.read, banda 0..15
(import "chroma" "metric"      (func (param i32 i32) (result f32))) ;; sensors.read, id UTF‑8 (ptr,len) p.ej. "cpu.temp"; NaN si no hay dato
```

Cualquier otro import (incluido WASI) → el paquete se rechaza.

## Límites de ejecución

- 20 M unidades de combustible por llamada; agotado → el efecto se detiene y pinta negro (la app sigue funcionando).
- Memoria máxima 32 MiB, una instancia por uso.
- Buffer fuera de memoria lineal → error.
- Máximo 8192 LEDs por llamada.

## Integridad

- `entrySha256` se verifica al inspeccionar, al instalar y en **cada arranque**.
- El módulo se compila y se ejecuta `cc_init` de prueba antes de aceptar el paquete.
- La desinstalación solo borra dentro de la carpeta de plugins (ruta canonicalizada).

## Ejemplo

`examples/plugins/plasma-gradient/` (WAT) y el empaquetador:

```bash
cargo run -p chroma-engine --example pack_plugin -- examples/plugins/plasma-gradient plasma.ccplugin
```

Desde Rust: compila un `cdylib` para `wasm32-unknown-unknown` sin `std` o con `std` sin imports WASI, exporta las funciones anteriores con `#[no_mangle] extern "C"`.
