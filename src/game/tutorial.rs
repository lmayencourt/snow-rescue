//! The guided rescue (design doc §5, "Tutorials"): the tutorial scenario with a card for each
//! step of a companion rescue, saying what to do and why. A step ends when the player has done
//! it; the HUD shows the card and makes the button to press pulse.

use bevy::{asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology};

use super::{
    AppState,
    input::Controls,
    player::Player,
    rescue::{Rescue, Tool},
};
use crate::sim::{analysis::Phase, dig, scenario::Difficulty, terrain};

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::Playing), start.after(super::rescue::setup)).add_systems(
        Update,
        (advance.in_set(Advance), show_dig_spot, guide_to_debris)
            .chain()
            .after(super::rescue::Systems)
            .run_if(in_state(AppState::Playing))
            .run_if(resource_exists::<Tutorial>),
    );
}

/// The tutorial's step tracking, for ordering.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Advance;

/// The steps of the guided rescue, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Search,
    Walk,
    Follow,
    SlowDown,
    GoLow,
    Mark,
    TakeProbe,
    Probe,
    TakeShovel,
    Place,
    Dig,
    Done,
}

impl Step {
    const ALL: [Step; 12] = [
        Step::Search,
        Step::Walk,
        Step::Follow,
        Step::SlowDown,
        Step::GoLow,
        Step::Mark,
        Step::TakeProbe,
        Step::Probe,
        Step::TakeShovel,
        Step::Place,
        Step::Dig,
        Step::Done,
    ];

    fn next(self) -> Step {
        Step::ALL.get(self as usize + 1).copied().unwrap_or(Step::Done)
    }
}

/// What the player should press for the current step, for the HUD to point out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Tool(Tool),
    Low,
    Mark,
    Dig,
}

/// The guided rescue in progress: present only while playing the tutorial.
#[derive(Resource)]
pub struct Tutorial {
    pub step: Step,
    /// The marker last seen, to comment on a new one.
    marker: Option<Vec2>,
    /// The player has walked onto the debris: no more arrow showing the way there.
    reached_debris: bool,
}

/// How close to the victim the marker must be: inside the probing grid with room to spare.
const MARK_WITHIN: f32 = 1.2;
/// Distance shown on the transceiver below which the player should slow down, metres.
const SLOW_DOWN_AT: f32 = 10.0;
/// How close to the dig spot the player stands before DIG HERE is pointed out (the ring's size).
const DIG_SPOT_REACH: f32 = 0.6;

fn start(mut commands: Commands, rescue: Res<Rescue>) {
    if rescue.scenario.difficulty == Difficulty::Tutorial {
        commands.insert_resource(Tutorial { step: Step::Search, marker: None, reached_debris: false });
    } else {
        commands.remove_resource::<Tutorial>();
    }
}

