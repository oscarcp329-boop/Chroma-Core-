pub mod advanced;
pub mod basic;
pub mod reactive;

use crate::{Layout, Rgb};

/// Helper: per-LED projection on the animation axis.
pub(crate) fn axis<'a>(layout: &'a Layout, p: &crate::EffectParams) -> impl Iterator<Item = f32> + 'a {
    let d = p.direction;
    layout.points.iter().map(move |pt| d.project(*pt))
}

pub(crate) fn fill(out: &mut [Rgb], c: Rgb) {
    out.iter_mut().for_each(|o| *o = c);
}

/// Wavelength from the `size` param: 0 -> 0.15 of the layout, 100 -> 3x.
pub(crate) fn wavelength(size: f32) -> f32 {
    0.15 * 20f32.powf(size / 100.0)
}
