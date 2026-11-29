use serde::Serialize;
use thiserror::Error;

use crate::effects::{advanced::*, basic::*, reactive::*};
use crate::{Direction, Effect, EffectParams, Rgb};

#[derive(Debug, Error)]
pub enum EffectError {
    #[error("unknown effect '{0}'")]
    Unknown(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EffectCategory {
    Basic,
    Advanced,
    Audio,
    Sensor,
    Screen,
    Plugin,
}

/// Live input an effect needs to show anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Requirement {
    Audio,
    Sensors,
    Screen,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub category: EffectCategory,
    pub description: &'static str,
    pub requires: Option<Requirement>,
    /// Which generic params the effect reacts to (the UI hides the rest).
    pub uses: &'static [&'static str],
    pub defaults: EffectParams,
}

fn d(colors: &[Rgb], speed: f32, dir: Direction) -> EffectParams {
    EffectParams { colors: colors.to_vec(), speed, direction: dir, ..Default::default() }
}

const VIOLET: Rgb = Rgb::new(0x7C, 0x3A, 0xED);
const BLUE: Rgb = Rgb::new(0x25, 0x63, 0xEB);
const CYAN: Rgb = Rgb::new(0x06, 0xB6, 0xD4);
const PINK: Rgb = Rgb::new(0xEC, 0x48, 0x99);

const ALL: &[&str] = &["colors", "speed", "intensity", "size", "direction", "brightness", "saturation", "transition"];

