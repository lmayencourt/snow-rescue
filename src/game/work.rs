//! The rescuer at work: probing and shovelling animations, and the tools held in hand.
//!
//! The figure (see `player`) is posed from what the rescue is doing:
//!
//! * Probing: the rescuer waits beside the probing grid (to its right on the screen, where
//!   they hide none of it). On each strike
//!   they step to the spot, lift the probe and push it down into the snow, then pull it out (or
//!   leave it in on a hit) and step back.
//! * Shovelling: each stroke chops the blade forward into the snow, lifts the load and throws it
//!   to the side, then comes back to the ready position.
//!
//! A pose gives where the figure stands, how much it bends, and where the tools are; the hands
//! reach the tool handles with a small two-joint solver (`reach`).

use bevy::prelude::*;

use super::{
    camera::screen_to_ground,
    rescue::{Rescue, Tool},
    look::{self, LookMaterials},
};
use crate::sim::terrain;

/// Probe held in the hands. Its origin is the top of the probe.
#[derive(Component)]
pub struct HeldProbe;

/// Shovel held in the hands. Its origin is the grip; the shaft runs down local -y to the blade.
#[derive(Component)]
pub struct HeldShovel;

/// Snow on the shovel blade, shown while a load is lifted.
#[derive(Component)]
pub struct ShovelLoad;

/// Length of the probe out of the snow when held, metres.
const PROBE_SHOWN: f32 = 1.3;
/// From the grip to the middle of the blade.
const SHOVEL_LENGTH: f32 = 0.8;
/// From the grip down the shaft to the left hand.
const LEFT_HAND: f32 = 0.28;
/// Horizontal distance from the feet to the probe in the hands.
const PROBE_REACH: f32 = 0.38;
/// Where the rescuer waits while probing: this far right of the grid centre, on the screen.
const PROBE_WAIT: f32 = 2.0;
/// Walking speed between probe strikes, m/s.
const PROBE_STEP_SPEED: f32 = 3.5;
/// Duration of a probe strike (lift, push, pull out), then of the pause after it.
const STRIKE_TIME: f32 = 0.7;
const STRIKE_PAUSE: f32 = 0.35;
/// Duration of a shovel stroke. Strokes can come every 0.4 s; a new one restarts it.
const STROKE_TIME: f32 = 0.5;
/// Seconds into a stroke when the snow leaves the blade (the `THROW` key pose).
pub const THROW_AT: f32 = STROKE_TIME * 0.7;

/// Animation state of the work, kept in the player.
#[derive(Debug, Default)]
pub struct Work {
    /// Probe strikes already animated.
    probes_seen: usize,
    /// Current strike: where, whether it hit, and seconds since the probe started going down
    /// (`None` while walking there).
    strike: Option<(Vec2, bool, Option<f32>)>,
    /// Where the figure stands and which way it faces (world x, z and yaw), while probing.
    stand: Option<(Vec2, f32)>,
    /// Smoothed shovel pose, so a new stroke does not jump.
    shovel: Option<ShovelPose>,
}

/// What the figure does this frame, for `player::animate_player`. Positions are in the frame of
/// the figure (it looks towards -z), with heights above its feet.
#[derive(Debug)]
pub struct Pose {
    /// Where the figure stands relative to the player's position, in the player's frame (x, z),
    /// and how it is turned from the player's heading.
    pub offset: Vec2,
    pub yaw: f32,
    /// Height of the ground there above the ground at the player's position.
    pub ground: f32,
    /// Walking speed of the feet, m/s, when the figure steps around on its own.
    pub stepping: f32,
    /// How far the hips go down (knees bent), the torso leans forward and twists (to the left).
    pub dip: f32,
    pub lean: f32,
    pub twist: f32,
    /// Targets of the left and right hands, if they hold something.
    pub hands: Option<[Vec3; 2]>,
    pub probe: Option<Transform>,
    pub shovel: Option<Transform>,
    pub load: bool,
}

#[derive(Clone, Copy, Debug)]
struct ShovelPose {
    grip: Vec3,
    /// Shaft tilt forward from hanging straight down, and turn to the left.
    tilt: f32,
    turn: f32,
    dip: f32,
    lean: f32,
    twist: f32,
}

