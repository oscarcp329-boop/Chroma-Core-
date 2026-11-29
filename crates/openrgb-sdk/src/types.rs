//! Data model mirroring OpenRGB's RGBController, as transmitted by the SDK.

use serde::{Deserialize, Serialize};

/// 24-bit colour. On the wire OpenRGB packs it as 4 little-endian bytes
/// `R, G, B, 0` (i.e. `0x00BBGGRR`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const BLACK: Color = Color { r: 0, g: 0, b: 0 };
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
    pub fn to_wire(self) -> u32 {
        u32::from_le_bytes([self.r, self.g, self.b, 0])
    }
    pub fn from_wire(v: u32) -> Self {
        let [r, g, b, _] = v.to_le_bytes();
        Self { r, g, b }
    }
}

/// Device type as reported by OpenRGB. Unknown values are preserved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeviceType {
    Motherboard,
    Dram,
    Gpu,
    Cooler,
    LedStrip,
    Keyboard,
    Mouse,
    Mousemat,
    Headset,
    HeadsetStand,
    Gamepad,
    Light,
    Speaker,
    Virtual,
    Storage,
    Case,
    Microphone,
    Accessory,
    Keypad,
    Other(i32),
}

impl From<i32> for DeviceType {
    fn from(v: i32) -> Self {
        use DeviceType::*;
        match v {
            0 => Motherboard,
            1 => Dram,
            2 => Gpu,
            3 => Cooler,
            4 => LedStrip,
            5 => Keyboard,
            6 => Mouse,
            7 => Mousemat,
            8 => Headset,
            9 => HeadsetStand,
            10 => Gamepad,
            11 => Light,
            12 => Speaker,
            13 => Virtual,
            14 => Storage,
            15 => Case,
            16 => Microphone,
            17 => Accessory,
            18 => Keypad,
            o => Other(o),
        }
    }
}

