//! Lighting profiles: CRUD, built-in presets, JSON import/export.

use chroma_effects::{Direction, EffectParams, EffectSpec, Rgb};
use serde::{Deserialize, Serialize};

use crate::lighting::LightingState;
use crate::store::Store;
use crate::{EngineError, Result};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleRule {
    /// 0 = Monday … 6 = Sunday. Empty = every day.
    #[serde(default)]
    pub days: Vec<u8>,
    /// "HH:MM" local time.
    pub start: String,
    pub end: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AutoActivation {
    pub on_startup: bool,
    /// Used by the Profile Scheduler plugin.
    pub schedules: Vec<ScheduleRule>,
    /// Executable names (e.g. "cs2.exe"), used by the Game Sync plugin.
    pub processes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub builtin: bool,
    pub lighting: LightingState,
    #[serde(default)]
    pub auto: AutoActivation,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

pub const EXPORT_FORMAT: &str = "chroma-core-profile";
pub const EXPORT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct ExportFile {
    format: String,
    version: u32,
    profile: Profile,
}

pub type LocalTime = chrono::DateTime<chrono::Local>;

pub fn local_now() -> LocalTime {
    chrono::Local::now()
}

pub fn now() -> String {
    chrono::Local::now().to_rfc3339()
}

pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    format!("p{:x}{:04x}", t.as_millis(), N.fetch_add(1, Ordering::Relaxed) & 0xFFFF)
}

fn validate_schedule(r: &ScheduleRule) -> Result<()> {
    let ok = |s: &str| chrono::NaiveTime::parse_from_str(s, "%H:%M").is_ok();
    if !ok(&r.start) || !ok(&r.end) {
        return Err(EngineError::Invalid(format!("invalid time range {}-{}", r.start, r.end)));
    }
    if r.days.iter().any(|d| *d > 6) {
        return Err(EngineError::Invalid("day must be 0..6".into()));
    }
    Ok(())
}

pub fn validate(mut p: Profile) -> Result<Profile> {
    p.name = p.name.trim().chars().take(64).collect();
    if p.name.is_empty() {
        return Err(EngineError::Invalid("profile name is empty".into()));
    }
    p.description = p.description.chars().take(512).collect();
    p.lighting = p.lighting.validated()?;
    for r in &p.auto.schedules {
        validate_schedule(r)?;
    }
    p.auto.processes = p
        .auto
        .processes
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s.len() < 260 && !s.contains(['/', '\\']))
        .collect();
    Ok(p)
}

fn sync(kind: &str, colors: &[Rgb], speed: f32, brightness: f32, dir: Direction) -> LightingState {
    LightingState {
        global_sync: Some(EffectSpec {
            kind: kind.into(),
            params: EffectParams { colors: colors.to_vec(), speed, brightness, direction: dir, ..Default::default() },
        }),
        ..Default::default()
    }
}

pub fn builtin_profiles() -> Vec<Profile> {
    let h = |s: &str| Rgb::from_hex(s).unwrap();
    let r = Direction::Right;
    let mk = |id: &str, name: &str, desc: &str, lighting: LightingState| Profile {
        id: id.into(),
        name: name.into(),
        description: desc.into(),
        builtin: true,
        lighting,
        auto: AutoActivation::default(),
        created_at: now(),
        updated_at: now(),
    };
    vec![
        mk("builtin-gaming", "Gaming", "Fast violet/red wave across every device.", sync("wave", &[h("#FF1744"), h("#7C3AED")], 70.0, 100.0, r)),
        mk("builtin-minimal", "Minimal", "Soft neutral white at low brightness.", sync("static", &[h("#E6E6F0")], 0.0, 35.0, r)),
        mk("builtin-cyberpunk", "Cyberpunk", "Neon pink, cyan and yellow gradient.", sync("gradient_wave", &[h("#FF2A6D"), h("#05D9E8"), h("#F9F871"), h("#D300C5")], 45.0, 100.0, r)),
        mk("builtin-arctic", "Arctic", "Icy aurora in white and glacier blues.", sync("aurora", &[h("#E0F7FF"), h("#5BC0EB"), h("#1E3A8A")], 30.0, 90.0, r)),
        mk("builtin-sunset", "Sunset", "Warm orange to magenta gradient.", sync("gradient_wave", &[h("#FF6B35"), h("#F7931E"), h("#E1306C"), h("#833AB4")], 25.0, 90.0, r)),
        mk("builtin-rainbow", "Rainbow", "Classic flowing rainbow.", sync("rainbow", &[], 45.0, 100.0, r)),
        mk("builtin-productivity", "Productivity", "Calm cool white, no motion.", sync("static", &[h("#DDE8FF")], 0.0, 60.0, r)),
        mk("builtin-night", "Night Mode", "Dim amber, easy on the eyes.", sync("static", &[h("#FF6A00")], 0.0, 12.0, r)),
    ]
}

pub struct Profiles<'a> {
    pub store: &'a Store,
}

impl Profiles<'_> {
    pub fn seed_builtins(&self) -> Result<()> {
        if self.store.profile_count()? == 0 {
            for p in builtin_profiles() {
                self.save(p)?;
            }
        }
        Ok(())
    }

    pub fn list(&self) -> Result<Vec<Profile>> {
        Ok(self.store.profiles_raw()?.iter().filter_map(|s| serde_json::from_str(s).ok()).collect())
    }

    pub fn get(&self, id: &str) -> Result<Profile> {
        self.list()?.into_iter().find(|p| p.id == id).ok_or_else(|| EngineError::Invalid(format!("profile {id} not found")))
    }

    pub fn save(&self, p: Profile) -> Result<Profile> {
        let mut p = validate(p)?;
        if p.id.is_empty() {
            p.id = new_id();
        }
        if p.created_at.is_empty() {
            p.created_at = now();
        }
        p.updated_at = now();
        self.store.upsert_profile(&p.id, &p.name, &serde_json::to_string(&p)?, p.builtin, &p.created_at, &p.updated_at)?;
        Ok(p)
    }

    pub fn duplicate(&self, id: &str) -> Result<Profile> {
        let mut p = self.get(id)?;
        p.id = new_id();
        p.name = format!("{} (copy)", p.name).chars().take(64).collect();
        p.builtin = false;
        p.created_at = String::new();
        p.auto = AutoActivation::default();
        self.save(p)
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        if !self.store.delete_profile(id)? {
            return Err(EngineError::Invalid(format!("profile {id} not found")));
        }
        Ok(())
    }

    pub fn export_json(&self, id: &str) -> Result<String> {
        let p = self.get(id)?;
        Ok(serde_json::to_string_pretty(&ExportFile { format: EXPORT_FORMAT.into(), version: EXPORT_VERSION, profile: p })?)
    }

    /// Import a profile file. Always stored as a new, non built-in profile.
    pub fn import_json(&self, json: &str) -> Result<Profile> {
        if json.len() > 2 * 1024 * 1024 {
            return Err(EngineError::Invalid("profile file too large".into()));
        }
        let f: ExportFile = serde_json::from_str(json)?;
        if f.format != EXPORT_FORMAT {
            return Err(EngineError::Invalid("not a CHROMA CORE profile".into()));
        }
        if f.version > EXPORT_VERSION {
            return Err(EngineError::Invalid(format!("profile format v{} is newer than supported v{EXPORT_VERSION}", f.version)));
        }
        let mut p = f.profile;
        p.id = new_id();
        p.builtin = false;
        p.created_at = String::new();
        self.save(p)
    }

    pub fn restore_builtins(&self) -> Result<()> {
        for p in builtin_profiles() {
            self.save(p)?;
        }
        Ok(())
    }
}
