//! Game rules and simulation models, kept free of rendering code so they can be unit tested.
//!
//! Coordinate convention (shared with the game): `x` runs across the slope, `y` is up and
//! `+z` points downhill.

pub mod analysis;
pub mod dig;
pub mod probe;
pub mod rng;
pub mod scenario;
pub mod survival;
pub mod terrain;
pub mod transceiver;

/// Game seconds that pass for every real second (1 game minute = 10 real seconds).
/// Design doc §3: start value, to be tuned by playtesting.
pub const TIME_SCALE: f32 = 6.0;

/// After this many game minutes the scenario ends even if the victim is not found.
pub const MAX_GAME_MINUTES: f32 = 60.0;