impl ShovelPose {
    const fn new(grip: Vec3, tilt: f32, turn: f32, dip: f32, lean: f32, twist: f32) -> Self {
        Self { grip, tilt, turn, dip, lean, twist }
    }

    fn lerp(self, o: Self, t: f32) -> Self {
        Self {
            grip: self.grip.lerp(o.grip, t),
            tilt: self.tilt.lerp(o.tilt, t),
            turn: self.turn.lerp(o.turn, t),
            dip: self.dip.lerp(o.dip, t),
            lean: self.lean.lerp(o.lean, t),
            twist: self.twist.lerp(o.twist, t),
        }
    }
}

// Shovel key poses. Negative turns and twists face the right, where the snow is thrown.
// The rescuer bends well over the shovel, top hand at the right hip, lower hand out in front on
// the left of the shaft: both hands stay in front of the body and within reach along the whole
// stroke (see the tests).
// Carried across the body while walking: grip low on the right, the shaft rising to the front
// left with the blade up at head height, both arms reaching out to it so they show.
const CARRY: ShovelPose = ShovelPose::new(Vec3::new(0.2, 0.98, -0.3), 2.43, 1.0, 0.0, 0.05, 0.0);
const READY: ShovelPose = ShovelPose::new(Vec3::new(0.15, 0.58, -0.28), 0.9, 0.7, 0.3, 0.75, 0.0);
const CHOP: ShovelPose = ShovelPose::new(Vec3::new(0.15, 0.56, -0.3), 1.05, 0.6, 0.3, 0.8, 0.0);
const THROW: ShovelPose = ShovelPose::new(Vec3::new(0.1, 1.0, -0.28), 0.5, -0.8, 0.1, 0.3, -0.6);

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Piecewise smooth curve through `keys` (time, value), times increasing.
fn keyframes<T: Copy>(keys: &[(f32, T)], t: f32, lerp: impl Fn(T, T, f32) -> T) -> T {
    for pair in keys.windows(2) {
        let ((t0, a), (t1, b)) = (pair[0], pair[1]);
        if t <= t1 {
            return lerp(a, b, smooth((t - t0) / (t1 - t0)));
        }
    }
    keys[keys.len() - 1].1
}

impl Work {
    /// Advances the animation and returns the pose, or `None` for the normal walk.
    /// `position` and `yaw` are the player's own.
    pub fn update(&mut self, rescue: &Rescue, position: Vec2, yaw: f32, dt: f32) -> Option<Pose> {
        match rescue.tool {
            Tool::Probe => {
                self.shovel = None;
                Some(self.probing(rescue, position, yaw, dt))
            }
            Tool::Shovel => {
                self.stand = None;
                self.strike = None;
                self.probes_seen = rescue.probes.len();
                Some(self.shovelling(rescue, position, yaw, dt))
            }
            Tool::Transceiver => {
                *self = Work { probes_seen: rescue.probes.len(), ..default() };
                None
            }
        }
    }

