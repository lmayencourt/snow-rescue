//! A generic three-antenna digital avalanche transceiver.
//!
//! The buried transceiver transmits a magnetic dipole field. The searching device measures that
//! field and shows:
//! * an estimated **distance**, derived from field strength (so it follows the curved flux lines
//!   and is not the straight-line distance), and
//! * a **direction**, along the local flux line, oriented towards a stronger signal.
//!
//! Search phases (design doc §3.2): no reading beyond receiving range (signal search), distance
//! and arrow in the coarse search, distance only below [`FINE_SEARCH_DISTANCE`] (fine search).

use bevy::math::{Vec2, Vec3};

/// Approximate receiving range of a digital transceiver, in metres: conservative (design.md §3.2
/// and §13).
pub const RECEIVE_RANGE: f32 = 50.0;
/// Below this displayed distance the arrow disappears (fine search).
pub const FINE_SEARCH_DISTANCE: f32 = 3.0;
/// Calibration of the distance estimate. With 1.5, the estimate is ~0.9× the real distance on
/// the transmitter axis and ~1.15× across it, like the curved path along a flux line.
const DISTANCE_CALIBRATION: f32 = 1.5;

/// A buried transmitting transceiver.
#[derive(Clone, Copy, Debug)]
pub struct Transmitter {
    pub position: Vec3,
    /// Unit vector of the transmitting antenna.
    pub axis: Vec3,
}

/// What the searching device shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// Displayed distance in metres.
    pub distance: f32,
    /// Horizontal world direction (x, z) to walk, `None` in the fine search.
    pub direction: Option<Vec2>,
}

impl Transmitter {
    /// Dipole field at a point (arbitrary units, moment 1).
    pub fn field(&self, point: Vec3) -> Vec3 {
        let r = point - self.position;
        let d = r.length().max(0.05);
        let r_hat = r / d;
        (3.0 * self.axis.dot(r_hat) * r_hat - self.axis) / (d * d * d)
    }

    /// Distance the device would display for a field of this strength.
    pub fn estimated_distance(field_strength: f32) -> f32 {
        (DISTANCE_CALIBRATION / field_strength.max(1e-12)).cbrt()
    }

    /// Noise-free reading at the device position, or `None` when out of range.
    pub fn read(&self, device: Vec3) -> Option<Reading> {
        let field = self.field(device);
        let distance = Self::estimated_distance(field.length());
        if distance > RECEIVE_RANGE {
            return None;
        }
        let direction = if distance < FINE_SEARCH_DISTANCE {
            None
        } else {
            self.flux_direction(device)
        };
        Some(Reading { distance, direction })
    }

    /// Horizontal direction of the flux line through `point`, oriented towards a stronger field.
    pub fn flux_direction(&self, point: Vec3) -> Option<Vec2> {
        let f = self.field(point);
        let h = Vec2::new(f.x, f.z).try_normalize()?;
        // A flux line has two directions: pick the one where the field gets stronger.
        let step = 0.5;
        let ahead = self.field(point + Vec3::new(h.x, 0.0, h.y) * step).length();
        let behind = self.field(point - Vec3::new(h.x, 0.0, h.y) * step).length();
        Some(if ahead >= behind { h } else { -h })
    }

    /// Traces a horizontal flux line at height `y` starting from `start`, following the arrow
    /// until it reaches the fine-search zone. Used for the debrief map.
    pub fn trace_flux_line(&self, start: Vec2, height_at: impl Fn(f32, f32) -> f32, device_height: f32) -> Vec<Vec2> {
        let mut points = vec![start];
        let mut p = start;
        for _ in 0..400 {
            let device = Vec3::new(p.x, height_at(p.x, p.y) + device_height, p.y);
            let Some(reading) = self.read(device) else { break };
            let Some(dir) = reading.direction else { break };
            p += dir * 0.5;
            points.push(p);
        }
        points
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tx() -> Transmitter {
        Transmitter { position: Vec3::new(0.0, -1.0, 0.0), axis: Vec3::X }
    }

    #[test]
    fn out_of_range_gives_no_reading() {
        assert!(tx().read(Vec3::new(0.0, 0.0, 80.0)).is_none());
    }

    #[test]
    fn distance_estimate_is_close_to_real_distance() {
        let t = tx();
        for p in [Vec3::new(20.0, -1.0, 0.0), Vec3::new(0.0, -1.0, 20.0), Vec3::new(14.0, -1.0, 14.0)] {
            let real = (p - t.position).length();
            let shown = t.read(p).unwrap().distance;
            assert!(shown > real * 0.85 && shown < real * 1.3, "real {real}, shown {shown}");
        }
    }

    #[test]
    fn arrow_disappears_in_fine_search() {
        let r = tx().read(Vec3::new(1.0, 0.0, 0.0)).unwrap();
        assert!(r.distance < FINE_SEARCH_DISTANCE);
        assert!(r.direction.is_none());
    }

    #[test]
    fn arrow_points_along_curved_flux_line_not_straight() {
        // Off-axis, the flux line is curved: the arrow is not aimed straight at the victim.
        let t = tx();
        let p = Vec3::new(10.0, -1.0, 10.0);
        let dir = t.read(p).unwrap().direction.unwrap();
        let straight = Vec2::new(-10.0, -10.0).normalize();
        assert!(dir.dot(straight) < 0.98);
    }

    #[test]
    fn following_the_arrow_reaches_the_victim() {
        let t = tx();
        let line = t.trace_flux_line(Vec2::new(25.0, 20.0), |_, _| -1.0, 0.0);
        let end = *line.last().unwrap();
        assert!(end.length() < FINE_SEARCH_DISTANCE + 0.5, "ended at {end}");
    }
}