pub fn catalog() -> Vec<EffectInfo> {
    use EffectCategory::*;
    use Requirement as R;
    let r = Direction::Right;
    vec![
        EffectInfo { id: "static", name: "Static Color", category: Basic, description: "One solid colour on every LED.", requires: None, uses: &["colors", "brightness", "saturation", "transition"], defaults: d(&[VIOLET], 0.0, r) },
        EffectInfo { id: "breathing", name: "Breathing", category: Basic, description: "Smooth fade in and out, cycling the palette.", requires: None, uses: &["colors", "speed", "intensity", "brightness", "saturation", "transition"], defaults: d(&[VIOLET, BLUE], 35.0, r) },
        EffectInfo { id: "rainbow", name: "Rainbow", category: Basic, description: "Flowing rainbow across the layout.", requires: None, uses: &["speed", "size", "direction", "brightness", "saturation", "transition"], defaults: d(&[], 45.0, r) },
        EffectInfo { id: "color_cycle", name: "Color Cycle", category: Basic, description: "All LEDs travel together through the palette or hue wheel.", requires: None, uses: &["colors", "speed", "brightness", "saturation", "transition"], defaults: d(&[VIOLET], 40.0, r) },
        EffectInfo { id: "pulse", name: "Pulse", category: Basic, description: "Sharp flash with exponential decay.", requires: None, uses: &["colors", "speed", "intensity", "brightness", "saturation", "transition"], defaults: d(&[VIOLET, CYAN], 40.0, r) },
        EffectInfo { id: "wave", name: "Wave", category: Basic, description: "Colour wave travelling over a background colour.", requires: None, uses: ALL, defaults: d(&[VIOLET, Rgb::new(10, 10, 30)], 50.0, r) },
        EffectInfo { id: "color_shift", name: "Color Shift", category: Basic, description: "Slow crossfade through the palette.", requires: None, uses: &["colors", "speed", "size", "direction", "brightness", "saturation", "transition"], defaults: d(&[VIOLET, BLUE, CYAN], 40.0, r) },
        EffectInfo { id: "meteor", name: "Meteor", category: Advanced, description: "Bright head with a sparkling, fading tail.", requires: None, uses: ALL, defaults: d(&[Rgb::WHITE, VIOLET], 50.0, r) },
        EffectInfo { id: "fire", name: "Fire", category: Advanced, description: "Noise-driven flames. Give 3+ colours for a custom palette.", requires: None, uses: ALL, defaults: d(&[], 55.0, Direction::Up) },
        EffectInfo { id: "aurora", name: "Aurora", category: Advanced, description: "Soft drifting polar-light bands.", requires: None, uses: ALL, defaults: d(&[], 35.0, r) },
        EffectInfo { id: "twinkle", name: "Twinkle", category: Advanced, description: "Random LEDs sparkle in palette colours.", requires: None, uses: &["colors", "speed", "intensity", "brightness", "saturation", "transition"], defaults: d(&[Rgb::WHITE, VIOLET, BLUE], 50.0, r) },
        EffectInfo { id: "spectrum", name: "Spectrum", category: Advanced, description: "Full hue spectrum spread over the layout, slowly rotating.", requires: None, uses: &["speed", "intensity", "direction", "brightness", "saturation", "transition"], defaults: d(&[], 30.0, r) },
        EffectInfo { id: "ripple", name: "Ripple", category: Advanced, description: "Rings expanding from random points.", requires: None, uses: &["colors", "speed", "intensity", "size", "brightness", "saturation", "transition"], defaults: d(&[VIOLET, BLUE, CYAN], 50.0, r) },
        EffectInfo { id: "gradient_wave", name: "Gradient Wave", category: Advanced, description: "Palette gradient scrolling along the layout.", requires: None, uses: &["colors", "speed", "size", "direction", "brightness", "saturation", "transition"], defaults: d(&[VIOLET, BLUE, CYAN, PINK], 45.0, r) },
        EffectInfo { id: "dual_color_wave", name: "Dual Color Wave", category: Advanced, description: "Two colour waves moving in opposite directions.", requires: None, uses: &["colors", "speed", "size", "direction", "brightness", "saturation", "transition"], defaults: d(&[VIOLET, CYAN], 45.0, r) },
        EffectInfo { id: "matrix", name: "Matrix", category: Advanced, description: "Falling digital rain.", requires: None, uses: ALL, defaults: d(&[Rgb::new(0, 255, 70)], 50.0, Direction::Down) },
        EffectInfo { id: "ambient", name: "Ambient Lighting", category: Screen, description: "Mirrors the colours at the top edge of your screen.", requires: Some(R::Screen), uses: &["speed", "size", "direction", "brightness", "saturation"], defaults: d(&[], 60.0, r) },
        EffectInfo { id: "audio_bass", name: "Bass Reactive", category: Audio, description: "Flashes with bass energy.", requires: Some(R::Audio), uses: &["colors", "speed", "intensity", "brightness", "saturation"], defaults: d(&[VIOLET, PINK], 50.0, r) },
        EffectInfo { id: "audio_spectrum", name: "Audio Spectrum", category: Audio, description: "Frequency bands mapped along the layout.", requires: Some(R::Audio), uses: &["colors", "intensity", "direction", "brightness", "saturation"], defaults: d(&[], 50.0, r) },
        EffectInfo { id: "audio_equalizer", name: "Equalizer", category: Audio, description: "VU-meter bars with peak hold.", requires: Some(R::Audio), uses: &["colors", "intensity", "direction", "brightness", "saturation"], defaults: d(&[Rgb::new(0, 255, 120), Rgb::new(255, 220, 0), Rgb::new(255, 0, 40)], 50.0, r) },
        EffectInfo { id: "audio_wave", name: "Music Wave", category: Audio, description: "Loudness history scrolling along the layout.", requires: Some(R::Audio), uses: &["colors", "speed", "intensity", "direction", "brightness", "saturation"], defaults: d(&[BLUE, VIOLET, PINK], 50.0, r) },
        EffectInfo { id: "audio_pulse", name: "Audio Pulse", category: Audio, description: "Changes colour on every beat.", requires: Some(R::Audio), uses: &["colors", "speed", "intensity", "brightness", "saturation"], defaults: d(&[VIOLET, BLUE, CYAN, PINK], 50.0, r) },
        EffectInfo { id: "metric", name: "Sensor Reactive", category: Sensor, description: "Colour follows a hardware sensor through custom thresholds.", requires: Some(R::Sensors), uses: &["speed", "brightness", "saturation"], defaults: d(&[], 30.0, r) },
    ]
}

pub fn create(kind: &str) -> Result<Box<dyn Effect>, EffectError> {
    Ok(match kind {
        "static" => Box::new(Static),
        "breathing" => Box::new(Breathing),
        "rainbow" => Box::new(Rainbow),
        "color_cycle" => Box::new(ColorCycle),
        "pulse" => Box::new(Pulse),
        "wave" => Box::new(Wave),
        "color_shift" => Box::new(ColorShift),
        "meteor" => Box::<Meteor>::default(),
        "fire" => Box::new(Fire),
        "aurora" => Box::new(Aurora),
        "twinkle" => Box::<Twinkle>::default(),
        "spectrum" => Box::new(Spectrum),
        "ripple" => Box::<Ripple>::default(),
        "gradient_wave" => Box::new(GradientWave),
        "dual_color_wave" => Box::new(DualColorWave),
        "matrix" => Box::<Matrix>::default(),
        "ambient" => Box::<Ambient>::default(),
        "audio_bass" => Box::<BassReactive>::default(),
        "audio_spectrum" => Box::new(AudioSpectrum),
        "audio_equalizer" => Box::<Equalizer>::default(),
        "audio_wave" => Box::<MusicWave>::default(),
        "audio_pulse" => Box::<AudioPulse>::default(),
        "metric" => Box::<MetricReactive>::default(),
        other => return Err(EffectError::Unknown(other.into())),
    })
}
