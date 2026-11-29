use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use chroma_effects::{EffectParams, FrameInput, Layout, Rgb};
use chroma_engine::plugins::{builtin, package, PluginManager};
use chroma_engine::store::Store;

const GOOD: &str = include_str!("../../../examples/plugins/plasma-gradient/effect.wat");

fn manifest(wasm: &[u8], perms: &[&str]) -> serde_json::Value {
    serde_json::json!({
        "id": "dev.test.plasma", "name": "Test", "description": "d", "author": "me",
        "version": "1.2.3", "api": "^1.0", "kind": "effect", "permissions": perms,
        "entry": "effect.wasm", "entrySha256": package::sha256_of(wasm)
    })
}

fn zip_pkg(dir: &Path, files: &[(&str, Vec<u8>)]) -> std::path::PathBuf {
    let p = dir.join("p.ccplugin");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
    for (n, d) in files {
        z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(d).unwrap();
    }
    z.finish().unwrap();
    p
}

fn mgr(dir: &Path) -> PluginManager {
    PluginManager::new(dir.join("plugins"), Arc::new(Store::in_memory().unwrap())).unwrap()
}

#[test]
fn install_render_uninstall() {
    let tmp = tempfile::tempdir().unwrap();
    let wasm = wat::parse_str(GOOD).unwrap();
    let pkg = zip_pkg(tmp.path(), &[("plugin.json", manifest(&wasm, &["effects.render"]).to_string().into_bytes()), ("effect.wasm", wasm)]);
    let m = mgr(tmp.path());
    let preview = m.inspect(&pkg).unwrap();
    assert_eq!(preview.manifest.id, "dev.test.plasma");
    // Consent must match exactly.
    assert!(m.install(&pkg, &[]).is_err());
    m.install(&pkg, &["effects.render".into()]).unwrap();
    assert!(m.list().iter().any(|p| p.id == "dev.test.plasma" && p.installed));

    let mut fx = m.create_plugin_effect("dev.test.plasma").unwrap();
    let params = EffectParams { colors: vec![Rgb::new(255, 0, 0), Rgb::new(0, 0, 255)], ..Default::default() }.sanitized();
    let layout = Layout::linear(10);
    let mut out = vec![Rgb::BLACK; 10];
    fx.render(&FrameInput { time: 0.0, ..Default::default() }, &layout, &params, &mut out);
    assert_eq!(out[0], Rgb::new(0, 0, 255), "tri(0)=1 -> colour 2");
    assert!(out.iter().any(|c| c.r > 200), "gradient reaches colour 1");

    // Survives a restart (re-verified from disk).
    drop(m);
    let m = mgr(tmp.path());
    assert!(m.create_plugin_effect("dev.test.plasma").is_ok());
    m.uninstall("dev.test.plasma").unwrap();
    assert!(!tmp.path().join("plugins/dev.test.plasma").exists());
}

#[test]
fn rejects_checksum_mismatch() {
    let tmp = tempfile::tempdir().unwrap();
    let wasm = wat::parse_str(GOOD).unwrap();
    let mut mf = manifest(&wasm, &["effects.render"]);
    mf["entrySha256"] = "a".repeat(64).into();
    let pkg = zip_pkg(tmp.path(), &[("plugin.json", mf.to_string().into_bytes()), ("effect.wasm", wasm)]);
    let e = mgr(tmp.path()).inspect(&pkg).unwrap_err().to_string();
    assert!(e.contains("checksum"), "{e}");
}

#[test]
fn rejects_undeclared_imports() {
    let tmp = tempfile::tempdir().unwrap();
    let src = r#"(module (import "chroma" "audio_level" (func (result f32))) (memory (export "memory") 1)
        (func (export "cc_init") (param i32) (result i32) i32.const 0)
        (func (export "cc_render") (param f64 f32 f32 f32 f32 i32 i32)))"#;
    let wasm = wat::parse_str(src).unwrap();
    let pkg = zip_pkg(tmp.path(), &[("plugin.json", manifest(&wasm, &["effects.render"]).to_string().into_bytes()), ("effect.wasm", wasm.clone())]);
    let e = mgr(tmp.path()).inspect(&pkg).unwrap_err().to_string();
    assert!(e.contains("not granted"), "{e}");
    // With the permission it is accepted.
    let pkg = zip_pkg(tmp.path(), &[("plugin.json", manifest(&wasm, &["effects.render", "audio.read"]).to_string().into_bytes()), ("effect.wasm", wasm)]);
    mgr(tmp.path()).inspect(&pkg).unwrap();
}

