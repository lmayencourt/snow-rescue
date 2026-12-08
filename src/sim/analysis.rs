//! Rescue phases, timing and debrief feedback (design doc §3.6).

/// The phases of a companion rescue, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Phase {
    /// Before the transceiver is switched to search.
    Start,
    /// No signal yet: walk search strips.
    SignalSearch,
    /// Following the arrow along the flux line.
    CoarseSearch,
    /// Under 3 m: bracketing close to the snow.
    FineSearch,
    /// Probing around the pinpoint.
    Probing,
    /// Shovelling.
    Digging,
}

impl Phase {
    pub const ALL: [Phase; 6] = [
        Phase::Start,
        Phase::SignalSearch,
        Phase::CoarseSearch,
        Phase::FineSearch,
        Phase::Probing,
        Phase::Digging,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        match self {
            Phase::Start => "Initial response",
            Phase::SignalSearch => "Signal search",
            Phase::CoarseSearch => "Coarse search",
            Phase::FineSearch => "Fine search",
            Phase::Probing => "Probing",
            Phase::Digging => "Excavation",
        }
    }

    /// Target duration in game minutes for a good rescue in this game.
    /// TODO: calibrate with playtesting and the sources in the design doc (§13).
    pub fn target_minutes(self) -> f32 {
        match self {
            Phase::Start => 0.5,
            Phase::SignalSearch => 3.0,
            Phase::CoarseSearch => 3.0,
            Phase::FineSearch => 1.5,
            Phase::Probing => 1.5,
            Phase::Digging => 5.0,
        }
    }
}

/// Everything the debrief needs to know about how the rescue went.
#[derive(Clone, Debug, Default)]
pub struct RescueRecord {
    /// Game minutes spent in each phase, indexed by [`Phase::index`].
    pub phase_minutes: [f32; 6],
    /// Distance between the pinpoint marker and the buried transceiver (horizontal, metres).
    pub pinpoint_error: Option<f32>,
    /// Average walking speed during the fine search (m/s, real time).
    pub fine_search_speed: Option<f32>,
    /// Number of probe strikes.
    pub probe_count: u32,
    /// Distance downhill from the probe where digging started, and the burial depth.
    pub dig_start_downhill: Option<f32>,
    pub depth: f32,
    /// Technique factor of the dig (1 = ideal).
    pub dig_technique: Option<f32>,
    /// Share of well-timed shovel strokes.
    pub good_stroke_ratio: Option<f32>,
    /// Whether the victim was uncovered before the time ran out.
    pub rescued: bool,
}

impl RescueRecord {
    pub fn total_minutes(&self) -> f32 {
        self.phase_minutes.iter().sum()
    }

    /// Concrete tips for the player, most important first (at most three).
    pub fn tips(&self) -> Vec<String> {
        let mut tips = Vec::new();
        let m = |p: Phase| self.phase_minutes[p.index()];

        if m(Phase::Start) > 1.0 {
            tips.push(
                "Switch your transceiver to SEARCH straight away: every minute counts.".to_string(),
            );
        }
        if m(Phase::SignalSearch) > Phase::SignalSearch.target_minutes() * 1.5 {
            tips.push(
                "Signal search took long: walk straight strips across the debris, about 40 m apart, \
                 instead of wandering."
                    .to_string(),
            );
        }
        if let Some(speed) = self.fine_search_speed
            && speed > 0.8
        {
            tips.push(format!(
                "You moved at {speed:.1} m/s in the fine search. Under 3 m, slow down and keep the \
                 transceiver close to the snow (hold Shift, or push the joystick gently)."
            ));
        }
        if let Some(err) = self.pinpoint_error
            && err > 1.0
        {
            tips.push(format!(
                "Your marker was {err:.1} m from the victim. Bracket in a cross and mark the lowest \
                 distance reading."
            ));
        }
        if self.probe_count > 20 {
            tips.push(format!(
                "{} probe strikes: start at the marker and probe in a spiral outwards, 25 cm apart.",
                self.probe_count
            ));
        }
        if let (Some(start), Some(factor)) = (self.dig_start_downhill, self.dig_technique)
            && factor > 1.15
        {
            let ideal = super::dig::ideal_start_distance(self.depth);
            tips.push(format!(
                "You started digging {start:.1} m downhill of the probe. For a burial of {:.1} m, \
                 start about {ideal:.1} m downhill and move the snow aside instead of lifting it.",
                self.depth
            ));
        }
        if let Some(ratio) = self.good_stroke_ratio
            && ratio < 0.6
        {
            tips.push(
                "Find a steady shovelling rhythm: well-timed strokes move far more snow.".to_string(),
            );
        }
        if tips.is_empty() {
            tips.push("Excellent rescue! Practise it for real with your own equipment.".to_string());
        }
        tips.truncate(3);
        tips
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn good_rescue_gets_praise() {
        let r = RescueRecord { rescued: true, depth: 1.0, ..Default::default() };
        assert_eq!(r.tips().len(), 1);
        assert!(r.tips()[0].starts_with("Excellent"));
    }

    #[test]
    fn mistakes_produce_tips_most_important_first() {
        let mut r = RescueRecord { depth: 1.0, probe_count: 30, ..Default::default() };
        r.phase_minutes[Phase::Start.index()] = 2.0;
        r.pinpoint_error = Some(2.0);
        r.fine_search_speed = Some(1.5);
        let tips = r.tips();
        assert_eq!(tips.len(), 3);
        assert!(tips[0].contains("SEARCH"));
    }
}
