//! The fixed MVP slope: a 25° mountainside with an avalanche debris area.

use bevy::math::Vec2;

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

/// How much a point belongs to the debris: 1 inside, 0 outside, smooth at the edges. The
/// outline wanders (lobes and bays, longer tongues at the toe) but stays inside the debris area
/// of the rules (`in_debris`).
pub fn debris_factor(x: f32, z: f32) -> f32 {
    // How far the edge is pulled in from the rectangle: up to 9 m on the sides, 5 m at the top,
    // 18 m at the toe, where the debris ran out in tongues.
    let wobble = (noise(x * 0.07 + 7.3, z * 0.06 - 2.1) + 1.0) / 2.0;
    let toe = (noise(x * 0.07 - 4.0, 11.0) + 1.0) / 2.0;
    let fx = ((x - DEBRIS_MIN_X).min(DEBRIS_MAX_X - x) - 9.0 * wobble) / 5.0;
    let top = (z - DEBRIS_MIN_Z - 5.0 * wobble) / 4.0;
    let bottom = (DEBRIS_MAX_Z - z - 18.0 * toe * wobble.max(0.3)) / 5.0;
    smooth(fx.clamp(0.0, 1.0)) * smooth(top.clamp(0.0, 1.0)) * smooth(bottom.clamp(0.0, 1.0))
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Pseudo-random value in [-1, 1] for a lattice point.
fn hash(ix: i32, iz: i32) -> f32 {
    let mut h = (ix as u32).wrapping_mul(0x8da6_b343) ^ (iz as u32).wrapping_mul(0xd816_3841);
    h = (h ^ (h >> 13)).wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xff_ffff) as f32 / 0xff_ffff as f32 * 2.0 - 1.0
}

/// Smooth value noise in [-1, 1], with features about one unit apart.
pub fn noise(x: f32, z: f32) -> f32 {
    let (x0, z0) = (x.floor(), z.floor());
    let (tx, tz) = (smooth(x - x0), smooth(z - z0));
    let (ix, iz) = (x0 as i32, z0 as i32);
    let a = hash(ix, iz) + (hash(ix + 1, iz) - hash(ix, iz)) * tx;
    let b = hash(ix, iz + 1) + (hash(ix + 1, iz + 1) - hash(ix, iz + 1)) * tx;
    a + (b - a) * tz
}

/// The surface of the deposit, above its mean thickness: chaotic, at every scale.
fn debris_surface(x: f32, z: f32) -> f32 {
    // Broad lobes, and ridges stretched downhill, like the flow lines of the moving snow.
    let lobes = 0.55 * noise(x * 0.11, z * 0.09);
    let flow = 0.35 * noise(x * 0.45 + 13.0, z * 0.12);
    // Lumps a metre or two across, flattened on top and steep at the sides, like packed chunks.
    let chunks = 0.32 * (noise(x * 0.65 - 5.0, z * 0.6 + 3.0) * 1.6).clamp(-1.0, 1.0);
    // Small roughness.
    let rough = 0.11 * noise(x * 1.7 + 2.0, z * 1.8) + 0.05 * noise(x * 3.3, z * 3.1 - 8.0);
    lobes + flow + chunks + rough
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
    ridges + rolls * beside.max(above) + cliffs(x, z).0
}

/// Small cliff bands on the open mountain beside the avalanche path, where the slope is steep
/// enough for rock to break through: each a step down the slope (a rock face a few metres
/// high) with a gentler bench above it. Centre (x, z), downhill direction of the face (x, z),
/// half length along the face and face height, metres.
const CLIFFS: [(f32, f32, f32, f32, f32, f32); 7] = [
    // Above the release zone, on both sides of the ski tracks.
    (-62.0, -40.0, 0.25, 1.0, 16.0, 7.5),
    (58.0, -52.0, -0.2, 1.0, 14.0, 7.0),
    // On the ridges either side of the gully, facing down the slope.
    (-66.0, 22.0, 0.0, 1.0, 14.0, 7.0),
    (68.0, 48.0, 0.1, 1.0, 13.0, 8.0),
    (-60.0, 95.0, -0.15, 1.0, 15.0, 7.5),
    // Facing into the gully, on the inner side of the ridges.
    (-50.0, 62.0, 1.0, 0.35, 9.0, 5.5),
    (52.0, 118.0, -1.0, 0.3, 10.0, 6.0),
];

