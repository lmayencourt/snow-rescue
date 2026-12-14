//! The rescue itself: clock, transceiver, marker, probing and digging.

use bevy::{asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology};

use super::{
    AppState,
    input::{Action, Actions, Controls},
    player::Player,
    rocks,
    look::{self, LookMaterials},
};
use crate::sim::{
    self,
    analysis::{Phase, RescueRecord},
    dig, probe,
    rng::Rng,
    scenario::{Difficulty, Scenario},
    survival,
    terrain,
    transceiver::{Reading, Transmitter},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Transceiver,
    Probe,
    Shovel,
}

/// An ongoing excavation.
#[derive(Debug)]
pub struct Dig {
    pub start: Vec2,
    pub needed: f32,
    pub work: f32,
    /// Real seconds since digging started (drives the rhythm cursor).
    pub elapsed: f32,
    pub strokes: u32,
    pub good_strokes: u32,
    pub cooldown: f32,
    /// Feedback of the last stroke: (was good, seconds ago).
    pub last_stroke: Option<(bool, f32)>,
}

impl Dig {
    pub fn progress(&self) -> f32 {
        (self.work / self.needed).clamp(0.0, 1.0)
    }
}

/// State of the current rescue scenario. Kept after the scenario ends, for the debrief.
#[derive(Resource)]
pub struct Rescue {
    pub scenario: Scenario,
    rng: Rng,
    pub phase: Phase,
    /// Game minutes since the avalanche.
    pub game_minutes: f32,
    pub record: RescueRecord,
    pub tool: Tool,
    /// Transceiver switched from SEND to SEARCH.
    pub searching: bool,
    /// What the transceiver screen shows (`None`: no signal).
    pub reading: Option<Reading>,
    reading_timer: f32,
    pub marker: Option<Vec2>,
    /// Centre of the probing grid.
    pub probe_center: Option<Vec2>,
    /// Probe strikes and whether they hit.
    pub probes: Vec<(Vec2, bool)>,
    pub probe_hit: Option<Vec2>,
    probe_busy: f32,
    pub dig: Option<Dig>,
    /// Player positions sampled during the search (x, z).
    pub path: Vec<Vec2>,
    /// Short message shown to the player, with remaining seconds.
    pub message: Option<(String, f32)>,
    /// Seconds before switching to the debrief, once the scenario is over.
    finishing: Option<f32>,
    fine_search: (f32, f32),
    last_position: Option<Vec2>,
}

impl Rescue {
    pub fn new(seed: u64, difficulty: Difficulty) -> Self {
        let mut rng = Rng::new(seed);
        let scenario = Scenario::generate(&mut rng, difficulty);
        let depth = scenario.body.depth;
        Self {
            scenario,
            rng,
            phase: Phase::Start,
            game_minutes: 0.0,
            record: RescueRecord { depth, ..default() },
            tool: Tool::Transceiver,
            searching: false,
            reading: None,
            reading_timer: 0.0,
            marker: None,
            probe_center: None,
            probes: Vec::new(),
            probe_hit: None,
            probe_busy: 0.0,
            dig: None,
            path: Vec::new(),
            message: None,
            finishing: None,
            fine_search: (0.0, 0.0),
            last_position: None,
        }
    }

    pub fn transmitter(&self) -> &Transmitter {
        &self.scenario.transmitter
    }

    pub fn survival(&self) -> f32 {
        survival::survival(self.game_minutes)
    }

    pub fn can_move(&self) -> bool {
        self.finishing.is_none()
            && match self.tool {
                Tool::Transceiver => true,
                Tool::Probe => false,
                Tool::Shovel => self.dig.is_none(),
            }
    }

    pub fn is_over(&self) -> bool {
        self.finishing.is_some()
    }

    pub(super) fn say(&mut self, text: impl Into<String>) {
        self.message = Some((text.into(), 4.0));
    }

    fn set_phase(&mut self, phase: Phase) {
        if phase > self.phase {
            self.phase = phase;
        }
    }
}

/// The rescue logic systems, for ordering.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Systems;

/// Seed for the next scenario.
#[derive(Resource, Default)]
pub struct Seed(pub u64);

/// Difficulty of the next scenario, chosen on the title screen.
#[derive(Resource, Default)]
pub struct Level(pub Difficulty);

/// Shared meshes and materials for the objects placed during a rescue.
#[derive(Resource)]
pub struct RescueAssets {
    dot: Handle<Mesh>,
    dot_mat: Handle<StandardMaterial>,
    /// The dot a click would probe, under the pointer.
    dot_hover_mat: Handle<StandardMaterial>,
    pole: Handle<Mesh>,
    probe_mat: Handle<StandardMaterial>,
    probe_hit_mat: Handle<StandardMaterial>,
    arrow_head: Handle<Mesh>,
    arrow_shaft: Handle<Mesh>,
    hole_mat: Handle<StandardMaterial>,
    /// Invisible, for the probing pad.
    pad_mat: Handle<StandardMaterial>,
    /// Shapes of the snow chunks thrown off the shovel.
    chunks: Vec<Handle<Mesh>>,
    snow_mat: Handle<StandardMaterial>,
    victim_mat: Handle<look::FigureMaterial>,
}

