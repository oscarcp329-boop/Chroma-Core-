/// Normalised LED position; both axes in 0..1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// Spatial arrangement of a set of LEDs (index = LED index).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Layout {
    pub points: Vec<Point>,
}

impl Layout {
    pub fn len(&self) -> usize {
        self.points.len()
    }
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// `n` LEDs on a horizontal line.
    pub fn linear(n: usize) -> Self {
        let points = (0..n)
            .map(|i| Point { x: if n > 1 { i as f32 / (n - 1) as f32 } else { 0.5 }, y: 0.5 })
            .collect();
        Self { points }
    }

    /// From a row-major matrix map (`None` = empty cell, `Some(i)` = LED i).
    /// LEDs missing from the map are placed on a line under the matrix.
    pub fn matrix(width: usize, height: usize, cells: &[Option<usize>], led_count: usize) -> Self {
        let mut points: Vec<Option<Point>> = vec![None; led_count];
        for (ci, cell) in cells.iter().enumerate() {
            if let Some(led) = cell {
                if *led < led_count {
                    let (cx, cy) = (ci % width.max(1), ci / width.max(1));
                    points[*led] = Some(Point {
                        x: if width > 1 { cx as f32 / (width - 1) as f32 } else { 0.5 },
                        y: if height > 1 { cy as f32 / (height - 1) as f32 } else { 0.5 },
                    });
                }
            }
        }
        let fallback = Layout::linear(led_count);
        Self {
            points: points.into_iter().enumerate().map(|(i, p)| p.unwrap_or(fallback.points[i])).collect(),
        }
    }

    /// Concatenate layouts, laying each part side by side along X.
    /// Used by Global Sync so one effect spans every device.
    pub fn side_by_side(parts: &[&Layout]) -> Self {
        let n = parts.len().max(1) as f32;
        let mut points = Vec::new();
        for (i, l) in parts.iter().enumerate() {
            for p in &l.points {
                // Each part gets its own slot with a small gap so neighbours never overlap.
                points.push(Point { x: (i as f32 + 0.05 + p.x * 0.9) / n, y: p.y });
            }
        }
        // Renormalise X so the far edges are exactly 0 and 1.
        if let (Some(min), Some(max)) = (
            points.iter().map(|p| p.x).reduce(f32::min),
            points.iter().map(|p| p.x).reduce(f32::max),
        ) {
            if max > min {
                for p in &mut points {
                    p.x = (p.x - min) / (max - min);
                }
            }
        }
        Self { points }
    }

    /// Concatenate layouts without moving any point.
    pub fn concat(parts: &[Layout]) -> Self {
        Self { points: parts.iter().flat_map(|l| l.points.iter().copied()).collect() }
    }
}
