//! The rescuer: walks the way the stick (or W/A/S/D) points on the screen, turning quickly to
//! face where they go.
//!
//! The model is a small jointed figure (pelvis, torso, head, two-part arms and legs) animated
//! procedurally from the actual speed: a careful walk when moving slowly, blending into a run at
//! full speed, a crouch while walking slowly with the transceiver low, and small steps when
//! turning on the spot. Probing and shovelling poses come from `work`. The model looks towards
//! local -z.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::{
    AppState, figure,
    input::Controls,
    rescue::{Rescue, Tool},
    look::{self, LookMaterials},
    work::{self, HeldProbe, HeldShovel, ShovelLoad, Work},
};
use crate::sim::{blocks, terrain};

#[derive(Component, Debug)]
pub struct Player {
    /// Heading angle; 0 faces downhill (+z).
    pub yaw: f32,
    /// Walking slowly with the transceiver low.
    pub slow: bool,
    /// Where the figure's feet are in the world: the player's position, or near it while the
    /// figure steps around on its own (probing).
    pub feet: Vec3,
    path_timer: f32,
    gait: Gait,
    work: Work,
}

impl Player {
    /// Horizontal facing direction (x, z).
    pub fn facing(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos())
    }
}

/// Animation state of the figure.
#[derive(Debug, Default)]
struct Gait {
    /// Speed along the facing direction this frame, m/s (negative when backing up).
    speed: f32,
    /// Turning rate this frame, rad/s.
    turn: f32,
    /// Stride cycle, radians: one full turn is two steps.
    phase: f32,
    /// Smoothed 0 (standing) to 1 (moving).
    moving: f32,
    /// Smoothed 0 (walk) to 1 (run).
    run: f32,
    /// Smoothed 0 (upright) to 1 (crouched, transceiver low).
    crouch: f32,
}

/// A joint of the figure. Its transform's rotation (and the pelvis height) is set every frame.
/// Sides: -1 left (-x), +1 right (+x).
#[derive(Component, Clone, Copy, Debug)]
enum Joint {
    Pelvis,
    Torso,
    Hip(f32),
    Knee(f32),
    Shoulder(f32),
    Elbow(f32),
}

/// The transceiver in the right hand, shown while it is the selected tool.
#[derive(Component)]
struct HeldTransceiver;

const WALK_SPEED: f32 = 3.6;
const DEBRIS_SPEED: f32 = 2.7;
const SLOW_SPEED: f32 = 0.8;
/// With the probe in hand: small steps, to place each strike about 25 cm from the last.
const PROBE_SPEED: f32 = 0.8;
/// Climbing: the speed is divided by 1 + this times the grade (rise over run), so about half
/// speed straight up the 25° slope.
const UPHILL_COST: f32 = 2.0;
/// Descending: the speed gains this times the grade, up to `DOWNHILL_MAX` times the flat speed
/// (about 1.2 times straight down the slope).
const DOWNHILL_GAIN: f32 = 0.4;
const DOWNHILL_MAX: f32 = 1.2;
/// How fast the rescuer turns to face where they walk, rad/s.
const TURN_SPEED: f32 = 12.0;
/// Radius of the rescuer's footprint, for collisions with snow blocks.
const BODY_RADIUS: f32 = 0.35;

/// Height of the hip joints above the feet when standing.
pub(super) const PELVIS_Y: f32 = 0.89;
pub(super) const LEG_SEGMENT: f32 = 0.4;
/// Upper arm and forearm: the hanging hands reach mid-thigh, as on a real person.
pub(super) const ARM_SEGMENT: f32 = 0.34;
/// Arms hang slightly away from the body.
const ARM_SPREAD: f32 = 0.12;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::Playing), spawn_player.after(super::rescue::setup)).add_systems(
        Update,
        (move_player, animate_player.after(move_player)).run_if(in_state(AppState::Playing)),
    );
}