#[derive(Component)]
pub struct ProbeDot(pub Vec2);

/// An invisible surface over the probing grid that takes the taps and clicks (see `on_pad_pressed`).
#[derive(Component)]
struct ProbePad;

#[derive(Component)]
struct MarkerFlag;

#[derive(Component)]
struct DigHole;

#[derive(Component)]
struct PileChunk {
    from: Vec3,
    to: Vec3,
    /// Flight from the shovel to the pile, 0 to 1.
    flight: f32,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Seed>()
        .init_resource::<Level>()
        .init_resource::<ProbeHover>()
        .add_systems(Startup, load_assets)
        .add_systems(Update, show_hovered_dot.after(Systems).run_if(in_state(AppState::Playing)))
        .add_systems(OnEnter(AppState::Playing), (setup, spawn_blocks.after(setup)))
        .add_systems(
            Update,
            (tick_clock, handle_actions, update_transceiver, update_dig, update_finish)
                .chain()
                .in_set(Systems)
                .after(super::player::move_player)
                .run_if(in_state(AppState::Playing)),
        );
}

fn load_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    look: Res<LookMaterials>,
) {
    let unlit = |c: Color| StandardMaterial { base_color: c, unlit: true, ..default() };
    commands.insert_resource(RescueAssets {
        dot: meshes.add(Cylinder::new(0.055, 0.02)),
        // Blended (drawn without depth), so the ink styles don't outline them.
        dot_mat: materials.add(StandardMaterial { alpha_mode: AlphaMode::Blend, ..unlit(Color::srgb(1.0, 0.68, 0.1)) }),
        dot_hover_mat: materials.add(StandardMaterial { alpha_mode: AlphaMode::Blend, ..unlit(Color::srgb(1.0, 1.0, 0.92)) }),
        pole: meshes.add(Cylinder::new(0.012, 1.0)),
        probe_mat: materials.add(Color::srgb(0.75, 0.75, 0.8)),
        probe_hit_mat: materials.add(unlit(Color::srgb(1.0, 0.45, 0.1))),
        // Marker: a small yellow arrow pointing down at the snow.
        arrow_head: meshes.add(look::mesh(
            Cone { radius: 0.11, height: 0.18 },
            Color::srgb(1.0, 0.8, 0.1),
            Quat::from_rotation_x(std::f32::consts::PI),
        )),
        arrow_shaft: meshes.add(look::mesh(Cylinder::new(0.035, 0.22), Color::srgb(1.0, 0.8, 0.1), Quat::IDENTITY)),
        // Baked objects (see `look`): colours and light are in the meshes.
        // The hole: deep blue shade on the snow, coloured by its vertices, soft at the rim.
        hole_mat: materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, alpha_mode: AlphaMode::Blend, ..default() }),
        pad_mat: materials.add(StandardMaterial {
            base_color: Color::NONE,
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        chunks: {
            let mut rng = Rng::new(9);
            (0..6)
                .map(|_| {
                    let half = Vec3::new(1.0, rng.range(0.6, 0.8), rng.range(0.7, 0.95));
                    let yaw = rng.range(0.0, std::f32::consts::TAU);
                    let rotation = rocks::tilted(&mut rng, yaw, 0.4);
                    meshes.add(rocks::lump(&mut rng, rocks::Material::Slab, half, rotation))
                })
                .collect()
        },
        snow_mat: look.surface.clone(),
        victim_mat: look.figure.clone(),
    });
}

pub fn setup(mut commands: Commands, seed: Res<Seed>, level: Res<Level>) {
    // The tutorial is the same every time, snow blocks included.
    let seed = if level.0 == Difficulty::Tutorial { 1 } else { seed.0 };
    commands.insert_resource(Rescue::new(seed, level.0));
}

