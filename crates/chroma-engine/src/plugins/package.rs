//! `.ccplugin` packages: a flat zip (or a directory, for development)
//! containing `plugin.json`, the WASM entry and optional extras.

use std::io::Read;
use std::path::Path;

use serde::Serialize;
use sha2::{Digest, Sha256};

use super::manifest::{valid_file_name, Manifest};
use super::{permission_infos, PermissionInfo};
use crate::{EngineError, Result};

const MAX_FILE: u64 = 8 * 1024 * 1024;
const MAX_TOTAL: u64 = 20 * 1024 * 1024;
const MAX_FILES: usize = 16;
const ALLOWED_EXTRA: &[&str] = &["README.md", "LICENSE", "LICENSE.txt", "effect.wat"];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackagePreview {
    pub manifest: Manifest,
    pub permissions: Vec<PermissionInfo>,
    pub files: Vec<String>,
    pub total_bytes: u64,
    pub already_installed_version: Option<String>,
}

fn err(m: impl Into<String>) -> EngineError {
    EngineError::Plugin(m.into())
}

/// Read every file of a package into memory, enforcing all limits.
fn read_files(path: &Path) -> Result<Vec<(String, Vec<u8>)>> {
    let mut files = Vec::new();
    let mut total = 0u64;
    let mut push = |name: String, data: Vec<u8>, files: &mut Vec<(String, Vec<u8>)>| -> Result<()> {
        if !valid_file_name(&name) {
            return Err(err(format!("invalid file name in package: {name}")));
        }
        total += data.len() as u64;
        if data.len() as u64 > MAX_FILE || total > MAX_TOTAL {
            return Err(err("package exceeds size limits"));
        }
        if files.len() >= MAX_FILES {
            return Err(err("too many files in package"));
        }
        files.push((name, data));
        Ok(())
    };
    if path.is_dir() {
        for e in std::fs::read_dir(path)? {
            let e = e?;
            let ft = e.file_type()?;
            if ft.is_symlink() || ft.is_dir() {
                return Err(err("packages must be flat and contain no links"));
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if e.metadata()?.len() > MAX_FILE {
                return Err(err("package exceeds size limits"));
            }
            let data = std::fs::read(e.path())?;
            push(name, data, &mut files)?;
        }
    } else {
        let f = std::fs::File::open(path)?;
        if f.metadata()?.len() > MAX_TOTAL {
            return Err(err("package exceeds size limits"));
        }
        let mut zip = zip::ZipArchive::new(f).map_err(|e| err(format!("not a valid .ccplugin archive: {e}")))?;
        if zip.len() > MAX_FILES {
            return Err(err("too many files in package"));
        }
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| err(e.to_string()))?;
            if entry.is_dir() {
                return Err(err("packages must be flat (no folders)"));
            }
            // `enclosed_name` rejects absolute paths and `..` traversal.
            let name = entry
                .enclosed_name()
                .and_then(|p| p.to_str().map(str::to_string))
                .ok_or_else(|| err("unsafe path in archive"))?;
            if entry.size() > MAX_FILE {
                return Err(err("package exceeds size limits"));
            }
            let mut data = Vec::new();
            entry.by_ref().take(MAX_FILE + 1).read_to_end(&mut data)?;
            push(name, data, &mut files)?;
        }
    }
    Ok(files)
}

fn sha256_hex(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

fn parse_and_verify(files: &[(String, Vec<u8>)]) -> Result<Manifest> {
    let mf = files.iter().find(|(n, _)| n == "plugin.json").ok_or_else(|| err("plugin.json missing"))?;
    let manifest: Manifest = serde_json::from_slice(&mf.1).map_err(|e| err(format!("plugin.json: {e}")))?;
    manifest.validate()?;
    let entry = files.iter().find(|(n, _)| *n == manifest.entry).ok_or_else(|| err("entry file missing"))?;
    if sha256_hex(&entry.1) != manifest.entry_sha256 {
        return Err(err("entry checksum mismatch: the package was modified or corrupted"));
    }
    for (n, _) in files {
        let known = n == "plugin.json"
            || *n == manifest.entry
            || manifest.screenshot.as_deref() == Some(n.as_str())
            || ALLOWED_EXTRA.contains(&n.as_str());
        if !known {
            return Err(err(format!("unexpected file in package: {n}")));
        }
    }
    if let Some(s) = &manifest.screenshot {
        if !files.iter().any(|(n, _)| n == s) {
            return Err(err("screenshot file missing"));
        }
    }
    // Structural WASM validation + import/permission check.
    super::wasm::CompiledEffect::compile(&manifest, &entry.1)?;
    Ok(manifest)
}

pub fn inspect(path: &Path) -> Result<PackagePreview> {
    let files = read_files(path)?;
    let manifest = parse_and_verify(&files)?;
    Ok(PackagePreview {
        permissions: permission_infos(&manifest.permissions),
        files: files.iter().map(|(n, _)| n.clone()).collect(),
        total_bytes: files.iter().map(|(_, d)| d.len() as u64).sum(),
        already_installed_version: None,
        manifest,
    })
}

/// Verify then copy the package into `dest` (replacing an older version).
pub fn install(path: &Path, dest: &Path) -> Result<(Manifest, Vec<u8>)> {
    let files = read_files(path)?;
    let manifest = parse_and_verify(&files)?;
    let tmp = dest.with_extension("installing");
    if tmp.exists() {
        std::fs::remove_dir_all(&tmp)?;
    }
    std::fs::create_dir_all(&tmp)?;
    for (n, d) in &files {
        std::fs::write(tmp.join(n), d)?;
    }
    if dest.exists() {
        std::fs::remove_dir_all(dest)?;
    }
    std::fs::rename(&tmp, dest)?;
    let bytes = files.into_iter().find(|(n, _)| *n == manifest.entry).map(|(_, d)| d).unwrap_or_default();
    Ok((manifest, bytes))
}

/// Re-verify an installed plugin directory at startup.
pub fn load_installed(dir: &Path) -> Result<(Manifest, Vec<u8>)> {
    let files = read_files(dir)?;
    let manifest = parse_and_verify(&files)?;
    if dir.file_name().and_then(|n| n.to_str()) != Some(manifest.id.as_str()) {
        return Err(err("plugin directory name does not match its id"));
    }
    let bytes = files.into_iter().find(|(n, _)| *n == manifest.entry).map(|(_, d)| d).unwrap_or_default();
    Ok((manifest, bytes))
}

pub fn sha256_of(bytes: &[u8]) -> String {
    sha256_hex(bytes)
}