fn spawn_player(
    mut commands: Commands,
    rescue: Res<Rescue>,
    mut meshes: ResMut<Assets<Mesh>>,
    look: Res<LookMaterials>,
) {
    let start = rescue.scenario.start;

    let yellow = Color::srgb(0.98, 0.85, 0.15);
    let transceiver = meshes.add(look::mesh(Cuboid::new(0.09, 0.14, 0.035), yellow, Quat::IDENTITY));
    let p = figure::parts(LEG_SEGMENT, ARM_SEGMENT);
    let [hips, thigh, shin, boot, torso, head, beanie, bobble, goggles, pack, upper_arm, forearm, mitten, shoulder_cap, elbow_cap, knee_cap] =
        [p.hips, p.thigh, p.shin, p.boot, p.torso, p.head, p.beanie, p.bobble, p.goggles, p.pack, p.upper_arm, p.forearm, p.mitten, p.shoulder, p.elbow, p.knee]
            .map(|mesh| meshes.add(mesh));
    // Parts are built in the frames of their joints.
    let here = Transform::default();

    let joint = |joint: Joint, x: f32, y: f32| (joint, Transform::from_xyz(x, y, 0.0), Visibility::default());

    commands
        .spawn((
            Player { yaw: 0.0, slow: false, feet: Vec3::ZERO, path_timer: 0.0, gait: Gait::default(), work: Work::default() },
            Transform::from_xyz(start.x, terrain::height(start.x, start.y), start.y),
            Visibility::default(),
            DespawnOnExit(AppState::Playing),
        ))
        .with_children(|root| {
            root.spawn(joint(Joint::Pelvis, 0.0, PELVIS_Y)).with_children(|pelvis| {
                look::spawn_figure(pelvis, hips, &look, here);
                work::spawn_tools(pelvis, &mut meshes, &look);

                for side in [-1.0, 1.0] {
                    pelvis.spawn(joint(Joint::Hip(side), 0.1 * side, -0.04)).with_children(|hip| {
                        look::spawn_figure(hip, thigh.clone(), &look, here);
                        hip.spawn(joint(Joint::Knee(side), 0.0, -LEG_SEGMENT)).with_children(|knee| {
                            look::spawn_figure(knee, knee_cap.clone(), &look, here);
                            look::spawn_figure(knee, shin.clone(), &look, here);
                            // Toes forward (-z).
                            look::spawn_figure(knee, boot.clone(), &look, here);
                        });
                    });
                }

                pelvis.spawn(joint(Joint::Torso, 0.0, 0.05)).with_children(|body| {
                    // Jacket, head with beanie and goggles, backpack on the back (+z).
                    for part in [torso, head, beanie, bobble, goggles, pack] {
                        look::spawn_figure(body, part, &look, here);
                    }

                    for side in [-1.0, 1.0] {
                        let at = SHOULDER_AT;
                        body.spawn(joint(Joint::Shoulder(side), at.x * side, at.y)).with_children(|shoulder| {
                            look::spawn_figure(shoulder, shoulder_cap.clone(), &look, here);
                            look::spawn_figure(shoulder, upper_arm.clone(), &look, here);
                            shoulder.spawn(joint(Joint::Elbow(side), 0.0, -ARM_SEGMENT)).with_children(|elbow| {
                                look::spawn_figure(elbow, elbow_cap.clone(), &look, here);
                                look::spawn_figure(elbow, forearm.clone(), &look, here);
                                look::spawn_figure(elbow, mitten.clone(), &look, here);
                                if side > 0.0 {
                                    // Held in front of the palm, screen facing the rescuer.
                                    elbow
                                        .spawn((
                                            HeldTransceiver,
                                            Transform::from_xyz(0.0, -ARM_SEGMENT - 0.06, -0.06),
                                            Visibility::default(),
                                        ))
                                        .with_children(|held| {
                                            look::spawn_figure(held, transceiver.clone(), &look, Transform::default());
                                        });
                                }
                            });
                        });
                    }
                });
            });
        });
}

pub fn move_player(
    time: Res<Time>,
    controls: Res<Controls>,
    mut rescue: ResMut<Rescue>,
    player: Single<(&mut Player, &mut Transform)>,
) {
    let (mut player, mut transform) = player.into_inner();
    let dt = time.delta_secs();
    player.slow = controls.slow;
    player.gait.speed = 0.0;
    player.gait.turn = 0.0;

    let heading = super::camera::screen_to_ground(controls.axis);
    if rescue.can_move() && heading.length() > 0.05 {
        // Turn towards where the stick points, the short way round.
        let wanted = heading.x.atan2(heading.y);
        let off = (wanted - player.yaw + PI).rem_euclid(TAU) - PI;
        let turn = off.clamp(-TURN_SPEED * dt, TURN_SPEED * dt);
        player.yaw += turn;
        let mut pos = Vec2::new(transform.translation.x, transform.translation.z);
        let before = pos;
        let speed = if rescue.tool == Tool::Probe {
            PROBE_SPEED
        } else if controls.slow {
            SLOW_SPEED
        } else if terrain::in_debris(pos.x, pos.y) {
            DEBRIS_SPEED * rescue.scenario.difficulty.debris_speed()
        } else {
            WALK_SPEED
        };
        // Slower uphill, a little faster downhill: the grade where they head, over a metre to
        // ride over the lumps of the debris.
        let dir = heading.normalize_or_zero() * 0.5;
        let grade = terrain::height(pos.x + dir.x, pos.y + dir.y) - terrain::height(pos.x - dir.x, pos.y - dir.y);
        let speed = speed * slope_factor(grade);
        pos += heading * speed * dt;
        pos.x = pos.x.clamp(terrain::TERRAIN_MIN_X + 5.0, terrain::TERRAIN_MAX_X - 5.0);
        pos.y = pos.y.clamp(terrain::TERRAIN_MIN_Z + 5.0, terrain::TERRAIN_MAX_Z - 5.0);
        // Walk around the snow blocks, sliding along their sides.
        pos = blocks::resolve(&rescue.scenario.blocks, pos, BODY_RADIUS);
        transform.translation = Vec3::new(pos.x, terrain::height(pos.x, pos.y), pos.y);
        if dt > 0.0 {
            // Actual motion, so the legs stop when blocked at the edge of the terrain.
            player.gait.speed = (pos - before).length() / dt;
            player.gait.turn = turn / dt;
        }
    }
    let facing = player.facing();
    transform.rotation = Transform::IDENTITY.looking_to(Vec3::new(facing.x, 0.0, facing.y), Vec3::Y).rotation;

    // Record the path for the debrief.
    player.path_timer -= dt;
    if player.path_timer <= 0.0 && !rescue.is_over() {
        player.path_timer = 0.5;
        rescue.path.push(Vec2::new(transform.translation.x, transform.translation.z));
    }
}