/// The scenario's snow blocks, like real avalanche debris: hard slab broken into rounded,
/// fractured chunks (sometimes split in two, or with a piece on top or leaning on a side), with
/// snowballs scattered around their foot. Each chunk has its own mesh (see `rocks`).
fn spawn_blocks(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    rescue: Res<Rescue>,
    look: Res<LookMaterials>,
) {
    use rocks::{Material, lump, tilted};
    let mut rng = Rng::new(rescue.scenario.blocks.len() as u64 * 7919 + 17);
    for block in &rescue.scenario.blocks {
        // Sit on the lowest corner, sunk into the debris.
        let ground = block
            .corners()
            .iter()
            .map(|c| terrain::height(c.x, c.y))
            .fold(f32::MAX, f32::min);
        let sink = 0.3;
        let (hx, hz, h) = (block.half.x, block.half.y, block.height + sink);
        // Block axes to world (x, z), and the matching rotation about y.
        let to_world = |l: Vec2| Vec2::from_angle(block.yaw).rotate(l);
        let yaw = -block.yaw;
        let mut parts: Vec<(Material, Vec3, Quat, Vec3)> = Vec::new();

        if hx > 1.3 && rng.next_f32() < 0.4 {
            // Broken in two across its length, the pieces settled at different angles.
            let cut = rng.range(-0.15, 0.15) * hx;
            for (from, to) in [(-hx, cut), (cut, hx)] {
                let half = Vec3::new((to - from) / 2.0 - 0.05, h / 2.0 * rng.range(0.8, 1.0), hz * rng.range(0.85, 1.0));
                let o = to_world(Vec2::new((from + to) / 2.0, 0.0));
                parts.push((Material::Slab, half, tilted(&mut rng, yaw, 0.16), Vec3::new(o.x, half.y - sink, o.y)));
            }
        } else {
            let half = Vec3::new(hx, h / 2.0, hz);
            parts.push((Material::Slab, half, tilted(&mut rng, yaw, 0.07), Vec3::new(0.0, half.y - sink, 0.0)));
        }

        if rng.next_f32() < 0.45 {
            // A smaller piece resting on top.
            let half = Vec3::new(hx * rng.range(0.3, 0.5), h * rng.range(0.18, 0.28), hz * rng.range(0.35, 0.55));
            let o = to_world(Vec2::new(rng.range(-0.25, 0.25) * hx, rng.range(-0.2, 0.2) * hz));
            let spin = yaw + rng.range(-0.6, 0.6);
            let turn = tilted(&mut rng, spin, 0.25);
            parts.push((Material::Slab, half, turn, Vec3::new(o.x, h - sink + half.y * 0.6, o.y)));
        } else if rng.next_f32() < 0.5 {
            // A thin plate leaning against one long side.
            let side = if rng.next_f32() < 0.5 { 1.0 } else { -1.0 };
            let half = Vec3::new(hx * rng.range(0.4, 0.6), h * rng.range(0.35, 0.45), rng.range(0.14, 0.2));
            // Top tipped back onto the block.
            let lean = Quat::from_rotation_x(-side * rng.range(0.45, 0.75));
            let rotation = Quat::from_rotation_y(yaw + rng.range(-0.2, 0.2)) * lean;
            let o = to_world(Vec2::new(rng.range(-0.3, 0.3) * hx, side * (hz - 0.25)));
            parts.push((Material::Slab, half, rotation, Vec3::new(o.x, half.y * 0.8 - sink, o.y)));
        }

        // Debris snowballs around the foot of the block.
        for _ in 0..rng.range(3.0, 8.0) as usize {
            let r = rng.range(0.12, 0.32);
            let along = rng.range(-1.0, 1.0);
            let local = if rng.next_f32() < hx / (hx + hz) {
                Vec2::new(along * hx, (hz + r * 0.6).copysign(rng.range(-1.0, 1.0)))
            } else {
                Vec2::new((hx + r * 0.6).copysign(rng.range(-1.0, 1.0)), along * hz)
            };
            let o = to_world(local);
            let y = terrain::height(block.center.x + o.x, block.center.y + o.y) - ground + r * 0.35;
            let half = Vec3::new(r, r * rng.range(0.7, 0.9), r * rng.range(0.8, 1.0));
            let spin = rng.range(0.0, std::f32::consts::TAU);
            parts.push((Material::Snowball, half, tilted(&mut rng, spin, 0.3), Vec3::new(o.x, y, o.y)));
        }

        let at = Vec3::new(block.center.x, ground, block.center.y);
        commands
            .spawn((Transform::from_translation(at), Visibility::default(), DespawnOnExit(AppState::Playing)))
            .with_children(|b| {
                for (material, half, rotation, offset) in parts {
                    let mesh = meshes.add(lump(&mut rng, material, half, rotation));
                    look::spawn(b, mesh, &look, Transform::from_translation(offset));
                }
            });
    }
}

fn tick_clock(time: Res<Time>, mut rescue: ResMut<Rescue>) {
    if rescue.is_over() {
        return;
    }
    let minutes = time.delta_secs() * rescue.scenario.difficulty.time_scale() / 60.0;
    rescue.game_minutes += minutes;
    let phase = rescue.phase;
    rescue.record.phase_minutes[phase.index()] += minutes;
    if let Some((_, t)) = &mut rescue.message {
        *t -= time.delta_secs();
        if *t <= 0.0 {
            rescue.message = None;
        }
    }
    rescue.probe_busy = (rescue.probe_busy - time.delta_secs()).max(0.0);
    // The tutorial has no time limit.
    if rescue.game_minutes >= sim::MAX_GAME_MINUTES && rescue.scenario.difficulty != Difficulty::Tutorial {
        rescue.say("Time is up.");
        rescue.finishing = Some(2.5);
    }
}

