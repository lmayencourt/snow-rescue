//! Survival probability of a completely buried person over time.
//!
//! Piecewise-linear approximation of the published Swiss avalanche survival curve
//! (high until ~18 min, steep drop to ~34 % at 35 min, plateau, then decline).
//! Checked against Wikipedia, "Avalanche rescue" (Swiss study of 422 buried skiers, Nature 368,
//! p. 21): survival drops "from 92 percent within 15 minutes to only 30 percent after 35 minutes"
//! and is "near zero after two hours". The curve keeps the commonly cited Swiss values
//! (91 % at 18 min, 34 % at 35 min), which agree with that summary.

const CURVE: [(f32, f32); 6] = [
    (0.0, 0.93),
    (18.0, 0.91),
    (35.0, 0.34),
    (90.0, 0.27),
    (130.0, 0.07),
    (180.0, 0.03),
];

/// Survival probability (0–1) after `minutes` of burial.
pub fn survival(minutes: f32) -> f32 {
    let m = minutes.max(0.0);
    for pair in CURVE.windows(2) {
        let ((t0, p0), (t1, p1)) = (pair[0], pair[1]);
        if m <= t1 {
            return p0 + (p1 - p0) * (m - t0) / (t1 - t0);
        }
    }
    CURVE[CURVE.len() - 1].1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_shape() {
        assert!(survival(10.0) > 0.9);
        assert!((survival(35.0) - 0.34).abs() < 1e-5);
        assert!(survival(25.0) < survival(15.0));
        assert!(survival(1000.0) > 0.0);
        // Never increases.
        let mut prev = 1.0;
        for i in 0..200 {
            let s = survival(i as f32);
            assert!(s <= prev);
            prev = s;
        }
    }
}
