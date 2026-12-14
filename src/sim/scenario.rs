//! A rescue scenario: where the victim is buried, and the snow blocks on the debris.

use bevy::math::{Vec2, Vec3};

use super::{
    blocks::{self, Block},
    probe::Body,
    rng::Rng,
    terrain,
    transceiver::Transmitter,
};

/// Difficulty levels (design doc §5), built from a few of the design variables: burial depth,
/// how far down the debris the victim is, obstacles and roughness, and time pressure.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Difficulty {
    Easy,
    #[default]
    Normal,
    Hard,
    /// The guided rescue: always the same easy burial, a clock that never runs out.
    Tutorial,
}

impl Difficulty {
    pub const ALL: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard];

    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Easy => "EASY",
            Difficulty::Normal => "NORMAL",
            Difficulty::Hard => "HARD",
            Difficulty::Tutorial => "TUTORIAL",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Difficulty::Easy => "Shallow burial close by, a few snow blocks, slower clock.",
            Difficulty::Normal => "Burial up to 1.8 m anywhere below, snow blocks to walk around.",
            Difficulty::Hard => "Deep burial far down, many big blocks, rough debris, faster clock.",
            Difficulty::Tutorial => "A guided rescue, step by step, with no time limit.",
        }
    }

    /// Burial depth range, metres (the probe is 2.4 m long).
    fn depth(self) -> (f32, f32) {
        match self {
            Difficulty::Easy | Difficulty::Tutorial => (0.6, 1.0),
            Difficulty::Normal => (0.8, 1.8),
            Difficulty::Hard => (1.5, 2.2),
        }
    }

    /// Range of distances down the debris (z) where the victim lies.
    fn victim_z(self) -> (f32, f32) {
        match self {
            Difficulty::Easy | Difficulty::Tutorial => (25.0, 55.0),
            Difficulty::Normal => (35.0, terrain::DEBRIS_MAX_Z - 10.0),
            Difficulty::Hard => (60.0, terrain::DEBRIS_MAX_Z - 8.0),
        }
    }

    /// Number of snow blocks and the largest half size of a block, metres.
    fn blocks(self) -> (usize, f32) {
        match self {
            Difficulty::Easy => (6, 1.6),
            Difficulty::Tutorial => (5, 1.3),
            Difficulty::Normal => (16, 2.2),
            Difficulty::Hard => (30, 2.8),
        }
    }

    /// Walking speed on the debris, relative to the normal debris speed.
    pub fn debris_speed(self) -> f32 {
        match self {
            Difficulty::Easy | Difficulty::Normal | Difficulty::Tutorial => 1.0,
            Difficulty::Hard => 0.8,
        }
    }

    /// Game seconds that pass for every real second (6: 1 game minute = 10 real seconds).
    /// Design doc §3: start values, to be tuned by playtesting.
    pub fn time_scale(self) -> f32 {
        match self {
            Difficulty::Easy | Difficulty::Tutorial => 5.0,
            Difficulty::Normal => 6.0,
            Difficulty::Hard => 7.5,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Scenario {
    pub difficulty: Difficulty,
    pub body: Body,
    pub transmitter: Transmitter,
    /// Where the rescuer starts (x, z), at the top of the debris.
    pub start: Vec2,
    /// Blocks of snow on the debris, never on the victim or at the start.
    pub blocks: Vec<Block>,
}

/// Where the victim lies in the tutorial (x, z).
const TUTORIAL_VICTIM: Vec2 = Vec2::new(9.0, 56.0);

/// Free space around the victim (probing grid, dig hole downhill) and the start, metres.
const BLOCK_CLEARANCE: f32 = 6.0;

impl Scenario {
    /// One victim in the debris, placed and buried according to the difficulty.
    pub fn generate(rng: &mut Rng, difficulty: Difficulty) -> Self {
        let (z_min, z_max) = difficulty.victim_z();
        let mut center = Vec2::new(
            rng.range(terrain::DEBRIS_MIN_X + 8.0, terrain::DEBRIS_MAX_X - 8.0),
            rng.range(z_min, z_max),
        );
        let angle = rng.range(0.0, std::f32::consts::TAU);
        let mut along = Vec2::from_angle(angle);
        let (d_min, d_max) = difficulty.depth();
        let mut depth = rng.range(d_min, d_max);
        if difficulty == Difficulty::Tutorial {
            // Always the same: out of range at the start, so the search begins without a
            // signal, and off to the side, so the path along the field line bends.
            center = TUTORIAL_VICTIM;
            along = Vec2::from_angle(0.6);
            depth = 0.8;
        }
        let surface = terrain::height(center.x, center.y);
        // The transceiver is worn on the chest, ~15 cm below the top of the body.
        let position = Vec3::new(center.x, surface - depth - 0.15, center.y);
        // Antenna roughly along the body, slightly tilted.
        let tilt = rng.range(-0.3, 0.3);
        let axis = Vec3::new(along.x, tilt, along.y).normalize();
        let start = if difficulty == Difficulty::Tutorial {
            Vec2::new(0.0, terrain::DEBRIS_MIN_Z - 3.0)
        } else {
            Vec2::new(rng.range(-10.0, 10.0), terrain::DEBRIS_MIN_Z - 3.0)
        };
        let (count, max_half) = difficulty.blocks();
        let blocks = blocks::scatter(rng, count, max_half, &[center, start], BLOCK_CLEARANCE);
        Self { difficulty, body: Body { center, along, depth }, transmitter: Transmitter { position, axis }, start, blocks }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn victims_are_in_the_debris_and_within_probe_reach() {
        let mut rng = Rng::new(7);
        for difficulty in Difficulty::ALL {
            for _ in 0..100 {
                let s = Scenario::generate(&mut rng, difficulty);
                assert!(terrain::in_debris(s.body.center.x, s.body.center.y));
                assert!(s.body.depth <= super::super::probe::PROBE_LENGTH);
                assert!(!terrain::in_debris(s.start.x, s.start.y));
            }
        }
    }

    #[test]
    fn the_tutorial_starts_out_of_range_of_a_victim_off_to_the_side() {
        let s = Scenario::generate(&mut Rng::new(1), Difficulty::Tutorial);
        let t = Scenario::generate(&mut Rng::new(99), Difficulty::Tutorial);
        assert_eq!((s.body.center, s.body.depth, s.start), (t.body.center, t.body.depth, t.start));
        assert!(terrain::in_debris(s.body.center.x, s.body.center.y));
        assert!(s.start.distance(s.body.center) > super::super::transceiver::RECEIVE_RANGE + 5.0);
        assert!(s.body.center.x.abs() > 5.0);
    }

    #[test]
    fn harder_means_more_blocks_and_deeper_burials() {
        let mut rng = Rng::new(11);
        let average = |rng: &mut Rng, d: Difficulty| {
            let runs: Vec<Scenario> = (0..50).map(|_| Scenario::generate(rng, d)).collect();
            let blocks = runs.iter().map(|s| s.blocks.len()).sum::<usize>() as f32 / 50.0;
            let depth = runs.iter().map(|s| s.body.depth).sum::<f32>() / 50.0;
            (blocks, depth)
        };
        let (easy, normal, hard) =
            (average(&mut rng, Difficulty::Easy), average(&mut rng, Difficulty::Normal), average(&mut rng, Difficulty::Hard));
        assert!(easy.0 < normal.0 && normal.0 < hard.0, "{easy:?} {normal:?} {hard:?}");
        assert!(easy.1 < normal.1 && normal.1 < hard.1);
        // Nearly every block fits, even on Hard.
        assert!(hard.0 > 27.0, "{hard:?}");
    }
}