fn surface(p: Vec2) -> Vec3 {
    Vec3::new(p.x, terrain::height(p.x, p.y), p.y)
}

#[allow(clippy::too_many_arguments)]
fn handle_actions(
    mut commands: Commands,
    mut actions: ResMut<Actions>,
    mut rescue: ResMut<Rescue>,
    player: Single<&Transform, With<Player>>,
    assets: Res<RescueAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    dots: Query<(Entity, &ProbeDot)>,
    pad: Query<Entity, With<ProbePad>>,
    mut controls: ResMut<Controls>,
    mut flag: Query<&mut Transform, (With<MarkerFlag>, Without<Player>)>,
) {
    let pos = Vec2::new(player.translation.x, player.translation.z);
    for action in std::mem::take(&mut actions.0) {
        if rescue.is_over() {
            break;
        }
        // Once digging has started, the shovel stays in hand.
        if rescue.dig.is_some() && !matches!(action, Action::Dig | Action::Shovel) {
            rescue.say("Keep digging!");
            continue;
        }
        match action {
            Action::Transceiver => {
                if !rescue.searching {
                    rescue.searching = true;
                    rescue.set_phase(Phase::SignalSearch);
                    rescue.say("Transceiver in SEARCH mode.");
                }
                rescue.tool = Tool::Transceiver;
                despawn_dots(&mut commands, &dots, &pad);
            }
            Action::Probe => {
                if !rescue.searching {
                    rescue.say("First switch your transceiver to SEARCH (1).");
                    continue;
                }
                if rescue.tool == Tool::Probe {
                    continue;
                }
                rescue.tool = Tool::Probe;
                // Where the player decided to probe: the marker if close, else where they stand.
                let center = rescue.marker.filter(|m| m.distance(pos) < 2.5).unwrap_or(pos);
                let tx = rescue.transmitter().position;
                rescue.record.pinpoint_error = Some(center.distance(Vec2::new(tx.x, tx.z)));
                rescue.set_phase(Phase::Probing);
                rescue.probe_center = Some(center);
                controls.hold_low = false;
                spawn_dots(&mut commands, &mut meshes, &assets, center);
            }
            Action::Shovel => {
                if rescue.probe_hit.is_none() {
                    rescue.say("You need a probe hit before digging.");
                    continue;
                }
                if rescue.tool != Tool::Shovel {
                    rescue.tool = Tool::Shovel;
                    controls.hold_low = false;
                    despawn_dots(&mut commands, &dots, &pad);
                }
            }
            Action::Mark => {
                if rescue.tool != Tool::Transceiver || !rescue.searching {
                    rescue.say("Use the transceiver to find where to mark.");
                    continue;
                }
                rescue.marker = Some(pos);
                let t = Transform::from_translation(surface(pos));
                if let Ok(mut flag) = flag.single_mut() {
                    *flag = t;
                } else {
                    commands
                        .spawn((MarkerFlag, t, Visibility::default(), DespawnOnExit(AppState::Playing)))
                        .with_children(|f| {
                            // Tip just above the surface, the shaft above it.
                            for (mesh, y) in [(&assets.arrow_head, 0.12), (&assets.arrow_shaft, 0.31)] {
                                f.spawn((
                                    Mesh3d(mesh.clone()),
                                    MeshMaterial3d(assets.snow_mat.clone()),
                                    Transform::from_xyz(0.0, y, 0.0),
                                ));
                            }
                        });
                }
                rescue.say("Marker placed. Now probe around it (2).");
            }
            Action::ProbeAt(at) => {
                if rescue.tool != Tool::Probe || rescue.probe_busy > 0.0 {
                    continue;
                }
                rescue.probe_busy = 0.6;
                rescue.record.probe_count += 1;
                for (entity, dot) in &dots {
                    if dot.0.distance(at) < 0.01 {
                        commands.entity(entity).despawn();
                    }
                }
                let hit = rescue.scenario.body.probe(at);
                rescue.probes.push((at, hit.is_some()));
                // The probe stays in the snow on a hit; a miss leaves a small hole.
                let (len, mat) = match hit {
                    Some(depth) => (0.6 + (probe::PROBE_LENGTH - depth), assets.probe_hit_mat.clone()),
                    None => (0.08, assets.probe_mat.clone()),
                };
                commands.spawn((
                    Mesh3d(assets.pole.clone()),
                    MeshMaterial3d(mat),
                    Transform::from_translation(surface(at) + Vec3::Y * len / 2.0)
                        .with_scale(Vec3::new(1.0, len, 1.0)),
                    DespawnOnExit(AppState::Playing),
                ));
                match hit {
                    Some(depth) if rescue.probe_hit.is_none() => {
                        rescue.probe_hit = Some(at);
                        // The hint above already says what to do next.
                        rescue.say(format!("Probe hit at {depth:.1} m!"));
                    }
                    Some(depth) => rescue.say(format!("Hit again at {depth:.1} m.")),
                    None => rescue.say("Nothing. Keep probing in a spiral, 25 cm apart."),
                }
            }
            Action::HoldLow => {
                if rescue.searching && rescue.tool == Tool::Transceiver {
                    controls.hold_low = !controls.hold_low;
                }
            }
            Action::Dig => {
                if rescue.tool != Tool::Shovel {
                    if rescue.tool == Tool::Transceiver && rescue.probe_hit.is_some() {
                        rescue.say("Take the shovel first (3).");
                    }
                    continue;
                }
                let Some(probe_at) = rescue.probe_hit else { continue };
                match &mut rescue.dig {
                    None => {
                        let distance = pos.distance(probe_at);
                        if distance > dig::MAX_START_DISTANCE {
                            rescue.say(format!("You are {distance:.0} m from the probe. Move closer."));
                            continue;
                        }
                        let depth = rescue.scenario.body.depth;
                        let factor = dig::technique_factor(depth, probe_at, pos);
                        rescue.record.dig_start_downhill = Some(pos.y - probe_at.y);
                        rescue.record.dig_technique = Some(factor);
                        rescue.set_phase(Phase::Digging);
                        rescue.dig = Some(Dig {
                            start: pos,
                            needed: dig::work_needed(depth, factor),
                            work: 0.0,
                            elapsed: 0.0,
                            strokes: 0,
                            good_strokes: 0,
                            cooldown: 0.0,
                            last_stroke: None,
                        });
                    }
                    Some(dig) => {
                        if dig.cooldown > 0.0 {
                            continue;
                        }
                        let good = dig::rhythm::is_good(dig::rhythm::cursor(dig.elapsed));
                        dig.work += if good { dig::GOOD_STROKE } else { dig::POOR_STROKE };
                        dig.strokes += 1;
                        dig.good_strokes += good as u32;
                        dig.cooldown = 0.4;
                        dig.last_stroke = Some((good, 0.0));
                    }
                }
            }
        }
    }
}

