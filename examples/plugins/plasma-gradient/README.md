# Plasma Gradient (example plugin)

Build the installable package from the repository root:

    cargo run -p chroma-engine --example pack_plugin -- examples/plugins/plasma-gradient plasma-gradient.ccplugin

The packer compiles `effect.wat` to `effect.wasm`, writes its SHA-256 into
`plugin.json` and zips the flat package. Install it from **Plugin Store → Install from file**
(requires the *Custom Effects Plugin*).
