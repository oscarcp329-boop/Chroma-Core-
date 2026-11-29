use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::Rgb;

/// Audio analysis results, produced by the audio capture module.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioFeatures {
    /// True while a capture stream is delivering samples.
    pub active: bool,
    /// Overall loudness, normalised 0..1 (after automatic gain).
    pub level: f32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    /// Log-spaced spectrum bands, 0..1, low to high frequency.
    pub bands: Vec<f32>,
    /// Set on frames where a bass onset was detected.
    pub beat: bool,
}

/// A downscaled capture of the screen (row-major).
#[derive(Debug, Clone, Default)]
pub struct ScreenSample {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Rgb>,
}

impl ScreenSample {
    pub fn average(&self, x0: usize, x1: usize, y0: usize, y1: usize) -> Rgb {
        let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
        for y in y0..y1.min(self.height) {
            for x in x0..x1.min(self.width) {
                let p = self.pixels[y * self.width + x];
                r += p.r as u32;
                g += p.g as u32;
                b += p.b as u32;
                n += 1;
            }
        }
        if n == 0 {
            return Rgb::BLACK;
        }
        Rgb::new((r / n) as u8, (g / n) as u8, (b / n) as u8)
    }
}

/// Everything an effect may read for one frame.
#[derive(Debug, Clone, Default)]
pub struct FrameInput {
    /// Seconds since the engine started (monotonic, shared by all devices).
    pub time: f64,
    /// Seconds since the previous frame.
    pub dt: f32,
    pub audio: Option<AudioFeatures>,
    /// Latest sensor values by metric id (only metrics that were really read).
    pub metrics: HashMap<String, f32>,
    pub screen: Option<ScreenSample>,
}
