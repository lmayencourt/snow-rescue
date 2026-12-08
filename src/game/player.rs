//! The rescuer: tank-style movement (turn + walk), so following the transceiver arrow is
//! "turn until the arrow points up, then walk".

use bevy::prelude::*;

use super::{
    AppState,
    input::Controls,
    rescue::{Rescue, Tool},
    toon::{self, ToonMaterials},
};
use crate::sim::terrain;

#[derive(Component, Debug)]
pub struct Player {
    /// Heading angle; 0 faces downhill (+z).
    pub yaw: f32,
    /// Walking slowly with the transceiver low.
    pub slow: bool,
    path_timer: f32,
}

impl Player {
    /// Horizontal facing direction (x, z).
    pub fn facing(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos())
    }
}

const WALK_SPEED: f32 = 2.2;
const DEBRIS_SPEED: f32 = 1.6;
const SLOW_SPEED: f32 = 0.5;
const TURN_SPEED: f32 = 2.0;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::Playing), spawn_player.after(super::rescue::setup))
        .add_systems(Update, move_player.run_if(in_state(AppState::Playing)));
}

fn spawn_player(
    mut commands: Commands,
    rescue: Res<Rescue>,
    mut meshes: ResMut<Assets<Mesh>>,
    toon: Res<ToonMaterials>,
) {
    let start = rescue.scenario.start;
    let body = meshes.add(toon::mesh(Capsule3d::new(0.28, 0.9), Color::srgb(0.15, 0.45, 0.75), Quat::IDENTITY));
    let head = meshes.add(toon::mesh(Sphere::new(0.2).mesh().uv(10, 7), Color::srgb(0.95, 0.8, 0.7), Quat::IDENTITY));
    let pack = meshes.add(toon::mesh(Cuboid::new(0.4, 0.5, 0.22), Color::srgb(0.95, 0.55, 0.1), Quat::IDENTITY));
    commands
        .spawn((
            Player { yaw: 0.0, slow: false, path_timer: 0.0 },
            Transform::from_xyz(start.x, terrain::height(start.x, start.y), start.y),
            Visibility::default(),
            DespawnOnExit(AppState::Playing),
        ))
        .with_children(|p| {
            toon::spawn_outlined(p, body, &toon, Transform::from_xyz(0.0, 0.75, 0.0), 0.08);
            toon::spawn_outlined(p, head, &toon, Transform::from_xyz(0.0, 1.55, 0.0), 0.12);
            // Backpack on the back (local +z, the model looks towards -z).
            toon::spawn_outlined(p, pack, &toon, Transform::from_xyz(0.0, 0.95, 0.3), 0.1);
        });
}

pub fn move_player(
    time: Res<Time>,
    controls: Res<Controls>,
    mut rescue: ResMut<Rescue>,
    player: Single<(&mut Player, &mut Transform, &mut Visibility)>,
) {
    let (mut player, mut transform, mut visibility) = player.into_inner();
    // Hidden while probing, so the camera can look straight down at the probing grid.
    visibility.set_if_neq(if rescue.tool == Tool::Probe { Visibility::Hidden } else { Visibility::Inherited });
    let dt = time.delta_secs();
    player.slow = controls.slow;

    if rescue.can_move() {
        // Turning right is clockwise seen from above.
        player.yaw -= controls.axis.x * TURN_SPEED * dt * if controls.slow { 0.6 } else { 1.0 };
        let mut pos = Vec2::new(transform.translation.x, transform.translation.z);
        let speed = if controls.slow {
            SLOW_SPEED
        } else if terrain::in_debris(pos.x, pos.y) {
            DEBRIS_SPEED
        } else {
            WALK_SPEED
        };
        pos += player.facing() * controls.axis.y * speed * dt;
        pos.x = pos.x.clamp(terrain::TERRAIN_MIN_X + 5.0, terrain::TERRAIN_MAX_X - 5.0);
        pos.y = pos.y.clamp(terrain::TERRAIN_MIN_Z + 5.0, terrain::TERRAIN_MAX_Z - 5.0);
        transform.translation = Vec3::new(pos.x, terrain::height(pos.x, pos.y), pos.y);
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
