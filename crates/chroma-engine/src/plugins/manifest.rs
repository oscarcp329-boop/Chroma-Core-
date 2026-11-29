use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};

use crate::{EngineError, Result};

/// Version of the plugin API implemented by this build.
pub const PLUGIN_API_VERSION: Version = Version::new(1, 0, 0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Permission {
    #[serde(rename = "effects.render")]
    EffectsRender,
    #[serde(rename = "audio.read")]
    AudioRead,
    #[serde(rename = "sensors.read")]
    SensorsRead,
    /// Built-in only.
    #[serde(rename = "process.list")]
    ProcessList,
    /// Built-in only.
    #[serde(rename = "screen.capture")]
    ScreenCapture,
}

impl Permission {
    pub fn id(self) -> &'static str {
        match self {
            Permission::EffectsRender => "effects.render",
            Permission::AudioRead => "audio.read",
            Permission::SensorsRead => "sensors.read",
            Permission::ProcessList => "process.list",
            Permission::ScreenCapture => "screen.capture",
        }
    }
    pub fn describe(self) -> &'static str {
        match self {
            Permission::EffectsRender => "Compute LED colours for effects (no direct hardware access)",
            Permission::AudioRead => "Read analysed audio levels (never raw audio)",
            Permission::SensorsRead => "Read hardware sensor values (temperatures, loads)",
            Permission::ProcessList => "See the names of running programs",
            Permission::ScreenCapture => "Read a low-resolution sample of your screen",
        }
    }
    /// Permissions a third-party (WASM) plugin may request.
    pub fn allowed_for_third_party(self) -> bool {
        matches!(self, Permission::EffectsRender | Permission::AudioRead | Permission::SensorsRead)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginKind {
    Effect,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    /// Reverse-DNS identifier, e.g. `dev.example.plasma`.
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub version: Version,
    /// Plugin API requirement, e.g. `^1.0`.
    pub api: VersionReq,
    pub kind: PluginKind,
    pub permissions: Vec<Permission>,
    /// WASM file name inside the package.
    pub entry: String,
    /// Lowercase hex SHA-256 of the entry file.
    pub entry_sha256: String,
    #[serde(default)]
    pub screenshot: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
}

pub fn valid_file_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !s.starts_with('.')
        && !s.contains("..")
}

impl Manifest {
    pub fn validate(&self) -> Result<()> {
        let bad = |m: String| Err(EngineError::Plugin(m));
        let id_ok = self.id.len() >= 3
            && self.id.len() <= 64
            && self.id.contains('.')
            && self.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-')
            && !self.id.starts_with('.')
            && !self.id.ends_with('.')
            && !self.id.contains("..");
        if !id_ok {
            return bad(format!("invalid plugin id '{}' (use reverse-DNS, lowercase)", self.id));
        }
        if self.id.starts_with("com.chromacore.") {
            return bad("the com.chromacore.* namespace is reserved".into());
        }
        for (field, v, max) in [("name", &self.name, 48), ("author", &self.author, 64), ("description", &self.description, 400)] {
            if v.trim().is_empty() || v.chars().count() > max || v.chars().any(|c| c.is_control()) {
                return bad(format!("invalid {field}"));
            }
        }
        if !self.api.matches(&PLUGIN_API_VERSION) {
            return bad(format!("plugin needs API {}, this CHROMA CORE provides {}", self.api, PLUGIN_API_VERSION));
        }
        if !self.permissions.contains(&Permission::EffectsRender) {
            return bad("effect plugins must request effects.render".into());
        }
        if let Some(p) = self.permissions.iter().find(|p| !p.allowed_for_third_party()) {
            return bad(format!("permission {} is not available to third-party plugins", p.id()));
        }
        if !valid_file_name(&self.entry) || !self.entry.ends_with(".wasm") {
            return bad("entry must be a .wasm file in the package root".into());
        }
        if let Some(s) = &self.screenshot {
            let l = s.to_ascii_lowercase();
            if !valid_file_name(s) || !(l.ends_with(".png") || l.ends_with(".jpg") || l.ends_with(".jpeg") || l.ends_with(".webp")) {
                return bad("screenshot must be a png/jpg/webp in the package root".into());
            }
        }
        if self.entry_sha256.len() != 64 || !self.entry_sha256.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()) {
            return bad("entrySha256 must be 64 lowercase hex chars".into());
        }
        if let Some(h) = &self.homepage {
            if !h.starts_with("https://") {
                return bad("homepage must be https".into());
            }
        }
        Ok(())
    }
}