impl DeviceType {
    pub fn to_wire(self) -> i32 {
        use DeviceType::*;
        match self {
            Motherboard => 0,
            Dram => 1,
            Gpu => 2,
            Cooler => 3,
            LedStrip => 4,
            Keyboard => 5,
            Mouse => 6,
            Mousemat => 7,
            Headset => 8,
            HeadsetStand => 9,
            Gamepad => 10,
            Light => 11,
            Speaker => 12,
            Virtual => 13,
            Storage => 14,
            Case => 15,
            Microphone => 16,
            Accessory => 17,
            Keypad => 18,
            Other(o) => o,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ZoneType {
    Single,
    Linear,
    Matrix,
    Other(i32),
}

impl From<i32> for ZoneType {
    fn from(v: i32) -> Self {
        match v {
            0 => ZoneType::Single,
            1 => ZoneType::Linear,
            2 => ZoneType::Matrix,
            o => ZoneType::Other(o),
        }
    }
}

impl ZoneType {
    pub fn to_wire(self) -> i32 {
        match self {
            ZoneType::Single => 0,
            ZoneType::Linear => 1,
            ZoneType::Matrix => 2,
            ZoneType::Other(o) => o,
        }
    }
}

/// Mode flag bits (`ModeFlags` in RGBController.h).
pub mod mode_flags {
    pub const HAS_SPEED: u32 = 1 << 0;
    pub const HAS_DIRECTION_LR: u32 = 1 << 1;
    pub const HAS_DIRECTION_UD: u32 = 1 << 2;
    pub const HAS_DIRECTION_HV: u32 = 1 << 3;
    pub const HAS_BRIGHTNESS: u32 = 1 << 4;
    pub const HAS_PER_LED_COLOR: u32 = 1 << 5;
    pub const HAS_MODE_SPECIFIC_COLOR: u32 = 1 << 6;
    pub const HAS_RANDOM_COLOR: u32 = 1 << 7;
    pub const MANUAL_SAVE: u32 = 1 << 8;
    pub const AUTOMATIC_SAVE: u32 = 1 << 9;
}

/// `MODE_DIRECTION_*` values.
pub mod direction {
    pub const LEFT: u32 = 0;
    pub const RIGHT: u32 = 1;
    pub const UP: u32 = 2;
    pub const DOWN: u32 = 3;
    pub const HORIZONTAL: u32 = 4;
    pub const VERTICAL: u32 = 5;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColorMode {
    None,
    PerLed,
    ModeSpecific,
    Random,
    Other(u32),
}

impl From<u32> for ColorMode {
    fn from(v: u32) -> Self {
        match v {
            0 => ColorMode::None,
            1 => ColorMode::PerLed,
            2 => ColorMode::ModeSpecific,
            3 => ColorMode::Random,
            o => ColorMode::Other(o),
        }
    }
}

impl ColorMode {
    pub fn to_wire(self) -> u32 {
        match self {
            ColorMode::None => 0,
            ColorMode::PerLed => 1,
            ColorMode::ModeSpecific => 2,
            ColorMode::Random => 3,
            ColorMode::Other(o) => o,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mode {
    pub name: String,
    /// Internal OpenRGB value; must be echoed back unchanged (protocol < 6).
    pub value: i32,
    pub flags: u32,
    pub speed_min: u32,
    pub speed_max: u32,
    pub brightness_min: u32,
    pub brightness_max: u32,
    pub colors_min: u32,
    pub colors_max: u32,
    pub speed: u32,
    pub brightness: u32,
    pub direction: u32,
    pub color_mode: ColorMode,
    pub colors: Vec<Color>,
}

impl Mode {
    pub fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }
    /// Speed range as (low, high) – OpenRGB allows min > max for inverted scales.
    pub fn speed_range(&self) -> (u32, u32) {
        (self.speed_min.min(self.speed_max), self.speed_min.max(self.speed_max))
    }
    pub fn brightness_range(&self) -> (u32, u32) {
        (
            self.brightness_min.min(self.brightness_max),
            self.brightness_min.max(self.brightness_max),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatrixMap {
    pub height: u32,
    pub width: u32,
    /// Row-major; `0xFFFFFFFF` marks an empty cell, otherwise a zone-relative LED index.
    pub map: Vec<u32>,
}

pub const MATRIX_NO_LED: u32 = 0xFFFF_FFFF;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    pub name: String,
    pub segment_type: i32,
    pub start_idx: u32,
    pub leds_count: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Zone {
    pub name: String,
    pub zone_type: ZoneType,
    pub leds_min: u32,
    pub leds_max: u32,
    pub leds_count: u32,
    pub matrix: Option<MatrixMap>,
    pub segments: Vec<Segment>,
    pub flags: u32,
}

impl Zone {
    /// Zones with a variable LED count (ARGB headers) can be resized.
    pub fn resizable(&self) -> bool {
        self.leds_min != self.leds_max
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Led {
    pub name: String,
    pub value: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Controller {
    /// Index on the server (protocol 0-5 address).
    pub index: u32,
    pub device_type: DeviceType,
    pub name: String,
    pub vendor: String,
    pub description: String,
    pub version: String,
    pub serial: String,
    pub location: String,
    pub active_mode: i32,
    pub modes: Vec<Mode>,
    pub zones: Vec<Zone>,
    pub leds: Vec<Led>,
    pub colors: Vec<Color>,
    pub led_alt_names: Vec<String>,
    pub flags: u32,
}

impl Controller {
    /// Index of the mode used for per-LED software control, if any.
    ///
    /// OpenRGB convention: a mode named "Direct" is the streaming mode; some
    /// devices only expose "Custom"/"Static" with per-LED colours.
    pub fn direct_mode_index(&self) -> Option<usize> {
        let per_led = |m: &Mode| m.has(mode_flags::HAS_PER_LED_COLOR);
        self.modes
            .iter()
            .position(|m| m.name.eq_ignore_ascii_case("direct") && per_led(m))
            .or_else(|| {
                self.modes.iter().position(|m| {
                    (m.name.eq_ignore_ascii_case("custom") || m.name.eq_ignore_ascii_case("static"))
                        && per_led(m)
                })
            })
    }

    /// Offset of each zone's first LED in the device-wide LED array.
    pub fn zone_offsets(&self) -> Vec<usize> {
        let mut acc = 0usize;
        self.zones
            .iter()
            .map(|z| {
                let o = acc;
                acc += z.leds_count as usize;
                o
            })
            .collect()
    }
}
