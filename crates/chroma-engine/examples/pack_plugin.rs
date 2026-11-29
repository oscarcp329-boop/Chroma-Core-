//! Build a `.ccplugin` from a source folder containing `plugin.json` and
//! either `effect.wasm` or `effect.wat` (compiled here).
//!
//! cargo run -p chroma-engine --example pack_plugin -- <src-dir> <out.ccplugin>

use std::io::Write;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: pack_plugin <src-dir> <out.ccplugin>");
        std::process::exit(2);
    }
    let src = std::path::Path::new(&args[1]);
    let mut manifest: serde_json::Value = serde_json::from_slice(&std::fs::read(src.join("plugin.json"))?)?;
    let entry = manifest["entry"].as_str().ok_or("plugin.json: entry missing")?.to_string();
    let wasm = if src.join(&entry).exists() {
        std::fs::read(src.join(&entry))?
    } else {
        wat::parse_file(src.join("effect.wat"))?
    };
    manifest["entrySha256"] = chroma_engine::plugins::package::sha256_of(&wasm).into();
    let out = std::fs::File::create(&args[2])?;
    let mut zip = zip::ZipWriter::new(out);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("plugin.json", opts)?;
    zip.write_all(serde_json::to_string_pretty(&manifest)?.as_bytes())?;
    zip.start_file(&entry, opts)?;
    zip.write_all(&wasm)?;
    for extra in ["README.md", "LICENSE"] {
        if let Ok(b) = std::fs::read(src.join(extra)) {
            zip.start_file(extra, opts)?;
            zip.write_all(&b)?;
        }
    }
    if let Some(shot) = manifest["screenshot"].as_str() {
        zip.start_file(shot, opts)?;
        zip.write_all(&std::fs::read(src.join(shot))?)?;
    }
    zip.finish()?;
    println!("wrote {} (entry sha256 {})", args[2], manifest["entrySha256"]);
    Ok(())
}
