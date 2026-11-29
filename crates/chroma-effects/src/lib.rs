//! CHROMA CORE effects engine.
//!
//! Effects are pure software renderers: given a time, a spatial [`Layout`]
//! of LEDs and optional live inputs (audio features, sensor metrics, screen
//! samples), they fill a colour buffer. They know nothing about hardware;
//! the device engine decides where the frames go.

pub mod color;
pub mod effects;
pub mod input;
pub mod layout;
pub mod noise;
pub mod params;
pub mod registry;

pub use color::{Hsv, Rgb};
pub use input::{AudioFeatures, FrameInput, ScreenSample};
pub use layout::{Layout, Point};
pub use params::{ColorStop, Direction, EffectParams, EffectSpec, MetricBinding};
pub use registry::{create, catalog, EffectCategory, EffectError, EffectInfo, Requirement};

/// An effect instance. Implementations may keep state between frames
/// (particles, trails); they must tolerate the layout size changing.
pub trait Effect: Send {
    fn render(&mut self, input: &FrameInput, layout: &Layout, params: &EffectParams, out: &mut [Rgb]);
}

/// Speed 0..100 mapped to cycles per second on a log scale (0.05 Hz .. 3.2 Hz).
pub fn cycles_per_second(speed: f32) -> f32 {
    0.05 * 2f32.powf(speed.clamp(0.0, 100.0) / 100.0 * 6.0)
}

/// A spec bound to an effect instance, with brightness/saturation applied
/// as a final stage so every effect honours them uniformly.
pub struct EffectInstance {
    pub spec: EffectSpec,
    effect: Box<dyn Effect>,
}

impl EffectInstance {
    pub fn new(spec: EffectSpec) -> Result<Self, EffectError> {
        let spec = EffectSpec { kind: spec.kind, params: spec.params.sanitized() };
        let effect = registry::create(&spec.kind)?;
        Ok(Self { spec, effect })
    }

    /// Wrap an externally created effect (e.g. a WASM plugin effect).
    pub fn with_effect(spec: EffectSpec, effect: Box<dyn Effect>) -> Self {
        let spec = EffectSpec { kind: spec.kind, params: spec.params.sanitized() };
        Self { spec, effect }
    }

    pub fn set_params(&mut self, params: EffectParams) {
        self.spec.params = params.sanitized();
    }

    pub fn render(&mut self, input: &FrameInput, layout: &Layout, out: &mut [Rgb]) {
        debug_assert_eq!(layout.len(), out.len());
        self.effect.render(input, layout, &self.spec.params, out);
        let b = self.spec.params.brightness / 100.0;
        let s = self.spec.params.saturation / 100.0;
        if b < 0.999 || s < 0.999 {
            for c in out.iter_mut() {
                *c = c.desaturate(s).scale(b);
            }
        }
    }
}