/// How far from a tap or click the probe spot may be, metres: a little more than the grid
/// spacing, so any tap on the grid finds a spot.
const PROBE_TAP_REACH: f32 = 0.3;

fn spawn_dots(commands: &mut Commands, meshes: &mut Assets<Mesh>, assets: &RescueAssets, center: Vec2) {
    for p in probe::grid(center, 1.5) {
        commands.spawn((
            ProbeDot(p),
            Mesh3d(assets.dot.clone()),
            MeshMaterial3d(assets.dot_mat.clone()),
            Transform::from_translation(surface(p) + Vec3::Y * 0.03),
            DespawnOnExit(AppState::Playing),
        ));
    }
    // The dots are too small to hit with a finger: taps land on a pad over the whole grid,
    // which probes at the nearest spot not probed yet.
    commands
        .spawn((
            ProbePad,
            Mesh3d(meshes.add(pad_mesh(center, 1.5 + PROBE_TAP_REACH))),
            MeshMaterial3d(assets.pad_mat.clone()),
            Pickable::default(),
            DespawnOnExit(AppState::Playing),
        ))
        .observe(on_pad_pressed)
        .observe(|moved: On<PointerMove>, mut hover: ResMut<ProbeHover>| {
            hover.0 = moved.hit.position.map(|p| Vec2::new(p.x, p.z));
        })
        .observe(|_: On<PointerOut>, mut hover: ResMut<ProbeHover>| hover.0 = None);
}

/// Where the pointer is over the probing grid, if it is.
#[derive(Resource, Default)]
struct ProbeHover(Option<Vec2>);

/// On desktop, the dot a click would probe grows and turns white under the pointer.
fn show_hovered_dot(
    assets: Res<RescueAssets>,
    hover: Res<ProbeHover>,
    mut dots: Query<(&ProbeDot, &mut Transform, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let hovered = hover.0.and_then(|at| nearest_dot(at, dots.iter().map(|(d, ..)| d.0)));
    for (dot, mut transform, mut material) in &mut dots {
        let is_hovered = hovered == Some(dot.0);
        let size = if is_hovered { 1.9 } else { 1.0 };
        if transform.scale.x != size {
            transform.scale = Vec3::new(size, 1.0, size);
        }
        let wanted = if is_hovered { &assets.dot_hover_mat } else { &assets.dot_mat };
        if material.0 != *wanted {
            material.0 = wanted.clone();
        }
    }
}

/// A square over the snow around `center`, `half` metres each way, following the surface.
fn pad_mesh(center: Vec2, half: f32) -> Mesh {
    let step = 0.25;
    let n = (2.0 * half / step).ceil() as u32 + 1;
    let mut positions = Vec::new();
    for j in 0..n {
        for i in 0..n {
            let p = center - Vec2::splat(half) + Vec2::new(i as f32, j as f32) * step;
            positions.push([p.x, terrain::height(p.x, p.y) + 0.04, p.y]);
        }
    }
    let mut indices = Vec::new();
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            let a = j * n + i;
            let (b, c) = (a + 1, a + n);
            // Counter-clockwise when seen from above.
            indices.extend_from_slice(&[a, c, b, b, c, c + 1]);
        }
    }
    // Kept in the main world too: picking casts rays against it there.
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_indices(Indices::U32(indices))
}

