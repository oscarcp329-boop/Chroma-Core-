use serde::{Deserialize, Serialize};

use crate::Rgb;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    #[default]
    Right,
    Left,
    Up,
    Down,
    Outward,
    Inward,
}

impl Direction {
    /// Project a point onto the animation axis (0..1).
    pub fn project(self, p: crate::Point) -> f32 {
        match self {
            Direction::Right => p.x,
            Direction::Left => 1.0 - p.x,
            Direction::Down => p.y,
            Direction::Up => 1.0 - p.y,
            Direction::Outward | Direction::Inward => {
                let d = ((p.x - 0.5).powi(2) + (p.y - 0.5).powi(2)).sqrt() * std::f32::consts::SQRT_2;
                if self == Direction::Outward { d } else { 1.0 - d }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ColorStop {
    pub value: f32,
    pub color: Rgb,
}

/// Binds an effect to a live sensor metric (e.g. "cpu.temp").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricBinding {
    pub metric: String,
    /// Sorted by value; colours are interpolated between stops.
    pub stops: Vec<ColorStop>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EffectParams {
    pub colors: Vec<Rgb>,
    /// 0..100
    pub speed: f32,
    /// 0..100 – effect specific (contrast, density, sensitivity...).
    pub intensity: f32,
    /// 0..100 – size / wavelength / tail length.
    pub size: f32,
    /// 0..100
    pub brightness: f32,
    /// 0..100
    pub saturation: f32,
    pub direction: Direction,
    /// Crossfade duration when this effect replaces another.
    pub transition_ms: u32,
    pub metric: Option<MetricBinding>,
    /// Name of a WASM plugin effect (only for kind == "plugin").
    pub plugin: Option<String>,
}

impl Default for EffectParams {
    fn default() -> Self {
        Self {
            colors: vec![Rgb::new(0x7C, 0x3A, 0xED), Rgb::new(0x25, 0x63, 0xEB)],
            speed: 50.0,
            intensity: 50.0,
            size: 50.0,
            brightness: 100.0,
            saturation: 100.0,
            direction: Direction::Right,
            transition_ms: 400,
            metric: None,
            plugin: None,
        }
    }
}

pub const MAX_COLORS: usize = 16;

impl EffectParams {
    /// Clamp every value into its valid range. Effects can then trust params.
    pub fn sanitized(mut self) -> Self {
        let c = |v: f32, d: f32| if v.is_finite() { v.clamp(0.0, 100.0) } else { d };
        self.speed = c(self.speed, 50.0);
        self.intensity = c(self.intensity, 50.0);
        self.size = c(self.size, 50.0);
        self.brightness = c(self.brightness, 100.0);
        self.saturation = c(self.saturation, 100.0);
        self.transition_ms = self.transition_ms.min(10_000);
        self.colors.truncate(MAX_COLORS);
        if self.colors.is_empty() {
            self.colors.push(Rgb::WHITE);
        }
        if let Some(m) = &mut self.metric {
            m.stops.retain(|s| s.value.is_finite());
            m.stops.sort_by(|a, b| a.value.total_cmp(&b.value));
            m.stops.truncate(MAX_COLORS);
        }
        self
    }

    pub fn color(&self, i: usize) -> Rgb {
        self.colors.get(i).copied().unwrap_or_else(|| self.colors[0])
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectSpec {
    /// Effect id from the registry (e.g. "rainbow").
    pub kind: String,
    #[serde(default)]
    pub params: EffectParams,
}