impl Tutorial {
    /// Step number and count, title and text of the current card (`None` once done).
    pub fn card(&self, rescue: &Rescue) -> Option<(String, String)> {
        let depth = rescue.scenario.body.depth;
        let (title, body) = match self.step {
            Step::Search => (
                "Switch to SEARCH",
                "Your friend has just been buried. On a real slope, first check that no more snow can \
                 come down, then call for help (112). Every rescuer then switches their transceiver from \
                 SEND to SEARCH. Press 1 or tap TRANSCEIVER. (The clock never runs out in the tutorial.)"
                    .to_string(),
            ),
            Step::Walk => (
                "Signal search",
                "No signal yet: walk down onto the debris (the orange arrow shows the way) and across it, \
                 with W/A/S/D or the joystick. A transceiver hears \
                 another one up to about 50 m away. Over a wider debris field, you would walk strips \
                 about 40 m apart."
                    .to_string(),
            ),
            Step::Follow => (
                "Follow the arrow",
                "Signal! The screen shows the distance and an arrow. Walk where the arrow points: it \
                 follows the curved field line of the buried transceiver, so your path bends. The \
                 distance goes down as you get closer."
                    .to_string(),
            ),
            Step::SlowDown => (
                "Slow down",
                "Under 10 m: slow down, the reading needs a moment to settle. Under 3 m the arrow \
                 disappears and the screen shows FINE."
                    .to_string(),
            ),
            Step::GoLow => (
                "Transceiver low",
                "Fine search: bring the transceiver down to the snow and walk slowly. Hold Shift, or \
                 tap LOW."
                    .to_string(),
            ),
            Step::Mark => (
                "Find the lowest reading",
                "Walk in a straight line, slowly, and note where the distance is lowest. From there, \
                 walk at right angles to that line and find the lowest reading again (bracketing). \
                 Place the MARKER there: M."
                    .to_string(),
            ),
            Step::TakeProbe => (
                "Take the probe",
                "The transceiver gives an area, the probe finds the exact spot. Take the PROBE: 2."
                    .to_string(),
            ),
            Step::Probe => (
                "Probe in a spiral",
                "Walk slowly with the probe: the small ring shows where it goes in. Press 2 (or PROBE \
                 HERE) to probe there, at right angles to the slope. Start at the marker and spiral \
                 outwards, 25 cm apart: the orange dots show the spots, the one under the ring turns \
                 white. In a real rescue there are no dots."
                    .to_string(),
            ),
            Step::TakeShovel => (
                "Probe hit",
                "You hit your friend! Leave the probe in the snow: it shows where to dig. Take the \
                 SHOVEL: 3."
                    .to_string(),
            ),
            Step::Place => (
                "Where to dig",
                format!(
                    "Your friend is {depth:.1} m deep. Start {:.1} m downhill of the probe (1.5 x depth), \
                     so you dig in from the side instead of down a deep, narrow hole. Walk to the orange \
                     ring and press DIG HERE (Space).",
                    dig::ideal_start_distance(depth)
                ),
            ),
            Step::Dig => (
                "Dig",
                "Press DIG (Space) when the cursor is in the green zone: a steady rhythm moves the most \
                 snow. Throw the snow aside, don't lift it out."
                    .to_string(),
            ),
            Step::Done => return None,
        };
        let count = Step::ALL.len() - 1;
        Some((format!("Tutorial {}/{count}: {title}", self.step as usize + 1), body))
    }

    /// The button the current step asks for, with the player at `at` (x, z).
    pub fn target(&self, rescue: &Rescue, at: Vec2) -> Option<Target> {
        match self.step {
            Step::Search => Some(Target::Tool(Tool::Transceiver)),
            Step::GoLow => Some(Target::Low),
            Step::Mark => Some(Target::Mark),
            Step::TakeProbe | Step::Probe => Some(Target::Tool(Tool::Probe)),
            Step::TakeShovel => Some(Target::Tool(Tool::Shovel)),
            Step::Place if dig_spot(rescue).is_some_and(|spot| spot.distance(at) < DIG_SPOT_REACH) => Some(Target::Dig),
            Step::Dig => Some(Target::Dig),
            _ => None,
        }
    }
}

/// Whether the player has done `step`.
fn done(step: Step, rescue: &Rescue, slow: bool) -> bool {
    match step {
        Step::Search => rescue.searching,
        Step::Walk => rescue.reading.is_some(),
        Step::Follow => rescue.reading.is_some_and(|r| r.distance < SLOW_DOWN_AT),
        Step::SlowDown => rescue.phase >= Phase::FineSearch,
        Step::GoLow => slow,
        Step::Mark => rescue.marker.is_some_and(|m| m.distance(rescue.scenario.body.center) < MARK_WITHIN),
        Step::TakeProbe => rescue.tool == Tool::Probe,
        Step::Probe => rescue.probe_hit.is_some(),
        Step::TakeShovel => rescue.tool == Tool::Shovel,
        Step::Place => rescue.dig.is_some(),
        Step::Dig => rescue.is_over(),
        Step::Done => false,
    }
}

