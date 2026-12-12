//! Game rules and simulation models, kept free of rendering code so they can be unit tested.
//!
//! Coordinate convention (shared with the game): `x` runs across the slope, `y` is up and
//! `+z` points downhill.

pub mod analysis;
pub mod blocks;
pub mod dig;
pub mod probe;
pub mod rng;
pub mod scenario;
pub mod survival;
pub mod terrain;
pub mod transceiver;

/// After this many game minutes the scenario ends even if the victim is not found.
pub const MAX_GAME_MINUTES: f32 = 60.0;