#[test]
fn rejects_wasi_and_builtin_only_permissions() {
    let tmp = tempfile::tempdir().unwrap();
    let src = r#"(module (import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32)))
        (memory (export "memory") 1)
        (func (export "cc_init") (param i32) (result i32) i32.const 0)
        (func (export "cc_render") (param f64 f32 f32 f32 f32 i32 i32)))"#;
    let wasm = wat::parse_str(src).unwrap();
    let pkg = zip_pkg(tmp.path(), &[("plugin.json", manifest(&wasm, &["effects.render"]).to_string().into_bytes()), ("effect.wasm", wasm.clone())]);
    assert!(mgr(tmp.path()).inspect(&pkg).is_err());
    let pkg = zip_pkg(tmp.path(), &[("plugin.json", manifest(&wasm, &["effects.render", "screen.capture"]).to_string().into_bytes()), ("effect.wasm", wasm)]);
    assert!(mgr(tmp.path()).inspect(&pkg).unwrap_err().to_string().contains("not available"));
}

#[test]
fn infinite_loop_is_stopped_by_fuel() {
    let tmp = tempfile::tempdir().unwrap();
    let src = r#"(module (memory (export "memory") 1)
        (func (export "cc_init") (param i32) (result i32) i32.const 0)
        (func (export "cc_render") (param f64 f32 f32 f32 f32 i32 i32) (loop $l (br $l))))"#;
    let wasm = wat::parse_str(src).unwrap();
    let pkg = zip_pkg(tmp.path(), &[("plugin.json", manifest(&wasm, &["effects.render"]).to_string().into_bytes()), ("effect.wasm", wasm)]);
    let m = mgr(tmp.path());
    m.install(&pkg, &["effects.render".into()]).unwrap();
    let mut fx = m.create_plugin_effect("dev.test.plasma").unwrap();
    let mut out = vec![Rgb::WHITE; 4];
    let t = std::time::Instant::now();
    fx.render(&FrameInput::default(), &Layout::linear(4), &EffectParams::default(), &mut out);
    assert!(t.elapsed().as_secs() < 5);
    assert!(out.iter().all(|c| *c == Rgb::BLACK));
}

#[test]
fn rejects_path_traversal_and_extra_files() {
    let tmp = tempfile::tempdir().unwrap();
    let wasm = wat::parse_str(GOOD).unwrap();
    let mf = manifest(&wasm, &["effects.render"]).to_string().into_bytes();
    let pkg = zip_pkg(tmp.path(), &[("plugin.json", mf.clone()), ("effect.wasm", wasm.clone()), ("../evil.dll", vec![1])]);
    assert!(mgr(tmp.path()).inspect(&pkg).is_err());
    let pkg = zip_pkg(tmp.path(), &[("plugin.json", mf), ("effect.wasm", wasm), ("payload.exe", vec![1])]);
    assert!(mgr(tmp.path()).inspect(&pkg).unwrap_err().to_string().contains("unexpected file"));
}

#[test]
fn rejects_reserved_namespace_and_newer_api() {
    let tmp = tempfile::tempdir().unwrap();
    let wasm = wat::parse_str(GOOD).unwrap();
    let mut mf = manifest(&wasm, &["effects.render"]);
    mf["id"] = "com.chromacore.fake".into();
    let pkg = zip_pkg(tmp.path(), &[("plugin.json", mf.to_string().into_bytes()), ("effect.wasm", wasm.clone())]);
    assert!(mgr(tmp.path()).inspect(&pkg).is_err());
    let mut mf = manifest(&wasm, &["effects.render"]);
    mf["api"] = "^2.0".into();
    let pkg = zip_pkg(tmp.path(), &[("plugin.json", mf.to_string().into_bytes()), ("effect.wasm", wasm)]);
    assert!(mgr(tmp.path()).inspect(&pkg).unwrap_err().to_string().contains("API"));
}

#[test]
fn builtin_dependencies_are_enforced() {
    let tmp = tempfile::tempdir().unwrap();
    let m = mgr(tmp.path());
    assert!(m.is_enabled(builtin::TEMP_SYNC));
    assert!(m.set_builtin_installed(builtin::HW_MONITOR, false).is_err(), "Temperature Sync depends on it");
    m.set_builtin_installed(builtin::TEMP_SYNC, false).unwrap();
    m.set_builtin_installed(builtin::HW_MONITOR, false).unwrap();
    assert!(m.set_builtin_installed(builtin::TEMP_SYNC, true).is_err());
    assert!(!m.is_enabled(builtin::AUDIO), "audio capture is opt-in");
}
