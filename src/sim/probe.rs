//! Probing: does a probe strike hit the buried person?

use bevy::math::Vec2;

/// Length of a typical avalanche probe, in metres.
pub const PROBE_LENGTH: f32 = 2.4;
/// Recommended spacing between probe strikes (design doc L6).
pub const PROBE_SPACING: f32 = 0.25;

/// A buried person, seen from above.
#[derive(Clone, Copy, Debug)]
pub struct Body {
    /// Horizontal centre (x, z).
    pub center: Vec2,
    /// Unit vector along the body (head to feet).
    pub along: Vec2,
    /// Depth of the top of the body below the surface, in metres.
    pub depth: f32,
}

impl Body {
    pub const HALF_LENGTH: f32 = 0.85;
    pub const HALF_WIDTH: f32 = 0.25;

    /// Depth of a hit at this horizontal position, or `None` if the probe misses.
    pub fn probe(&self, at: Vec2) -> Option<f32> {
        let d = at - self.center;
        let along = d.dot(self.along).abs();
        let across = d.dot(self.along.perp()).abs();
        let inside = along <= Self::HALF_LENGTH && across <= Self::HALF_WIDTH;
        (inside && self.depth <= PROBE_LENGTH).then_some(self.depth)
    }
}

/// Probe positions around `center` on a square grid with [`PROBE_SPACING`], within `radius`.
pub fn grid(center: Vec2, radius: f32) -> Vec<Vec2> {
    let n = (radius / PROBE_SPACING).floor() as i32;
    let mut points = Vec::new();
    for i in -n..=n {
        for j in -n..=n {
            let offset = Vec2::new(i as f32, j as f32) * PROBE_SPACING;
            if offset.length() <= radius + 1e-4 {
                points.push(center + offset);
            }
        }
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body() -> Body {
        Body { center: Vec2::ZERO, along: Vec2::X, depth: 1.2 }
    }

    #[test]
    fn hits_inside_misses_outside() {
        assert_eq!(body().probe(Vec2::new(0.5, 0.1)), Some(1.2));
        assert_eq!(body().probe(Vec2::new(0.1, 0.5)), None);
        assert_eq!(body().probe(Vec2::new(1.0, 0.0)), None);
    }

    #[test]
    fn too_deep_for_the_probe() {
        let b = Body { depth: 3.0, ..body() };
        assert_eq!(b.probe(Vec2::ZERO), None);
    }

    #[test]
    fn grid_spacing_finds_the_body() {
        // A 25 cm grid always contains at least one hit around the body.
        let g = grid(Vec2::new(0.13, -0.07), 1.5);
        assert!(g.iter().any(|p| body().probe(*p).is_some()));
    }
}