/// How much faster (above 1) or slower than on the flat the rescuer walks on this grade (rise
/// over run, positive uphill).
fn slope_factor(grade: f32) -> f32 {
    if grade > 0.0 { 1.0 / (1.0 + UPHILL_COST * grade) } else { (1.0 - DOWNHILL_GAIN * grade).min(DOWNHILL_MAX) }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Position of the torso joint in the pelvis, and of the shoulders in the torso.
pub(super) const TORSO_AT: Vec3 = Vec3::new(0.0, 0.05, 0.0);
pub(super) const SHOULDER_AT: Vec3 = Vec3::new(0.23, 0.47, 0.0);

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn animate_player(
    time: Res<Time>,
    rescue: Res<Rescue>,
    player: Single<(&mut Player, &Transform)>,
    mut joints: Query<(&Joint, &mut Transform), Without<Player>>,
    mut held: Query<&mut Visibility, With<HeldTransceiver>>,
    mut probe: Query<(&mut Transform, &mut Visibility), (With<HeldProbe>, Without<Joint>, Without<Player>, Without<HeldTransceiver>)>,
    mut shovel: Query<
        (&mut Transform, &mut Visibility),
        (With<HeldShovel>, Without<HeldProbe>, Without<Joint>, Without<Player>, Without<HeldTransceiver>),
    >,
    mut load: Query<&mut Visibility, (With<ShovelLoad>, Without<HeldShovel>, Without<HeldProbe>, Without<HeldTransceiver>)>,
) {
    let dt = time.delta_secs();
    let (mut player, root) = player.into_inner();
    let position = Vec2::new(root.translation.x, root.translation.z);
    let Player { yaw, slow, gait: g, work, feet, .. } = &mut *player;
    let pose = work.update(&rescue, position, *yaw, dt);
    *feet = root.translation
        + pose.as_ref().map_or(Vec3::ZERO, |p| root.rotation * Vec3::new(p.offset.x, p.ground, p.offset.y));
    let slow = *slow;

    // Turning on the spot also makes the feet step, and so does stepping around while probing.
    let stepping = pose.as_ref().map_or(0.0, |p| p.stepping);
    let stride = g.speed.abs() + g.turn.abs() * 0.35 + stepping;
    let ease = 1.0 - (-10.0 * dt).exp();
    g.moving += ((stride / 0.3).min(1.0) - g.moving) * ease;
    g.run += (((g.speed.abs() - 1.0) / 1.8).clamp(0.0, 1.0) - g.run) * ease;
    g.crouch += (if slow { 1.0 } else { 0.0 } - g.crouch) * ease;
    let step = mix(0.45, 1.05, g.run);
    let direction = if g.speed < -0.05 { -1.0 } else { 1.0 };
    g.phase = (g.phase + direction * stride * dt / step * PI).rem_euclid(TAU);

    let (w, r, c) = (g.moving, g.run, g.crouch);
    let leg_swing = mix(0.4, 0.75, r) * w;
    let knee_lift = mix(0.55, 1.3, r) * w;
    let knee_base = mix(0.05, 0.25, r) * w + 0.4 * c;
    let arm_swing = mix(0.3, 0.75, r) * w;
    let elbow_bend = 0.15 + mix(0.15, 1.3, r) * w;
    let bob = mix(0.025, 0.06, r) * w;
    let lean = mix(0.04, 0.22, r) * w + 0.3 * c;
    let holding = rescue.tool == Tool::Transceiver;

    let (dip, work_lean, twist) = pose.as_ref().map_or((0.0, 0.0, 0.0), |p| (p.dip, p.lean, p.twist));
    // Height of the hips above the feet: lowest when the legs are spread, never above standing.
    let pelvis_height = PELVIS_Y - 0.08 * c - dip + bob * (g.phase.cos().abs() - 1.0);
    let torso = Quat::from_rotation_y(twist)
        * Quat::from_rotation_x(-(lean + work_lean))
        * Quat::from_rotation_y(0.12 * w * g.phase.sin());
    // Knees and hips bent to bring the hips down by `dip`, feet staying on the snow.
    let squat = ((2.0 * LEG_SEGMENT - dip) / (2.0 * LEG_SEGMENT)).clamp(-1.0, 1.0).acos();
    // From heights above the feet to the pelvis frame, then to the torso frame.
    let to_pelvis = |p: Vec3| p - Vec3::Y * pelvis_height;
    let arms = pose.as_ref().and_then(|p| p.hands).map(|hands| {
        hands.map(|hand| torso.inverse() * (to_pelvis(hand) - TORSO_AT))
    });

    for (joint, mut transform) in &mut joints {
        // Phase of the leg on this side: the right leg is half a cycle behind the left one.
        let side_phase = |side: f32| if side < 0.0 { g.phase } else { g.phase + PI };
        // Positive rotations about x swing a hanging limb forward (-z).
        let rotation = match *joint {
            Joint::Pelvis => {
                let (offset, turn, ground) = pose.as_ref().map_or((Vec2::ZERO, 0.0, 0.0), |p| (p.offset, p.yaw, p.ground));
                transform.translation = Vec3::new(offset.x, ground + pelvis_height, offset.y);
                Quat::from_rotation_y(turn)
            }
            Joint::Torso => torso,
            Joint::Hip(side) => {
                Quat::from_rotation_x(leg_swing * side_phase(side).sin() + 0.25 * c + squat)
            }
            // The knee bends while the leg swings forward.
            Joint::Knee(side) => {
                Quat::from_rotation_x(-(knee_base + knee_lift * side_phase(side).cos().max(0.0) + 2.0 * squat))
            }
            Joint::Shoulder(side) => {
                if let Some(hands) = arms {
                    let hand = hands[if side < 0.0 { 0 } else { 1 }];
                    work::reach(SHOULDER_AT * Vec3::new(side, 1.0, 1.0), hand, ARM_SEGMENT).0
                } else {
                    let swing = if holding && side > 0.0 {
                        // Transceiver held up in front of the chest, steadier when crouched.
                        0.5 + 0.2 * c + 0.1 * arm_swing * g.phase.sin()
                    } else {
                        -arm_swing * side_phase(side).sin()
                    };
                    Quat::from_rotation_z(ARM_SPREAD * side) * Quat::from_rotation_x(swing)
                }
            }
            Joint::Elbow(side) => {
                if let Some(hands) = arms {
                    let hand = hands[if side < 0.0 { 0 } else { 1 }];
                    work::reach(SHOULDER_AT * Vec3::new(side, 1.0, 1.0), hand, ARM_SEGMENT).1
                } else {
                    Quat::from_rotation_x(if holding && side > 0.0 { 1.1 } else { elbow_bend })
                }
            }
        };
        transform.rotation = rotation;
    }

    for mut visibility in &mut held {
        visibility.set_if_neq(if holding { Visibility::Inherited } else { Visibility::Hidden });
    }
    let show = |shown: bool| if shown { Visibility::Inherited } else { Visibility::Hidden };
    let probe_pose = pose.as_ref().and_then(|p| p.probe);
    for (mut transform, mut visibility) in &mut probe {
        if let Some(t) = probe_pose {
            *transform = t.with_translation(to_pelvis(t.translation));
        }
        visibility.set_if_neq(show(probe_pose.is_some()));
    }
    let shovel_pose = pose.as_ref().and_then(|p| p.shovel);
    for (mut transform, mut visibility) in &mut shovel {
        if let Some(t) = shovel_pose {
            *transform = t.with_translation(to_pelvis(t.translation));
        }
        visibility.set_if_neq(show(shovel_pose.is_some()));
    }
    let loaded = pose.as_ref().is_some_and(|p| p.load);
    for mut visibility in &mut load {
        visibility.set_if_neq(show(loaded));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uphill_is_slower_and_downhill_faster() {
        let slope = terrain::SLOPE_TAN;
        assert_eq!(slope_factor(0.0), 1.0);
        // Straight up the slope about half speed, straight down a little faster.
        assert!((0.45..0.6).contains(&slope_factor(slope)));
        assert!((1.1..=DOWNHILL_MAX).contains(&slope_factor(-slope)));
        // Steeper is always harder uphill and never slower downhill.
        let mut last = slope_factor(-2.0);
        for i in -40..=40 {
            let f = slope_factor(-2.0 + (i + 40) as f32 * 0.05);
            assert!(f <= last + 1e-6, "{i}");
            last = f;
        }
    }
}
