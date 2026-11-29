//! What the user wants the LEDs to do. This is the content of a profile.

use std::collections::{BTreeMap, BTreeSet};

use chroma_effects::{EffectSpec, Rgb};
use serde::{Deserialize, Serialize};

/// Onboard effect executed by the device itself (no streaming).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareModeSettings {
    /// Mode name as reported by OpenRGB (indexes are not stable across devices).
    pub mode: String,
    /// 0..100, mapped onto the mode's real speed range.
    pub speed: Option<f32>,
    /// 0..100, mapped onto the mode's real brightness range.
    pub brightness: Option<f32>,
    /// OpenRGB MODE_DIRECTION_* value.
    pub direction: Option<u32>,
    pub colors: Vec<Rgb>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum DeviceAssignment {
    /// Software effect streamed through the Direct mode.
    #[serde(rename_all = "camelCase")]
    Effect { spec: EffectSpec },
    /// Static colour per zone (zone index order), sent once.
    #[serde(rename_all = "camelCase")]
    ZoneColors { colors: Vec<Rgb> },
    /// Onboard mode.
    #[serde(rename_all = "camelCase")]
    HardwareMode { settings: HardwareModeSettings },
    /// Device turned off (all LEDs black).
    Off,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LightingState {
    /// GLOBAL SYNC: one effect, one clock, spanning every compatible device.
    pub global_sync: Option<EffectSpec>,
    /// Devices left out of Global Sync (by device key).
    pub sync_excluded: BTreeSet<String>,
    /// Per-device assignments (used when the device is not in Global Sync).
    pub devices: BTreeMap<String, DeviceAssignment>,
}

impl LightingState {
    /// Validate effect kinds and sanitise every parameter.
    pub fn validated(mut self) -> crate::Result<Self> {
        let check = |spec: &mut EffectSpec| -> crate::Result<()> {
            if spec.kind != "plugin" && !chroma_effects::catalog().iter().any(|i| i.id == spec.kind) {
                return Err(crate::EngineError::Invalid(format!("unknown effect '{}'", spec.kind)));
            }
            spec.params = spec.params.clone().sanitized();
            Ok(())
        };
        if let Some(g) = &mut self.global_sync {
            check(g)?;
        }
        for a in self.devices.values_mut() {
            match a {
                DeviceAssignment::Effect { spec } => check(spec)?,
                DeviceAssignment::ZoneColors { colors } => colors.truncate(256),
                DeviceAssignment::HardwareMode { settings } => {
                    for v in [&mut settings.speed, &mut settings.brightness].into_iter().flatten() {
                        if !v.is_finite() {
                            *v = 50.0;
                        }
                        *v = v.clamp(0.0, 100.0);
                    }
                    settings.colors.truncate(64);
                }
                DeviceAssignment::Off => {}
            }
        }
        Ok(self)
    }

    pub fn in_sync(&self, key: &str) -> bool {
        self.global_sync.is_some() && !self.sync_excluded.contains(key)
    }
}
