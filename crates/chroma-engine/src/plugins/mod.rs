//! CHROMA CORE plugin system.
//!
//! * Built-in plugins are first-party modules compiled into the app. "Install"
//!   enables the feature (and its permissions), "uninstall" disables it.
//! * Third-party plugins (API v1) are sandboxed WebAssembly effect modules
//!   packaged as `.ccplugin` archives. They have no filesystem, network,
//!   process or hardware access; they can only compute colours, and read
//!   audio/sensor data when that permission was granted at install time.
//!
//! OpenRGB plugins (Qt C++ shared libraries loaded into OpenRGB's process)
//! are *not* loadable by CHROMA CORE. They keep running inside OpenRGB,
//! which keeps being the hardware backend.

pub mod builtin;
pub mod manifest;
pub mod package;
pub mod wasm;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use serde::Serialize;

use crate::store::Store;
use crate::{EngineError, Result};
pub use builtin::{BuiltinPlugin, BUILTINS};
pub use manifest::{Manifest, Permission, PLUGIN_API_VERSION};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginListing {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub version: String,
    pub builtin: bool,
    pub installed: bool,
    pub permissions: Vec<PermissionInfo>,
    pub compatibility: String,
    pub requires: Vec<String>,
    /// Effect id the store renders as a live preview "screenshot".
    pub preview_effect: Option<String>,
    /// File name of a bundled screenshot (third-party).
    pub screenshot: Option<String>,
    pub has_settings: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionInfo {
    pub id: String,
    pub description: String,
}

pub fn permission_infos(p: &[Permission]) -> Vec<PermissionInfo> {
    p.iter().map(|p| PermissionInfo { id: p.id().into(), description: p.describe().into() }).collect()
}

struct Installed {
    manifest: Manifest,
    dir: PathBuf,
    module: Option<wasm::CompiledEffect>,
    error: Option<String>,
}

pub struct PluginManager {
    dir: PathBuf,
    store: Arc<Store>,
    enabled: RwLock<HashSet<String>>,
    third_party: RwLock<HashMap<String, Installed>>,
}

impl PluginManager {
    pub fn new(dir: PathBuf, store: Arc<Store>) -> Result<Self> {
        std::fs::create_dir_all(&dir)?;
        let mut enabled: HashSet<String> =
            BUILTINS.iter().filter(|b| b.default_installed).map(|b| b.id.to_string()).collect();
        for (id, en, _) in store.plugin_states()? {
            if en {
                enabled.insert(id);
            } else {
                enabled.remove(&id);
            }
        }
        let pm = Self { dir, store, enabled: RwLock::new(enabled), third_party: RwLock::new(HashMap::new()) };
        pm.scan_installed();
        Ok(pm)
    }

    pub fn plugins_dir(&self) -> &Path {
        &self.dir
    }

    /// Load every third-party plugin found on disk, re-verifying integrity.
    fn scan_installed(&self) {
        let Ok(rd) = std::fs::read_dir(&self.dir) else { return };
        let mut map = HashMap::new();
        for e in rd.flatten() {
            let dir = e.path();
            if !dir.is_dir() {
                continue;
            }
            match package::load_installed(&dir) {
                Ok((manifest, bytes)) => {
                    let (module, error) = match wasm::CompiledEffect::compile(&manifest, &bytes) {
                        Ok(m) => (Some(m), None),
                        Err(e) => (None, Some(e.to_string())),
                    };
                    map.insert(manifest.id.clone(), Installed { manifest, dir, module, error });
                }
                Err(e) => tracing::warn!("ignoring plugin dir {}: {e}", dir.display()),
            }
        }
        if let Ok(mut g) = self.third_party.write() {
            *g = map;
        }
    }

    pub fn is_enabled(&self, id: &str) -> bool {
        self.enabled.read().map(|g| g.contains(id)).unwrap_or(false)
    }

    pub fn list(&self) -> Vec<PluginListing> {
        let mut out: Vec<PluginListing> = BUILTINS
            .iter()
            .map(|b| PluginListing {
                id: b.id.into(),
                name: b.name.into(),
                description: b.description.into(),
                author: "CHROMA CORE".into(),
                version: env!("CARGO_PKG_VERSION").into(),
                builtin: true,
                installed: self.is_enabled(b.id),
                permissions: permission_infos(b.permissions),
                compatibility: b.compatibility.into(),
                requires: b.requires.iter().map(|s| s.to_string()).collect(),
                preview_effect: b.preview_effect.map(str::to_string),
                screenshot: None,
                has_settings: b.has_settings,
                error: None,
            })
            .collect();
        if let Ok(tp) = self.third_party.read() {
            let mut v: Vec<_> = tp.values().collect();
            v.sort_by(|a, b| a.manifest.name.cmp(&b.manifest.name));
            for p in v {
                let m = &p.manifest;
                out.push(PluginListing {
                    id: m.id.clone(),
                    name: m.name.clone(),
                    description: m.description.clone(),
                    author: m.author.clone(),
                    version: m.version.to_string(),
                    builtin: false,
                    installed: true,
                    permissions: permission_infos(&m.permissions),
                    compatibility: format!("Plugin API {} · WebAssembly effect", m.api),
                    requires: vec![builtin::CUSTOM_EFFECTS.into()],
                    preview_effect: Some(format!("plugin:{}", m.id)),
                    screenshot: m.screenshot.clone(),
                    has_settings: false,
                    error: p.error.clone(),
                });
            }
        }
        out
    }

    /// Enable/disable a built-in plugin, honouring dependencies.
    pub fn set_builtin_installed(&self, id: &str, installed: bool) -> Result<()> {
        let b = BUILTINS.iter().find(|b| b.id == id).ok_or_else(|| EngineError::Plugin(format!("unknown plugin {id}")))?;
        if installed {
            for dep in b.requires {
                if !self.is_enabled(dep) {
                    let n = BUILTINS.iter().find(|x| x.id == *dep).map(|x| x.name).unwrap_or(dep);
                    return Err(EngineError::Plugin(format!("{} requires {} to be installed first", b.name, n)));
                }
            }
        } else {
            let dependents: Vec<&str> =
                BUILTINS.iter().filter(|x| x.requires.contains(&id) && self.is_enabled(x.id)).map(|x| x.name).collect();
            if !dependents.is_empty() {
                return Err(EngineError::Plugin(format!("uninstall {} first", dependents.join(", "))));
            }
        }
        self.store.set_plugin_state(id, installed, "{}")?;
        if let Ok(mut g) = self.enabled.write() {
            if installed {
                g.insert(id.into());
            } else {
                g.remove(id);
            }
        }
        Ok(())
    }

    /// Validate a package without installing it (for the consent dialog).
    pub fn inspect(&self, path: &Path) -> Result<package::PackagePreview> {
        package::inspect(path)
    }

    /// Install a package. The UI must have shown `inspect()` to the user and
    /// received consent for the listed permissions first.
    pub fn install(&self, path: &Path, accepted_permissions: &[String]) -> Result<PluginListing> {
        let preview = package::inspect(path)?;
        let requested: HashSet<&str> = preview.manifest.permissions.iter().map(|p| p.id()).collect();
        let accepted: HashSet<&str> = accepted_permissions.iter().map(String::as_str).collect();
        if requested != accepted {
            return Err(EngineError::Plugin("permissions were not accepted".into()));
        }
        let dest = self.dir.join(&preview.manifest.id);
        let (manifest, bytes) = package::install(path, &dest)?;
        let module = wasm::CompiledEffect::compile(&manifest, &bytes)?;
        let id = manifest.id.clone();
        if let Ok(mut g) = self.third_party.write() {
            g.insert(id.clone(), Installed { manifest, dir: dest, module: Some(module), error: None });
        }
        self.list().into_iter().find(|p| p.id == id).ok_or_else(|| EngineError::Plugin("install failed".into()))
    }

    pub fn uninstall(&self, id: &str) -> Result<()> {
        if BUILTINS.iter().any(|b| b.id == id) {
            return self.set_builtin_installed(id, false);
        }
        let removed = self.third_party.write().ok().and_then(|mut g| g.remove(id));
        let Some(p) = removed else { return Err(EngineError::Plugin(format!("plugin {id} is not installed"))) };
        // Only ever delete inside our own plugins directory.
        let canon_root = std::fs::canonicalize(&self.dir)?;
        let canon = std::fs::canonicalize(&p.dir)?;
        if !canon.starts_with(&canon_root) || canon == canon_root {
            return Err(EngineError::Plugin("refusing to delete outside the plugins directory".into()));
        }
        std::fs::remove_dir_all(canon)?;
        self.store.remove_plugin_state(id)?;
        Ok(())
    }

    pub fn screenshot_path(&self, id: &str) -> Option<PathBuf> {
        let g = self.third_party.read().ok()?;
        let p = g.get(id)?;
        p.manifest.screenshot.as_ref().map(|s| p.dir.join(s))
    }

    /// Which built-in plugin must be installed for an effect, if any.
    pub fn required_for_effect(kind: &str) -> Option<&'static str> {
        use chroma_effects::EffectCategory::*;
        if kind == "plugin" {
            return Some(builtin::CUSTOM_EFFECTS);
        }
        let info = chroma_effects::catalog().into_iter().find(|i| i.id == kind)?;
        match info.category {
            Advanced => Some(builtin::EFFECTS),
            Audio => Some(builtin::AUDIO),
            Screen => Some(builtin::AMBIENT),
            Sensor => Some(builtin::TEMP_SYNC),
            Basic | Plugin => None,
        }
    }

    /// Check an effect is allowed right now.
    pub fn check_effect(&self, spec: &chroma_effects::EffectSpec) -> Result<()> {
        if let Some(req) = Self::required_for_effect(&spec.kind) {
            if !self.is_enabled(req) {
                let name = BUILTINS.iter().find(|b| b.id == req).map(|b| b.name).unwrap_or(req);
                return Err(EngineError::Plugin(format!("this effect needs the {name} plugin")));
            }
        }
        if spec.kind == "plugin" {
            let id = spec.params.plugin.as_deref().unwrap_or("");
            let ok = self.third_party.read().map(|g| g.get(id).is_some_and(|p| p.module.is_some())).unwrap_or(false);
            if !ok {
                return Err(EngineError::Plugin(format!("plugin effect '{id}' is not installed")));
            }
        }
        Ok(())
    }

    /// Effects contributed by third-party plugins (for the effect library).
    pub fn plugin_effects(&self) -> Vec<(String, String, String)> {
        self.third_party
            .read()
            .map(|g| {
                g.values()
                    .filter(|p| p.module.is_some())
                    .map(|p| (p.manifest.id.clone(), p.manifest.name.clone(), p.manifest.description.clone()))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn create_plugin_effect(&self, id: &str) -> Result<Box<dyn chroma_effects::Effect>> {
        let g = self.third_party.read().map_err(|_| EngineError::Plugin("lock".into()))?;
        let p = g.get(id).ok_or_else(|| EngineError::Plugin(format!("plugin '{id}' not installed")))?;
        let m = p.module.as_ref().ok_or_else(|| EngineError::Plugin(p.error.clone().unwrap_or_default()))?;
        Ok(Box::new(m.instantiate()?))
    }
}