/// Height added by the cliff bands, and how much of a rock face there is (0 to 1).
fn cliffs(x: f32, z: f32) -> (f32, f32) {
    let (mut height, mut face) = (0.0, 0.0_f32);
    for (cx, cz, dx, dz, half, drop) in CLIFFS {
        let down = Vec2::new(dx, dz).normalize();
        let p = Vec2::new(x - cx, z - cz);
        let along = p.perp_dot(down);
        // Fades out at the ends, at uneven lengths.
        let ends = smooth(((half + 4.0 * noise(along * 0.2 + cx, cz) - along.abs()) / 6.0).clamp(0.0, 1.0));
        if ends == 0.0 {
            continue;
        }
        // The face line juts out and in (buttresses and gullies); its height varies.
        let s = p.dot(down) + 1.8 * noise(along * 0.35 + cz, cx);
        let drop = drop * ends * (0.75 + 0.25 * noise(along * 0.15 - cx, 3.0));
        // Steep face 2.5 m across; above it, a bench rising back to the slope over 14 m.
        let below = smooth(((s + 1.25) / 2.5).clamp(0.0, 1.0));
        let bench = smooth(((s + 14.0) / 12.75).clamp(0.0, 1.0));
        let rock = 4.0 * below * (1.0 - below);
        // Broken rock on the face.
        let rough = 0.45 * rock * ends * noise(x * 0.9 + 3.0, z * 0.9 - 7.0);
        height += drop * (bench - below) + rough;
        face = face.max(rock * ends);
    }
    (height, face)
}

/// Points along the foot-to-top middle of each cliff face, about `spacing` apart: where it is,
/// which way it faces (downhill, unit) and how high it is there.
pub fn cliff_faces(spacing: f32) -> Vec<(Vec2, Vec2, f32)> {
    let mut faces = Vec::new();
    for (cx, cz, dx, dz, half, drop) in CLIFFS {
        let down = Vec2::new(dx, dz).normalize();
        // Across the face, so that `p.dot(across)` is `along` in `cliffs`.
        let across = Vec2::new(down.y, -down.x);
        let n = ((2.0 * half + 8.0) / spacing) as i32;
        for i in 0..=n {
            let along = -half - 4.0 + i as f32 * spacing;
            let ends = smooth(((half + 4.0 * noise(along * 0.2 + cx, cz) - along.abs()) / 6.0).clamp(0.0, 1.0));
            if ends < 0.3 {
                continue;
            }
            let at = Vec2::new(cx, cz) + across * along - down * 1.8 * noise(along * 0.35 + cz, cx);
            faces.push((at, down, drop * ends * (0.75 + 0.25 * noise(along * 0.15 - cx, 3.0))));
        }
    }
    faces
}

/// How much of a bare rock face there is at (x, z), 0 to 1: the steep faces of the cliff bands.
pub fn rock(x: f32, z: f32) -> f32 {
    let face = cliffs(x, z).1;
    if face == 0.0 {
        return 0.0;
    }
    // Only where the face is really steep (more than about 32°), so its ends melt into the snow.
    face.powf(0.35) * smooth(((0.88 - normal(x, z)[1]) / 0.08).clamp(0.0, 1.0))
}

/// Surface height (metres) at a horizontal position.
pub fn height(x: f32, z: f32) -> f32 {
    let slope = -z * SLOPE_TAN;
    // Gentle large-scale shape of the mountainside.
    let undulation = 1.5 * (x * 0.035).sin() + 1.0 * (z * 0.04 + x * 0.01).cos();
    // The deposit sits slightly higher than the surrounding snow.
    let d = debris_factor(x, z);
    // Thicker towards the toe, where the snow piled up as it stopped.
    let thickness = 0.6 + 0.9 * ((z - DEBRIS_MIN_Z) / (DEBRIS_MAX_Z - DEBRIS_MIN_Z)).clamp(0.0, 1.0);
    let debris = d * (thickness + debris_surface(x, z)).max(0.15);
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
    fn cliff_faces_lie_on_the_steep_faces() {
        let faces = cliff_faces(2.5);
        assert!(faces.len() > 40);
        for (at, down, drop) in faces {
            // Off the avalanche path, and the ground drops along `down` across the face.
            assert!(at.x.abs() > DEBRIS_MAX_X + 10.0, "{at}");
            let fall = height(at.x - 1.5 * down.x, at.y - 1.5 * down.y) - height(at.x + 1.5 * down.x, at.y + 1.5 * down.y);
            assert!(fall > 0.5 * drop, "{at}: {fall} < {drop}");
            assert!(rock(at.x, at.y) > 0.5);
        }
    }

    #[test]
    fn noise_is_smooth_and_bounded() {
        for i in 0..2000 {
            let (x, z) = (i as f32 * 0.137 - 50.0, i as f32 * 0.071 + 3.0);
            let n = noise(x, z);
            assert!((-1.0..=1.0).contains(&n));
            // No jumps: a small step changes it a little.
            assert!((noise(x + 0.01, z) - n).abs() < 0.05);
        }
    }

    #[test]
    fn debris_deposit_stays_in_the_area() {
        for i in 0..200 {
            for j in 0..200 {
                let (x, z) = (-40.0 + i as f32 * 0.4, -8.0 + j as f32 * 0.6);
                if !in_debris(x, z) {
                    assert_eq!(debris_factor(x, z), 0.0, "({x}, {z})");
                }
            }
        }
        // Covers most of the area, with an irregular edge.
        assert_eq!(debris_factor(0.0, 50.0), 1.0);
    }

    #[test]
    fn debris_only_inside_area() {
        assert_eq!(debris_factor(0.0, 50.0), 1.0);
        assert_eq!(debris_factor(60.0, 50.0), 0.0);
        assert!(in_debris(0.0, 50.0) && !in_debris(0.0, -5.0));
    }
}