    fn probing(&mut self, rescue: &Rescue, position: Vec2, yaw: f32, dt: f32) -> Pose {
        let center = rescue.probe_center.unwrap_or(position);
        // A new strike: go there (a later click replaces an earlier one not yet done).
        if rescue.probes.len() > self.probes_seen {
            self.probes_seen = rescue.probes.len();
            if let Some(&(at, hit)) = rescue.probes.last() {
                self.strike = Some((at, hit, None));
            }
        }

        // Where to stand: at the probe spot, coming from the waiting place, or back there facing
        // the grid.
        let wait = center + screen_to_ground(Vec2::X) * PROBE_WAIT;
        let to_center = center - wait;
        let (goal, goal_yaw) = match self.strike {
            Some((at, _, _)) => {
                let dir = (at - wait).normalize_or(to_center);
                (at - dir * PROBE_REACH, dir.x.atan2(dir.y))
            }
            None => (wait, to_center.x.atan2(to_center.y)),
        };
        let (stand, face) = self.stand.get_or_insert((position, yaw));
        let to_goal = goal - *stand;
        let step = (PROBE_STEP_SPEED * dt).min(to_goal.length());
        *stand += to_goal.normalize_or_zero() * step;
        let turn = (goal_yaw - *face + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        *face += turn * (1.0 - (-12.0 * dt).exp());
        let (stand, face) = (*stand, *face);
        let stepping = if dt > 0.0 { step / dt } else { 0.0 };
        let arrived = to_goal.length() < 0.02;

        // The strike itself, once there.
        let mut top = 1.25;
        let mut holding = rescue.probe_hit.is_none();
        if let Some((_, hit, clock)) = &mut self.strike {
            if clock.is_none() && arrived {
                *clock = Some(0.0);
            }
            holding = true;
            if let Some(t) = clock {
                *t += dt;
                top = keyframes(&[(0.0, 1.25), (0.2, 1.42), (0.42, 0.85), (STRIKE_TIME, 1.25)], *t, f32::lerp);
                // On a hit the probe stays in the snow (`rescue` shows it there).
                holding = !(*hit && *t > 0.42);
            }
        }
        if self.strike.is_some_and(|(_, _, clock)| clock.is_some_and(|t| t > STRIKE_TIME + STRIKE_PAUSE)) {
            self.strike = None;
        }
        // Bend down with the probe: knees, then back.
        let down = ((1.25 - top) / 0.4).clamp(0.0, 1.0);
        let probe = Vec3::new(0.0, top, -PROBE_REACH);
        let hands = [probe + Vec3::new(-0.03, -0.22, 0.0), probe + Vec3::new(0.03, -0.02, 0.0)];

        let local = Vec2::from_angle(yaw).rotate(stand - position);
        Pose {
            // The player's frame: x right, z back; `from_angle(yaw)` turns world (x, z) into it.
            offset: Vec2::new(-local.x, -local.y),
            yaw: face - yaw,
            ground: terrain::height(stand.x, stand.y) - terrain::height(position.x, position.y),
            stepping,
            dip: 0.18 * down,
            lean: 0.25 + 0.35 * down,
            twist: 0.0,
            hands: holding.then_some(hands),
            probe: holding.then(|| Transform::from_translation(probe)),
            shovel: None,
            load: false,
        }
    }

    fn shovelling(&mut self, rescue: &Rescue, position: Vec2, yaw: f32, dt: f32) -> Pose {
        let (target, stroke, face) = match &rescue.dig {
            Some(dig) => {
                // Facing the probe, where the hole goes.
                let dir = rescue.probe_hit.map(|p| p - position).filter(|d| d.length() > 0.1);
                let face = dir.map_or(yaw, |d| d.x.atan2(d.y));
                let t = dig.last_stroke.map_or(1.0, |(_, age)| age / STROKE_TIME);
                let pose = keyframes(&[(0.0, READY), (0.35, CHOP), (0.7, THROW), (1.0, READY)], t, ShovelPose::lerp);
                (pose, Some(t), face)
            }
            None => (CARRY, None, yaw),
        };
        let pose = self.shovel.get_or_insert(target);
        *pose = pose.lerp(target, 1.0 - (-25.0 * dt).exp());
        let p = *pose;

        let rotation = Quat::from_rotation_y(p.turn) * Quat::from_rotation_x(p.tilt);
        let left = p.grip + rotation * Vec3::new(0.0, -LEFT_HAND, 0.0);
        Pose {
            offset: Vec2::ZERO,
            yaw: face - yaw,
            ground: 0.0,
            stepping: 0.0,
            dip: p.dip,
            lean: p.lean,
            twist: p.twist,
            hands: Some([left, p.grip]),
            probe: None,
            shovel: Some(Transform::from_translation(p.grip).with_rotation(rotation)),
            load: stroke.is_some_and(|t| (0.4..0.75).contains(&t)),
        }
    }
}

/// Rotations of the shoulder and elbow that put the hand on `hand`, given the shoulder's
/// position: both in the torso's frame. The elbow bends forward, like a real one, and points
/// down and a little out (see `ELBOW_POLE`), never back behind the body.
pub fn reach(shoulder: Vec3, hand: Vec3, segment: f32) -> (Quat, Quat) {
    let d = hand - shoulder;
    let length = d.length().clamp(0.05, 2.0 * segment - 1e-3);
    let u = d.normalize_or(Vec3::NEG_Y);
    // Swing forward, then sideways, so the arm hangs along `u`; then fold the elbow.
    let forward = (-u.z).atan2(-u.y);
    let side = u.x.clamp(-1.0, 1.0).asin();
    let bend = (length / (2.0 * segment)).acos();
    let upper = Quat::from_rotation_x(forward) * Quat::from_rotation_z(side) * Quat::from_rotation_x(-bend);
    // Turn the arm about the shoulder-hand line (the hand stays put) so the elbow points the way
    // of the pole, on this arm's side.
    let elbow = upper * Vec3::new(0.0, -segment, 0.0);
    let pole = ELBOW_POLE * Vec3::new(shoulder.x.signum(), 1.0, 1.0);
    let (e, p) = (elbow.reject_from_normalized(u), pole.reject_from_normalized(u));
    let swivel = if e.length_squared() > 1e-8 && p.length_squared() > 1e-8 {
        u.dot(e.cross(p)).atan2(e.dot(p))
    } else {
        0.0
    };
    (Quat::from_axis_angle(u, swivel) * upper, Quat::from_rotation_x(2.0 * bend))
}

/// Where a bent elbow points, for the right arm (mirrored for the left): mostly down, a little
/// out to the side, as when holding a tool in front of the body.
const ELBOW_POLE: Vec3 = Vec3::new(0.45, -1.0, 0.0);

/// Spawns the held tools under the figure's pelvis. They start hidden.
pub fn spawn_tools(pelvis: &mut ChildSpawnerCommands, meshes: &mut Assets<Mesh>, look: &LookMaterials) {
    let mut part = |shape: Mesh, color: Color| meshes.add(look::mesh(shape, color, Quat::IDENTITY));
    let metal = Color::srgb(0.72, 0.74, 0.8);
    let probe = part(Cylinder::new(0.012, PROBE_SHOWN).into(), metal);
    let shaft = part(Cylinder::new(0.018, SHOVEL_LENGTH - 0.12).into(), Color::srgb(0.2, 0.2, 0.25));
    let grip = part(Cuboid::new(0.11, 0.03, 0.03).into(), Color::srgb(0.2, 0.2, 0.25));
    let blade = part(Cuboid::new(0.22, 0.28, 0.025).into(), Color::srgb(0.9, 0.25, 0.2));
    let snow = part(Sphere::new(0.09).mesh().ico(1).unwrap(), Color::srgb(0.95, 0.97, 1.0));

    pelvis.spawn((HeldProbe, Transform::default(), Visibility::Hidden)).with_children(|p| {
        p.spawn((look::figure(probe, look), Transform::from_xyz(0.0, -PROBE_SHOWN / 2.0, 0.0)));
    });
    pelvis.spawn((HeldShovel, Transform::default(), Visibility::Hidden)).with_children(|s| {
        s.spawn((look::figure(shaft, look), Transform::from_xyz(0.0, -(SHOVEL_LENGTH - 0.12) / 2.0, 0.0)));
        look::spawn_figure(s, grip, look, Transform::default());
        look::spawn_figure(s, blade, look, Transform::from_xyz(0.0, -SHOVEL_LENGTH, 0.0));
        // The load sits in the scoop, on the front of the blade.
        s.spawn((ShovelLoad, Transform::from_xyz(0.0, -SHOVEL_LENGTH + 0.02, -0.05), Visibility::Hidden))
            .with_children(|l| look::spawn_figure(l, snow, look, Transform::from_scale(Vec3::new(1.0, 0.8, 0.7))));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hand position from the rotations, as the joints chain them.
    fn hand(shoulder: Vec3, (s, e): (Quat, Quat), segment: f32) -> Vec3 {
        shoulder + s * (Vec3::new(0.0, -segment, 0.0) + e * Vec3::new(0.0, -segment, 0.0))
    }

    #[test]
    fn reach_puts_the_hand_on_the_target() {
        let shoulder = Vec3::new(0.25, 0.5, 0.0);
        for target in [
            Vec3::new(0.0, 0.3, -0.38),
            Vec3::new(0.05, 0.1, -0.3),
            Vec3::new(0.3, 0.0, -0.1),
            Vec3::new(0.4, 0.2, -0.2),
        ] {
            let got = hand(shoulder, reach(shoulder, target, 0.3), 0.3);
            assert!(got.distance(target) < 1e-3, "{target} -> {got}");
        }
        // The bent elbow points outwards (away from the body's middle), not back.
        for (shoulder, target) in [(Vec3::new(0.25, 0.5, 0.0), Vec3::new(0.2, 0.25, -0.2)), (Vec3::new(-0.25, 0.5, 0.0), Vec3::new(-0.1, 0.2, -0.3))] {
            let (s, _) = reach(shoulder, target, 0.3);
            let elbow = s * Vec3::new(0.0, -0.3, 0.0);
            assert!(elbow.x * shoulder.x.signum() > 0.05, "{shoulder}: elbow {elbow}");
            assert!(elbow.z < 0.1, "{shoulder}: elbow {elbow} sticks out behind");
        }
        // Out of reach: the arm points straight at it.
        let far = Vec3::new(0.25, 0.5, -2.0);
        let got = hand(shoulder, reach(shoulder, far, 0.3), 0.3);
        assert!(got.distance(Vec3::new(0.25, 0.5, -0.6)) < 1e-2, "{got}");
    }

    /// The hands of a shovel pose (left, right) in the torso's frame, as `player` poses them.
    fn hands_in_torso(p: ShovelPose) -> [Vec3; 2] {
        use super::super::player::{PELVIS_Y, TORSO_AT};
        let rotation = Quat::from_rotation_y(p.turn) * Quat::from_rotation_x(p.tilt);
        let left = p.grip + rotation * Vec3::new(0.0, -LEFT_HAND, 0.0);
        let torso = Quat::from_rotation_y(p.twist) * Quat::from_rotation_x(-p.lean);
        [left, p.grip].map(|hand| torso.inverse() * (hand - Vec3::Y * (PELVIS_Y - p.dip) - TORSO_AT))
    }

    #[test]
    fn both_hands_hold_the_shovel_in_front_of_the_body() {
        use super::super::player::{ARM_SEGMENT, SHOULDER_AT};
        let keys = [(0.0, READY), (0.35, CHOP), (0.7, THROW), (1.0, READY)];
        let stroke = (0..=40).map(|i| keyframes(&keys, i as f32 / 40.0, ShovelPose::lerp));
        for (i, pose) in std::iter::once(CARRY).chain(stroke).enumerate() {
            for (hand, side) in hands_in_torso(pose).into_iter().zip([-1.0, 1.0]) {
                let shoulder = SHOULDER_AT * Vec3::new(side, 1.0, 1.0);
                // Within reach with a slightly bent elbow, and out in front of the jacket (its
                // front is about 0.13 m ahead of the torso's axis), not buried in it.
                assert!(hand.distance(shoulder) < 2.0 * ARM_SEGMENT - 0.01, "pose {i}, side {side}: {hand} out of reach");
                assert!(hand.z < -0.15, "pose {i}, side {side}: {hand} inside the body");
            }
        }
    }

    #[test]
    fn shovel_is_carried_high() {
        let p = CARRY;
        let rotation = Quat::from_rotation_y(p.turn) * Quat::from_rotation_x(p.tilt);
        let blade = p.grip + rotation * Vec3::new(0.0, -SHOVEL_LENGTH, 0.0);
        // Blade up at head height, in front and to the left.
        assert!(blade.y > 1.45 && blade.x < -0.1 && blade.z < -0.3, "{blade}");
    }

    #[test]
    fn keyframes_pass_through_keys() {
        let keys = [(0.0, 1.0), (0.5, 3.0), (1.0, 2.0)];
        assert_eq!(keyframes(&keys, 0.0, f32::lerp), 1.0);
        assert_eq!(keyframes(&keys, 0.5, f32::lerp), 3.0);
        assert_eq!(keyframes(&keys, 2.0, f32::lerp), 2.0);
    }
}
