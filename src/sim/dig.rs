//! Excavation rules (design doc §3.4, lesson L7).
//!
//! Strategic shovelling: start downhill of the probe at about 1.5 × the burial depth and move
//! the snow aside. Starting right above the probe means lifting every block out of a deep, narrow
//! hole, which is much slower.

use bevy::math::Vec2;

/// Work done by a well-timed shovel stroke.
pub const GOOD_STROKE: f32 = 1.0;
/// Work done by a badly timed stroke.
pub const POOR_STROKE: f32 = 0.35;

/// Ideal distance downhill of the probe to start digging.
pub fn ideal_start_distance(depth: f32) -> f32 {
    1.5 * depth
}

/// Technique multiplier (1 = ideal, larger = more work) for a dig started at `start`,
/// given the probe position. `+y` of the vectors is downhill (world `z`).
pub fn technique_factor(depth: f32, probe: Vec2, start: Vec2) -> f32 {
    let offset = start - probe;
    let downhill = offset.y;
    let lateral = offset.x.abs();
    let ideal = ideal_start_distance(depth);
    // How far from the ideal distance, relative to it.
    let distance_error = ((downhill - ideal).abs() / ideal).min(1.5);
    let mut factor = 1.0 + 0.5 * distance_error;
    if downhill < 0.0 {
        // Uphill of the victim: snow has to be thrown uphill and the hole collapses.
        factor += 0.4;
    }
    if lateral > 1.0 {
        factor += 0.2 * (lateral - 1.0).min(2.0);
    }
    factor
}

/// Total work needed to uncover a victim at `depth`.
pub fn work_needed(depth: f32, technique_factor: f32) -> f32 {
    (8.0 + 18.0 * depth) * technique_factor
}

/// Maximum distance from the probe where digging can start.
pub const MAX_START_DISTANCE: f32 = 5.0;

/// The shovel rhythm: a cursor moving back and forth; strokes in the middle zone are good.
pub mod rhythm {
    /// Seconds for the cursor to go from one end to the other.
    pub const HALF_PERIOD: f32 = 0.6;
    /// Half width of the good zone, around the middle (cursor position 0.5).
    pub const GOOD_HALF_WIDTH: f32 = 0.14;

    /// Cursor position in `[0, 1]` at time `t` (seconds).
    pub fn cursor(t: f32) -> f32 {
        let phase = (t / HALF_PERIOD).rem_euclid(2.0);
        if phase < 1.0 { phase } else { 2.0 - phase }
    }

    pub fn is_good(cursor: f32) -> bool {
        (cursor - 0.5).abs() <= GOOD_HALF_WIDTH
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ideal_position_is_cheapest() {
        let probe = Vec2::ZERO;
        let depth = 1.2;
        let ideal = technique_factor(depth, probe, Vec2::new(0.0, 1.8));
        let above = technique_factor(depth, probe, Vec2::ZERO);
        let uphill = technique_factor(depth, probe, Vec2::new(0.0, -1.5));
        assert!((ideal - 1.0).abs() < 1e-5);
        assert!(above > ideal);
        assert!(uphill > above);
    }

    #[test]
    fn deeper_means_more_work() {
        assert!(work_needed(1.8, 1.0) > work_needed(0.8, 1.0));
    }

    #[test]
    fn rhythm_cursor_bounces() {
        assert_eq!(rhythm::cursor(0.0), 0.0);
        assert!((rhythm::cursor(rhythm::HALF_PERIOD) - 1.0).abs() < 1e-4);
        assert!(rhythm::is_good(rhythm::cursor(rhythm::HALF_PERIOD / 2.0)));
        assert!(!rhythm::is_good(0.0));
    }
}