fn advance(mut tutorial: ResMut<Tutorial>, mut rescue: ResMut<Rescue>, controls: Res<Controls>) {
    // A marker too far from the victim: the probing grid would miss them.
    if rescue.marker != tutorial.marker {
        tutorial.marker = rescue.marker;
        if tutorial.step == Step::Mark && !done(Step::Mark, &rescue, controls.slow) {
            rescue.say("Not quite the lowest reading yet. Keep bracketing slowly, then mark again (M).");
        }
    }
    // Several steps can be done at once (a signal straight away, say).
    while tutorial.step != Step::Done && done(tutorial.step, &rescue, controls.slow) {
        tutorial.step = tutorial.step.next();
    }
}

/// Where the tutorial suggests starting to dig: 1.5 x depth downhill of the probe hit.
fn dig_spot(rescue: &Rescue) -> Option<Vec2> {
    let hit = rescue.probe_hit?;
    Some(hit + Vec2::Y * dig::ideal_start_distance(rescue.scenario.body.depth))
}

/// The orange ring on the snow where to start digging, during the step that asks for it.
#[derive(Component)]
struct DigSpot;

fn show_dig_spot(
    mut commands: Commands,
    tutorial: Res<Tutorial>,
    rescue: Res<Rescue>,
    spot: Query<Entity, With<DigSpot>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let wanted = if tutorial.step == Step::Place { dig_spot(&rescue) } else { None };
    match (wanted, spot.single()) {
        (Some(at), Err(_)) => {
            commands.spawn((
                DigSpot,
                Mesh3d(meshes.add(Annulus::new(0.4, 0.5))),
                // Blended (drawn without depth), so the ink styles don't outline it.
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: Color::srgb(1.0, 0.68, 0.1),
                    unlit: true,
                    alpha_mode: AlphaMode::Blend,
                    ..default()
                })),
                // The ring mesh faces +Z: lay it flat on the snow.
                Transform::from_xyz(at.x, terrain::height(at.x, at.y) + 0.04, at.y)
                    .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
                DespawnOnExit(AppState::Playing),
            ));
        }
        (None, Ok(entity)) => commands.entity(entity).despawn(),
        _ => {}
    }
}

/// The arrow on the snow showing the way down to the debris, until the player gets there.
#[derive(Component)]
struct GuideArrow;

/// How far ahead of the player the arrow lies, metres, and how far it swings back and forth.
const ARROW_AHEAD: f32 = 1.6;
const ARROW_SWING: f32 = 0.25;

fn guide_to_debris(
    mut commands: Commands,
    time: Res<Time>,
    mut tutorial: ResMut<Tutorial>,
    player: Single<&Transform, (With<Player>, Without<GuideArrow>)>,
    mut arrow: Query<(Entity, &mut Transform), With<GuideArrow>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let at = Vec2::new(player.translation.x, player.translation.z);
    if terrain::in_debris(at.x, at.y) {
        tutorial.reached_debris = true;
    }
    if tutorial.reached_debris {
        for (entity, _) in &arrow {
            commands.entity(entity).despawn();
        }
        return;
    }
    // Straight down the slope (+z), towards the debris, swinging gently that way.
    let swing = ARROW_SWING * (0.5 + 0.5 * (time.elapsed_secs() * 3.0).sin());
    let p = at + Vec2::Y * (ARROW_AHEAD + swing);
    let ground = |p: Vec2| Vec3::new(p.x, terrain::height(p.x, p.y), p.y);
    // Lying on the snow: along the slope, just above it.
    let down = (ground(p + Vec2::Y * 0.5) - ground(p - Vec2::Y * 0.5)).normalize();
    let transform = Transform::from_translation(ground(p) + Vec3::Y * 0.06).looking_to(down, Vec3::Y);
    match arrow.single_mut() {
        Ok((_, mut t)) => *t = transform,
        Err(_) => {
            commands.spawn((
                GuideArrow,
                Mesh3d(meshes.add(arrow_mesh())),
                // Blended (drawn without depth), so the ink styles don't outline it.
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: Color::srgb(1.0, 0.68, 0.1),
                    unlit: true,
                    alpha_mode: AlphaMode::Blend,
                    cull_mode: None,
                    ..default()
                })),
                transform,
                DespawnOnExit(AppState::Playing),
            ));
        }
    }
}

