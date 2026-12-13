//! The fixed MVP slope: a 25° mountainside with an avalanche debris area.

/// Slope steepness (tan 25°).
pub const SLOPE_TAN: f32 = 0.466;

/// Avalanche debris area, in metres: `x` across the slope, `z` downhill.
pub const DEBRIS_MIN_X: f32 = -32.0;
pub const DEBRIS_MAX_X: f32 = 32.0;
pub const DEBRIS_MIN_Z: f32 = 0.0;
pub const DEBRIS_MAX_Z: f32 = 100.0;

/// Size of the playable terrain around the debris.
pub const TERRAIN_MIN_X: f32 = -90.0;
pub const TERRAIN_MAX_X: f32 = 90.0;
pub const TERRAIN_MIN_Z: f32 = -70.0;
pub const TERRAIN_MAX_Z: f32 = 170.0;

/// How much a point belongs to the debris area: 1 inside, 0 outside, smooth at the edges.
pub fn debris_factor(x: f32, z: f32) -> f32 {
    let edge = 6.0;
    let fx = ((x - DEBRIS_MIN_X).min(DEBRIS_MAX_X - x) / edge).clamp(0.0, 1.0);
    let fz = ((z - DEBRIS_MIN_Z).min(DEBRIS_MAX_Z - z) / edge).clamp(0.0, 1.0);
    smooth(fx) * smooth(fz)
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Rough, blocky bumps of the avalanche deposit.
fn debris_bumps(x: f32, z: f32) -> f32 {
    0.35 * (x * 0.9 + z * 0.3).sin() * (z * 0.7 - x * 0.2).cos()
        + 0.2 * (x * 2.1 + 1.3).sin() * (z * 1.7 + 0.4).sin()
        + 0.6 * (x * 0.13).cos() * (z * 0.11 + 1.0).sin()
}

/// Wind drifts on the untouched snow: long, soft ridges across the slope.
fn drifts(x: f32, z: f32) -> f32 {
    let ridge = (0.75 * x + 0.35 * z + 0.9 * (0.13 * z).sin()).sin();
    0.16 * ridge * (0.65 + 0.35 * (0.06 * x - 0.05 * z).cos())
}

/// The avalanche path runs down a gully: ridges rise on both sides of the debris, and broad
/// rolls shape the open snow, so the mountain catches light and shade.
fn relief(x: f32, z: f32) -> f32 {
    let side = smooth(((x.abs() - 38.0) / 20.0).clamp(0.0, 1.0));
    let ridges = side * (13.0 + 3.0 * (z * 0.045 + x.signum()).sin());
    let rolls = 2.6 * (x * 0.15 + 0.6).sin() * (z * 0.1).sin() + 1.2 * (x * 0.07 - z * 0.08).sin();
    // Rolls only on the open snow beside the debris and above the start, never under the start.
    let beside = smooth(((x.abs() - 33.0) / 8.0).clamp(0.0, 1.0));
    let above = smooth(((-z - 6.0) / 10.0).clamp(0.0, 1.0));
    ridges + rolls * beside.max(above)
}

/// Surface height (metres) at a horizontal position.
pub fn height(x: f32, z: f32) -> f32 {
    let slope = -z * SLOPE_TAN;
    // Gentle large-scale shape of the mountainside.
    let undulation = 1.5 * (x * 0.035).sin() + 1.0 * (z * 0.04 + x * 0.01).cos();
    // The deposit sits slightly higher than the surrounding snow.
    let d = debris_factor(x, z);
    let debris = d * (0.8 + debris_bumps(x, z));
    slope + undulation + debris + (1.0 - d) * (drifts(x, z) + relief(x, z))
}

/// Surface normal (not normalised to unit length by callers that only need direction).
pub fn normal(x: f32, z: f32) -> [f32; 3] {
    let e = 0.25;
    let dx = (height(x + e, z) - height(x - e, z)) / (2.0 * e);
    let dz = (height(x, z + e) - height(x, z - e)) / (2.0 * e);
    let len = (dx * dx + 1.0 + dz * dz).sqrt();
    [-dx / len, 1.0 / len, -dz / len]
}

pub fn in_debris(x: f32, z: f32) -> bool {
    (DEBRIS_MIN_X..=DEBRIS_MAX_X).contains(&x) && (DEBRIS_MIN_Z..=DEBRIS_MAX_Z).contains(&z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slope_goes_down_the_hill() {
        assert!(height(0.0, 80.0) < height(0.0, 0.0) - 20.0);
    }

    #[test]
    fn debris_sits_in_a_gully() {
        // Ridges on both sides of the avalanche path, the start left flat.
        let floor = height(0.0, 50.0);
        assert!(height(-70.0, 50.0) > floor + 6.0 && height(70.0, 50.0) > floor + 6.0);
        assert_eq!(relief(5.0, -3.0), 0.0);
    }

    #[test]
    fn debris_only_inside_area() {
        assert_eq!(debris_factor(0.0, 50.0), 1.0);
        assert_eq!(debris_factor(60.0, 50.0), 0.0);
        assert!(in_debris(0.0, 50.0) && !in_debris(0.0, -5.0));
    }
}