/// The probe spot for a tap at `at`: the nearest dot still there, if close enough.
fn nearest_dot(at: Vec2, dots: impl IntoIterator<Item = Vec2>) -> Option<Vec2> {
    dots.into_iter()
        .filter(|d| d.distance(at) <= PROBE_TAP_REACH)
        .min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)))
}

fn on_pad_pressed(press: On<PointerPress>, dots: Query<&ProbeDot>, mut actions: ResMut<Actions>) {
    let Some(hit) = press.hit.position.filter(|_| press.button == PointerButton::Primary) else { return };
    if let Some(at) = nearest_dot(Vec2::new(hit.x, hit.z), dots.iter().map(|d| d.0)) {
        actions.0.push(Action::ProbeAt(at));
    }
}

fn despawn_dots(commands: &mut Commands, dots: &Query<(Entity, &ProbeDot)>, pad: &Query<Entity, With<ProbePad>>) {
    for entity in dots.iter().map(|(e, _)| e).chain(pad) {
        commands.entity(entity).despawn();
    }
}

/// Height of the hole above the snow: clear of the terrain mesh, whose flat triangles bulge a
/// little above the true surface between vertices.
const HOLE_LIFT: f32 = 0.12;

/// Direction of the hole (towards the probe) and its half sizes across and along.
fn hole_shape(start: Vec2, probe_at: Vec2, progress: f32) -> (Vec2, Vec2) {
    let along = (probe_at - start).try_normalize().unwrap_or(Vec2::Y);
    let half = Vec2::new(0.3 + 0.6 * progress, (start.distance(probe_at) + 1.4) * (0.3 + 0.35 * progress));
    (along, half)
}