/// A flat arrow in the xz plane, 1.4 m long, pointing to -z (a transform's forward).
fn arrow_mesh() -> Mesh {
    let positions: Vec<[f32; 3]> = vec![
        // Shaft.
        [-0.14, 0.0, 0.6],
        [0.14, 0.0, 0.6],
        [0.14, 0.0, -0.2],
        [-0.14, 0.0, -0.2],
        // Head.
        [-0.42, 0.0, -0.2],
        [0.42, 0.0, -0.2],
        [0.0, 0.0, -0.8],
    ];
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3, 4, 5, 6]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::transceiver::Reading;

    #[test]
    fn steps_follow_a_rescue_in_order() {
        let mut rescue = Rescue::new(1, Difficulty::Tutorial);
        let victim = rescue.scenario.body.center;
        let mut tutorial = Tutorial { step: Step::Search, marker: None, reached_debris: false };
        let mut slow = false;
        let settle = |tutorial: &mut Tutorial, rescue: &Rescue, slow: bool| {
            while tutorial.step != Step::Done && done(tutorial.step, rescue, slow) {
                tutorial.step = tutorial.step.next();
            }
            tutorial.step
        };
        // Nothing done yet: the first card, pointing at the transceiver.
        assert_eq!(settle(&mut tutorial, &rescue, slow), Step::Search);
        assert_eq!(tutorial.target(&rescue, Vec2::ZERO), Some(Target::Tool(Tool::Transceiver)));
        rescue.searching = true;
        assert_eq!(settle(&mut tutorial, &rescue, slow), Step::Walk);
        rescue.reading = Some(Reading { distance: 30.0, direction: Some(Vec2::Y) });
        assert_eq!(settle(&mut tutorial, &rescue, slow), Step::Follow);
        rescue.reading = Some(Reading { distance: 8.0, direction: Some(Vec2::Y) });
        assert_eq!(settle(&mut tutorial, &rescue, slow), Step::SlowDown);
        rescue.phase = Phase::FineSearch;
        assert_eq!(settle(&mut tutorial, &rescue, slow), Step::GoLow);
        slow = true;
        assert_eq!(settle(&mut tutorial, &rescue, slow), Step::Mark);
        // A marker too far off does not count; one over the victim does.
        rescue.marker = Some(victim + Vec2::new(2.0, 0.0));
        assert_eq!(settle(&mut tutorial, &rescue, slow), Step::Mark);
        rescue.marker = Some(victim + Vec2::new(0.5, 0.3));
        assert_eq!(settle(&mut tutorial, &rescue, slow), Step::TakeProbe);
        rescue.tool = Tool::Probe;
        assert_eq!(settle(&mut tutorial, &rescue, slow), Step::Probe);
        rescue.probe_hit = Some(victim);
        assert_eq!(settle(&mut tutorial, &rescue, slow), Step::TakeShovel);
        rescue.tool = Tool::Shovel;
        assert_eq!(settle(&mut tutorial, &rescue, slow), Step::Place);
        // DIG HERE is pointed out only at the spot, 1.5 x depth downhill (+z) of the probe.
        let spot = victim + Vec2::Y * 1.5 * rescue.scenario.body.depth;
        assert_eq!(tutorial.target(&rescue, victim), None);
        assert_eq!(tutorial.target(&rescue, spot), Some(Target::Dig));
        // Every card until the end has a title and text.
        for step in &Step::ALL[..Step::ALL.len() - 1] {
            let card = Tutorial { step: *step, marker: None, reached_debris: false }.card(&rescue);
            assert!(card.is_some_and(|(t, b)| !t.is_empty() && !b.is_empty()), "{step:?}");
        }
    }
}
