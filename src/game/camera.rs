//! One camera, three framings: a scenic view for the title, a top-down follow camera while
//! playing, and a top-down map for the debrief.
//!
//! While playing, the camera looks down from high above and slightly behind the rescuer and
//! turns with them, so "up on the screen" is always "straight ahead": the transceiver arrow and
//! the turn-then-walk controls read the same way.

use bevy::{
    camera::ScalingMode,
    picking::mesh_picking::MeshPickingCamera,
    prelude::*,
    render::view::Tonemapping,
    window::PrimaryWindow,
};

use super::{
    AppState, SKY,
    player::Player,
    rescue::{Rescue, Tool},
};
use crate::sim::terrain;

#[derive(Component)]
pub struct MainCamera;

/// Height of the debrief map, in metres.
const MAP_HEIGHT: f32 = 120.0;
/// Fraction of the screen width taken by the debrief panel, on the right.
pub const DEBRIEF_PANEL_WIDTH: f32 = 0.42;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn_camera)
        .add_systems(OnEnter(AppState::Title), perspective)
        .add_systems(OnEnter(AppState::Playing), perspective)
        .add_systems(OnEnter(AppState::Debrief), top_down)
        .add_systems(Update, title_view.run_if(in_state(AppState::Title)))
        .add_systems(
            PostUpdate,
            follow_player
                .before(TransformSystems::Propagate)
                .run_if(in_state(AppState::Playing)),
        )
        .add_systems(Update, frame_map.run_if(in_state(AppState::Debrief)));
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        MeshPickingCamera,
        DistanceFog::default(),
        // The toon palette is baked into unlit colours: show them as they are.
        Tonemapping::None,
        Transform::from_xyz(0.0, 30.0, 150.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn perspective(camera: Single<(&mut Projection, &mut DistanceFog), With<MainCamera>>) {
    let (mut projection, mut fog) = camera.into_inner();
    *projection = Projection::Perspective(PerspectiveProjection::default());
    *fog = DistanceFog {
        color: SKY,
        falloff: FogFalloff::Linear { start: 90.0, end: 340.0 },
        ..default()
    };
}

fn top_down(camera: Single<(&mut Projection, &mut DistanceFog), With<MainCamera>>) {
    let (mut projection, mut fog) = camera.into_inner();
    *projection = Projection::from(OrthographicProjection {
        scaling_mode: ScalingMode::FixedVertical { viewport_height: MAP_HEIGHT },
        ..OrthographicProjection::default_3d()
    });
    *fog = DistanceFog {
        color: SKY,
        falloff: FogFalloff::Linear { start: 5000.0, end: 6000.0 },
        ..default()
    };
}

fn title_view(time: Res<Time>, mut camera: Single<&mut Transform, With<MainCamera>>) {
    let t = time.elapsed_secs() * 0.05;
    let eye = Vec3::new(35.0 * t.sin(), 0.0, 150.0);
    let eye = eye.with_y(terrain::height(eye.x, eye.z) + 12.0);
    let target = Vec3::new(0.0, terrain::height(0.0, 30.0), 30.0);
    **camera = Transform::from_translation(eye).looking_at(target, Vec3::Y);
}

fn follow_player(
    time: Res<Time>,
    rescue: Res<Rescue>,
    player: Single<(&Player, &Transform), Without<MainCamera>>,
    mut camera: Single<&mut Transform, With<MainCamera>>,
    mut initialised: Local<bool>,
) {
    let (player, transform) = *player;
    let mut p = transform.translation;
    // While probing, centred on the probing grid.
    if rescue.tool == Tool::Probe
        && let Some(c) = rescue.probe_center
    {
        p = Vec3::new(c.x, terrain::height(c.x, c.y), c.y);
    }
    let f = player.facing();
    let forward = Vec3::new(f.x, 0.0, f.y);
    let right = Vec3::new(-f.y, 0.0, f.x);
    let (back, side, up, look_ahead) = match (rescue.tool, rescue.dig.is_some()) {
        // Steep view of the probing grid, with the rescuer waiting at the bottom of the screen.
        (Tool::Probe, _) => (2.6, 0.0, 4.2, -0.1),
        // Over the shoulder, so the player does not hide the hole.
        (Tool::Shovel, true) => (1.5, 2.0, 6.0, 1.0),
        // Top-down, tilted about 60° so the figure still reads; more room ahead than behind.
        _ => (5.0, 0.0, 11.0, 2.0),
    };
    let eye = p - forward * back + right * side + Vec3::Y * up;
    let eye = eye.max(Vec3::new(f32::MIN, terrain::height(eye.x, eye.z) + 1.0, f32::MIN));
    let target = Transform::from_translation(eye).looking_at(p + forward * look_ahead + Vec3::Y * 0.6, Vec3::Y);

    // Snap on the first frame of a scenario, then follow smoothly.
    let snap = !*initialised || camera.translation.distance(eye) > 40.0;
    *initialised = true;
    let k = if snap { 1.0 } else { 1.0 - (-6.0 * time.delta_secs()).exp() };
    camera.translation = camera.translation.lerp(target.translation, k);
    camera.rotation = camera.rotation.slerp(target.rotation, k);
}

fn frame_map(
    window: Single<&Window, With<PrimaryWindow>>,
    mut camera: Single<&mut Transform, With<MainCamera>>,
) {
    let aspect = window.width() / window.height().max(1.0);
    let width = MAP_HEIGHT * aspect;
    // Centre the debris in the part of the screen left of the panel.
    let center = Vec2::new(0.0, (terrain::DEBRIS_MIN_Z + terrain::DEBRIS_MAX_Z) / 2.0);
    let x = center.x + width * DEBRIEF_PANEL_WIDTH / 2.0;
    **camera = Transform::from_xyz(x, 300.0, center.y).looking_at(Vec3::new(x, 0.0, center.y), Vec3::NEG_Z);
}