/// The hole at this stage of the digging: an oval from the start towards the probe, lying on the
/// snow (the terrain cannot be cut) so it follows every lump, deep blue in the middle and fading
/// out at the rim. In world coordinates.
fn hole_mesh(start: Vec2, probe_at: Vec2, progress: f32) -> Mesh {
    let (along, half) = hole_shape(start, probe_at, progress);
    let across = along.perp();
    let mid = (start + probe_at) / 2.0;
    let (rings, segments) = (6u32, 20u32);
    let (mut positions, mut colors) = (Vec::new(), Vec::new());
    for ring in 0..=rings {
        let k = ring as f32 / rings as f32;
        // Deep in the middle, lighter towards the rim, then gone.
        let deep = Vec3::new(0.07, 0.11, 0.40).lerp(Vec3::new(0.22, 0.30, 0.68), k);
        let alpha = if ring == rings { 0.0 } else { 0.9 };
        for seg in 0..segments {
            let a = seg as f32 / segments as f32 * std::f32::consts::TAU;
            let p = mid + across * (a.cos() * half.x * k) + along * (a.sin() * half.y * k);
            positions.push([p.x, terrain::height(p.x, p.y) + HOLE_LIFT, p.y]);
            colors.push([deep.x, deep.y, deep.z, alpha]);
        }
    }
    let mut indices = Vec::new();
    for ring in 0..rings {
        for seg in 0..segments {
            let a = ring * segments + seg;
            let b = ring * segments + (seg + 1) % segments;
            let (c, d) = (a + segments, b + segments);
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    // Triangles facing up, whichever way the oval turns.
    let up = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| Vec3::from(positions[i as usize]));
        (b - a).cross(c - a).y >= 0.0
    };
    // (Checked on the outer ring: the inner triangles meet at the centre and have no area.)
    if !indices.as_chunks::<3>().0.get(((rings - 1) * segments * 2) as usize).is_some_and(up) {
        for t in indices.as_chunks_mut::<3>().0 {
            t.swap(1, 2);
        }
    }
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

/// Where a chunk thrown off the shovel lands, and from where: snow goes to a mound to the right
/// of the rescuer and a little behind, growing with each stroke (`thrown` so far).
fn pile_throw(rng: &mut Rng, start: Vec2, along: Vec2, thrown: usize, size: f32) -> (Vec3, Vec3) {
    let right = along.perp();
    let center = start + right * 1.1 - along * 0.4;
    let n = thrown as f32;
    let radius = 0.3 + 0.08 * n.sqrt();
    let r = radius * rng.next_f32().sqrt();
    let p = center + Vec2::from_angle(rng.range(0.0, std::f32::consts::TAU)) * r;
    let mound = 0.09 * n.sqrt() * (1.0 - (r / radius).powi(2));
    let to = surface(p) + Vec3::Y * (mound + size * 0.3);
    let blade = start + along * 0.5 + right * 0.35;
    (surface(blade) + Vec3::Y * 0.9, to)
}

fn update_transceiver(time: Res<Time>, mut rescue: ResMut<Rescue>, player: Single<(&Transform, &Player)>) {
    let (transform, player) = *player;
    let pos = Vec2::new(transform.translation.x, transform.translation.z);

    // Speed in the fine search, for the debrief.
    if let Some(last) = rescue.last_position
        && rescue.phase == Phase::FineSearch
    {
        rescue.fine_search.0 += last.distance(pos);
        rescue.fine_search.1 += time.delta_secs();
        let (d, t) = rescue.fine_search;
        if t > 1.0 {
            rescue.record.fine_search_speed = Some(d / t);
        }
    }
    rescue.last_position = Some(pos);

    if !rescue.searching || rescue.tool != Tool::Transceiver {
        return;
    }
    rescue.reading_timer -= time.delta_secs();
    if rescue.reading_timer > 0.0 {
        return;
    }
    rescue.reading_timer = 0.25;

    // The device is held in front of the body; low to the snow when moving slowly.
    let ahead = player.facing() * 0.3;
    let height = if player.slow { 0.25 } else { 1.0 };
    let device = Vec3::new(pos.x + ahead.x, terrain::height(pos.x + ahead.x, pos.y + ahead.y) + height, pos.y + ahead.y);
    let noise = 1.0 + 0.03 * rescue.rng.gaussian();
    let reading = rescue.transmitter().read(device).map(|r| Reading { distance: r.distance * noise, ..r });
    rescue.reading = reading;

    if let Some(r) = reading {
        rescue.set_phase(Phase::CoarseSearch);
        if r.direction.is_none() {
            rescue.set_phase(Phase::FineSearch);
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_dig(
    time: Res<Time>,
    mut rescue: ResMut<Rescue>,
    hole: Query<&Mesh3d, With<DigHole>>,
    mut pile: Query<(&mut PileChunk, &mut Transform)>,
    mut chunks: Query<(&Transform, &mut Visibility), (With<super::world::DebrisChunk>, Without<PileChunk>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
    assets: Res<RescueAssets>,
) {
    let dt = time.delta_secs();
    let probe_hit = rescue.probe_hit;
    let Some(dig) = &mut rescue.dig else { return };
    dig.elapsed += dt;
    dig.cooldown = (dig.cooldown - dt).max(0.0);
    // The snow leaves the blade at this moment of the stroke.
    let mut throw = None;
    if let Some((good, age)) = &mut dig.last_stroke {
        let before = *age;
        *age += dt;
        if before < super::work::THROW_AT && *age >= super::work::THROW_AT {
            throw = Some(*good);
        }
    }
    let progress = dig.progress();
    let done = dig.work >= dig.needed;
    let ratio = dig.good_strokes as f32 / dig.strokes.max(1) as f32;

    let probe_at = probe_hit.unwrap_or(dig.start);
    let shape = hole_mesh(dig.start, probe_at, progress);
    // Snow chunks lying where the hole now is have been dug away.
    let (along, half) = hole_shape(dig.start, probe_at, progress);
    let mid = (dig.start + probe_at) / 2.0;
    for (t, mut visibility) in &mut chunks {
        let d = Vec2::new(t.translation.x, t.translation.z) - mid;
        let local = Vec2::new(d.dot(along.perp()) / (half.x + 0.2), d.dot(along) / (half.y + 0.2));
        if local.length() < 1.0 {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
    match hole.single() {
        Ok(mesh) => {
            if let Some(mut m) = meshes.get_mut(&mesh.0) {
                *m = shape;
            }
        }
        Err(_) => {
            commands.spawn((
                DigHole,
                Mesh3d(meshes.add(shape)),
                MeshMaterial3d(assets.hole_mat.clone()),
                Transform::default(),
                DespawnOnExit(AppState::Playing),
            ));
        }
    }
    // Each stroke throws one chunk onto the pile: bigger for a good stroke.
    let start = rescue.dig.as_ref().map_or(probe_at, |d| d.start);
    if let Some(good) = throw {
        let along = (probe_at - start).try_normalize().unwrap_or(Vec2::Y);
        let size = if good { rescue.rng.range(0.16, 0.24) } else { rescue.rng.range(0.1, 0.15) };
        let (from, to) = pile_throw(&mut rescue.rng, start, along, pile.iter().count(), size);
        let mesh = assets.chunks[rescue.rng.next_u64() as usize % assets.chunks.len()].clone();
        commands.spawn((
            PileChunk { from, to, flight: 0.0 },
            Mesh3d(mesh),
            MeshMaterial3d(assets.snow_mat.clone()),
            Transform::from_translation(from).with_scale(Vec3::splat(size)),
            DespawnOnExit(AppState::Playing),
        ));
    }
    // Chunks in the air fly in a short arc.
    for (mut chunk, mut t) in &mut pile {
        if chunk.flight < 1.0 {
            chunk.flight = (chunk.flight + dt / 0.3).min(1.0);
            let f = chunk.flight;
            t.translation = chunk.from.lerp(chunk.to, f) + Vec3::Y * 0.4 * (f * std::f32::consts::PI).sin();
        }
    }

    if done && !rescue.is_over() {
        rescue.record.good_stroke_ratio = Some(ratio);
        rescue.record.rescued = true;
        rescue.finishing = Some(3.0);
        let minutes = rescue.game_minutes;
        let survival = rescue.survival();
        rescue.say(format!(
            "Victim uncovered after {}! Estimated survival {:.0}%.",
            format_minutes(minutes),
            survival * 100.0
        ));
        // Show the victim in the hole: lying on their back along the body's line (`along` runs
        // from the head to the feet), on the slope.
        let body = rescue.scenario.body;
        let head = -body.along;
        let ground = |d: Vec2| surface(body.center + d);
        let slope = (ground(head * 0.8) - ground(-head * 0.8)).cross(ground(head.perp() * 0.4) - ground(-head.perp() * 0.4));
        let normal = if slope.y < 0.0 { -slope } else { slope }.normalize_or(Vec3::Y);
        let rotation = Quat::from_rotation_arc(Vec3::Y, normal) * Quat::from_rotation_y(head.x.atan2(head.y));
        commands.spawn((
            Mesh3d(meshes.add(super::victim::mesh(rotation))),
            MeshMaterial3d(assets.victim_mat.clone()),
            Transform::from_translation(surface(body.center)),
            DespawnOnExit(AppState::Playing),
        ));
    }
}

fn update_finish(time: Res<Time>, mut rescue: ResMut<Rescue>, mut next: ResMut<NextState<AppState>>) {
    if let Some(t) = &mut rescue.finishing {
        *t -= time.delta_secs();
        if *t <= 0.0 {
            next.set(AppState::Debrief);
        }
    }
}

/// "mm:ss" for a duration in game minutes.
pub fn format_minutes(minutes: f32) -> String {
    let total = (minutes * 60.0).round() as u32;
    format!("{:02}:{:02}", total / 60, total % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn a_tap_probes_the_nearest_free_spot() {
        let center = Vec2::new(3.0, 40.0);
        let mut dots = probe::grid(center, 1.5);
        // A tap between spots takes the nearest one.
        let tap = center + Vec2::new(0.3, 0.06);
        assert_eq!(nearest_dot(tap, dots.iter().copied()), Some(center + Vec2::new(0.25, 0.0)));
        // That spot probed, the same tap takes a neighbour instead of nothing.
        dots.retain(|d| d.distance(center + Vec2::new(0.25, 0.0)) > 0.01);
        let next = nearest_dot(tap, dots.iter().copied()).unwrap();
        assert!(next.distance(tap) <= PROBE_TAP_REACH);
        // Off the grid: nothing.
        assert_eq!(nearest_dot(center + Vec2::new(2.5, 0.0), dots.iter().copied()), None);
    }

    #[test]
    fn probing_pad_covers_the_grid_on_the_snow() {
        let center = Vec2::new(-4.0, 55.0);
        let mesh = pad_mesh(center, 1.5 + PROBE_TAP_REACH);
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        let (min, max) = pos.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| {
            (lo.min(Vec2::new(p[0], p[2])), hi.max(Vec2::new(p[0], p[2])))
        });
        for dot in probe::grid(center, 1.5) {
            assert!(dot.cmpge(min + PROBE_TAP_REACH - 0.01).all() && dot.cmple(max - PROBE_TAP_REACH + 0.01).all());
        }
        for p in pos {
            assert!((p[1] - terrain::height(p[0], p[2]) - 0.04).abs() < 1e-4);
        }
    }

    #[test]
    fn hole_lies_on_the_snow_and_faces_up() {
        for (start, probe_at) in [(Vec2::new(0.0, 52.0), Vec2::new(0.5, 50.0)), (Vec2::new(-3.0, 40.0), Vec2::new(-5.0, 41.0))] {
            let mesh = hole_mesh(start, probe_at, 0.6);
            let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
                panic!()
            };
            for p in pos {
                assert!((p[1] - terrain::height(p[0], p[2]) - HOLE_LIFT).abs() < 1e-4);
            }
            let indices: Vec<usize> = mesh.indices().unwrap().iter().collect();
            for t in indices.as_chunks::<3>().0 {
                let [a, b, c] = t.map(|i| Vec3::from(pos[i]));
                assert!((b - a).cross(c - a).y >= -1e-6, "a triangle faces down");
            }
        }
    }
}
