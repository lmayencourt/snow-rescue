//! A rescue scenario: where the victim is buried.

use bevy::math::{Vec2, Vec3};

use super::{probe::Body, rng::Rng, terrain, transceiver::Transmitter};

#[derive(Clone, Debug)]
pub struct Scenario {
    pub body: Body,
    pub transmitter: Transmitter,
    /// Where the rescuer starts (x, z), at the top of the debris.
    pub start: Vec2,
}

impl Scenario {
    /// MVP scenario: one victim somewhere in the lower part of the debris, 0.8–1.8 m deep.
    pub fn generate(rng: &mut Rng) -> Self {
        let center = Vec2::new(
            rng.range(terrain::DEBRIS_MIN_X + 8.0, terrain::DEBRIS_MAX_X - 8.0),
            rng.range(35.0, terrain::DEBRIS_MAX_Z - 10.0),
        );
        let angle = rng.range(0.0, std::f32::consts::TAU);
        let along = Vec2::from_angle(angle);
        let depth = rng.range(0.8, 1.8);
        let surface = terrain::height(center.x, center.y);
        // The transceiver is worn on the chest, ~15 cm below the top of the body.
        let position = Vec3::new(center.x, surface - depth - 0.15, center.y);
        // Antenna roughly along the body, slightly tilted.
        let tilt = rng.range(-0.3, 0.3);
        let axis = Vec3::new(along.x, tilt, along.y).normalize();
        Self {
            body: Body { center, along, depth },
            transmitter: Transmitter { position, axis },
            start: Vec2::new(rng.range(-10.0, 10.0), terrain::DEBRIS_MIN_Z - 3.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn victims_are_in_the_debris_and_within_probe_reach() {
        let mut rng = Rng::new(7);
        for _ in 0..200 {
            let s = Scenario::generate(&mut rng);
            assert!(terrain::in_debris(s.body.center.x, s.body.center.y));
            assert!(s.body.depth <= super::super::probe::PROBE_LENGTH);
            assert!(!terrain::in_debris(s.start.x, s.start.y));
        }
    }
}
