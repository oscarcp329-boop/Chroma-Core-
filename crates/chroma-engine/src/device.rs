//! Device view model: identity, capabilities and spatial layout derived
//! from what OpenRGB actually reported. Nothing here is guessed.

use chroma_effects::{Layout, Point};
use openrgb_sdk::{mode_flags, Controller, DeviceType, ZoneType, MATRIX_NO_LED};
use serde::Serialize;

/// Stable identity across reconnects (server indexes may change).
pub fn device_key(c: &Controller) -> String {
    let raw = format!("{}|{}|{}|{}", c.vendor, c.name, c.location, c.serial);
    // FNV-1a 64 – short, stable, dependency free.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in raw.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Compatibility {
    /// Has a Direct/per-LED mode: every software effect and Global Sync work.
    Full,
    /// Only onboard (hardware) modes can be selected.
    HardwareModesOnly,
    /// Reported by OpenRGB but exposes no LEDs or modes to control.
    NotControllable,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub key: String,
    pub index: u32,
    pub kind: DeviceType,
    pub kind_label: &'static str,
    pub name: String,
    pub vendor: String,
    pub description: String,
    pub version: String,
    pub serial: String,
    pub location: String,
    /// "SMBus", "USB HID", "PCI/I2C", ... derived from OpenRGB's location string.
    pub bus: String,
    pub led_count: usize,
    pub compatibility: Compatibility,
    pub direct_mode: Option<usize>,
    pub controller: Controller,
}

pub fn kind_label(t: DeviceType) -> &'static str {
    use DeviceType::*;
    match t {
        Motherboard => "Motherboard",
        Dram => "RAM",
        Gpu => "GPU",
        Cooler => "Cooler / Fan",
        LedStrip => "LED Strip / ARGB",
        Keyboard => "Keyboard",
        Mouse => "Mouse",
        Mousemat => "Mousemat",
        Headset => "Headset",
        HeadsetStand => "Headset Stand",
        Gamepad => "Gamepad",
        Light => "Light",
        Speaker => "Speaker",
        Virtual => "Virtual",
        Storage => "Storage",
        Case => "Case",
        Microphone => "Microphone",
        Accessory => "Accessory",
        Keypad => "Keypad",
        Other(_) => "Other",
    }
}

fn bus_from_location(loc: &str) -> String {
    let l = loc.to_ascii_lowercase();
    if l.starts_with("i2c") {
        "SMBus / I²C".into()
    } else if l.starts_with("hid") {
        "USB HID".into()
    } else if l.starts_with("usb") || l.contains("libusb") {
        "USB".into()
    } else if l.starts_with("com") || l.contains("serial") || l.starts_with("/dev/tty") {
        "Serial".into()
    } else if l.starts_with("ip") || l.contains("tcp") || l.contains("udp") || l.contains("e1.31") {
        "Network".into()
    } else if loc.is_empty() {
        "Unknown".into()
    } else {
        loc.split(':').next().unwrap_or(loc).trim().to_string()
    }
}

impl DeviceInfo {
    pub fn from_controller(c: Controller) -> Self {
        let direct = c.direct_mode_index();
        let led_count = c.colors.len();
        let compatibility = if direct.is_some() && led_count > 0 {
            Compatibility::Full
        } else if !c.modes.is_empty() {
            Compatibility::HardwareModesOnly
        } else {
            Compatibility::NotControllable
        };
        Self {
            key: device_key(&c),
            index: c.index,
            kind: c.device_type,
            kind_label: kind_label(c.device_type),
            name: c.name.clone(),
            vendor: c.vendor.clone(),
            description: c.description.clone(),
            version: c.version.clone(),
            serial: c.serial.clone(),
            location: c.location.clone(),
            bus: bus_from_location(&c.location),
            led_count,
            compatibility,
            direct_mode: direct,
            controller: c,
        }
    }

    pub fn supports_software_effects(&self) -> bool {
        self.compatibility == Compatibility::Full
    }

    pub fn find_mode(&self, name: &str) -> Option<usize> {
        self.controller.modes.iter().position(|m| m.name.eq_ignore_ascii_case(name))
    }

    pub fn mode_supports_colors(&self, idx: usize) -> bool {
        self.controller.modes.get(idx).is_some_and(|m| m.has(mode_flags::HAS_MODE_SPECIFIC_COLOR))
    }
}

/// Spatial layout of every LED of a device. Zones are stacked vertically;
/// matrix zones use their real matrix map, linear zones spread along X.
pub fn build_layout(c: &Controller) -> Layout {
    let total = c.colors.len();
    let zones = &c.zones;
    if zones.is_empty() {
        return Layout::linear(total);
    }
    let nz = zones.len();
    let mut points = Vec::with_capacity(total);
    for (zi, z) in zones.iter().enumerate() {
        let n = z.leds_count as usize;
        let band_top = zi as f32 / nz as f32;
        let band_h = 1.0 / nz as f32;
        let zone_layout = match (&z.matrix, z.zone_type) {
            (Some(m), ZoneType::Matrix) => {
                let cells: Vec<Option<usize>> =
                    m.map.iter().map(|&v| if v == MATRIX_NO_LED { None } else { Some(v as usize) }).collect();
                Layout::matrix(m.width as usize, m.height as usize, &cells, n)
            }
            _ => Layout::linear(n),
        };
        for p in zone_layout.points {
            let y = if nz == 1 { p.y } else { band_top + band_h * (0.15 + 0.7 * p.y) };
            points.push(Point { x: p.x, y });
        }
    }
    // Some controllers report LEDs outside of any zone; keep sizes consistent.
    points.truncate(total);
    while points.len() < total {
        let i = points.len();
        points.push(Point { x: i as f32 / total.max(1) as f32, y: 1.0 });
    }
    Layout { points }
}
