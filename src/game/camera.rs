//! One camera, three framings: a scenic view for the title, an isometric follow camera while
//! playing, and a top-down map for the debrief.
//!
//! While playing, the view is orthographic from a fixed angle, like a 2D isometric game: it looks
//! diagonally up the slope (looking down it would see the snow at a grazing angle) and never
//! turns. The controls and the transceiver arrow work in screen directions (`screen_to_ground`).
//! The view zooms in for probing and digging.

use bevy::{
    camera::ScalingMode,
    picking::mesh_picking::MeshPickingCamera,
    prelude::*,
    render::view::Tonemapping,
    window::PrimaryWindow,
};

use super::{
    AppState, SKY,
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
        .add_systems(OnEnter(AppState::Playing), isometric)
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

/// Horizontal direction the camera looks along while playing (x, z): diagonally uphill.
const ISO_FORWARD: Vec2 = Vec2::new(-std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2);
/// Angle of the view below the horizon: 30°, the angle of 2:1 pixel-art isometric games.
const ISO_PITCH: f32 = std::f32::consts::FRAC_PI_6;
/// Distance from the camera to the rescuer (orthographic, so it only has to clear the terrain).
const ISO_DISTANCE: f32 = 80.0;
/// Height of the view, metres: walking, digging, probing.
const VIEW_WALK: f32 = 15.0;
const VIEW_DIG: f32 = 8.0;
const VIEW_PROBE: f32 = 6.0;

/// The ground direction (x, z) for a direction on the screen (`x` right, `y` up), of the same
/// length.
pub fn screen_to_ground(screen: Vec2) -> Vec2 {
    let right = Vec2::new(-ISO_FORWARD.y, ISO_FORWARD.x);
    right * screen.x + ISO_FORWARD * screen.y
}

/// Angle on the screen from "up" to the ground direction `dir`, positive clockwise.
pub fn screen_angle(dir: Vec2) -> f32 {
    let right = Vec2::new(-ISO_FORWARD.y, ISO_FORWARD.x);
    dir.dot(right).atan2(dir.dot(ISO_FORWARD))
}

fn isometric(camera: Single<(&mut Projection, &mut DistanceFog), With<MainCamera>>) {
    let (mut projection, mut fog) = camera.into_inner();
    *projection = Projection::from(OrthographicProjection {
        scaling_mode: ScalingMode::FixedVertical { viewport_height: VIEW_WALK },
        far: 2.0 * ISO_DISTANCE + 400.0,
        ..OrthographicProjection::default_3d()
    });
    // Haze on the slope far above, for depth.
    *fog = DistanceFog {
        color: SKY,
        falloff: FogFalloff::Linear { start: ISO_DISTANCE + 40.0, end: ISO_DISTANCE + 260.0 },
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
    player: Single<&Transform, (With<super::player::Player>, Without<MainCamera>)>,
    camera: Single<(&mut Transform, &mut Projection), With<MainCamera>>,
    mut initialised: Local<bool>,
) {
    let (mut camera, mut projection) = camera.into_inner();
    let mut target = player.translation;
    let view = match (rescue.tool, rescue.probe_center) {
        // Centred on the probing grid.
        (Tool::Probe, Some(c)) => {
            target = Vec3::new(c.x, terrain::height(c.x, c.y), c.y);
            VIEW_PROBE
        }
        _ if rescue.dig.is_some() => VIEW_DIG,
        _ => VIEW_WALK,
    };
    // Aim at the rescuer's waist.
    let target = target + Vec3::Y * 0.8;
    let look = Vec3::new(ISO_FORWARD.x * ISO_PITCH.cos(), -ISO_PITCH.sin(), ISO_FORWARD.y * ISO_PITCH.cos());
    let eye = target - look * ISO_DISTANCE;

    // Snap on the first frame of a scenario, then follow smoothly.
    let snap = !*initialised || camera.translation.distance(eye) > 40.0;
    *initialised = true;
    let k = if snap { 1.0 } else { 1.0 - (-6.0 * time.delta_secs()).exp() };
    camera.translation = camera.translation.lerp(eye, k);
    camera.look_to(look, Vec3::Y);
    if let Projection::Orthographic(ortho) = &mut *projection
        && let ScalingMode::FixedVertical { viewport_height } = &mut ortho.scaling_mode
    {
        *viewport_height += (view - *viewport_height) * if snap { 1.0 } else { 1.0 - (-4.0 * time.delta_secs()).exp() };
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_directions_and_arrow_agree() {
        // Up the screen is up the slope (-z), diagonally.
        let up = screen_to_ground(Vec2::Y);
        assert!(up.y < 0.0 && up.is_normalized());
        // Pushing the stick at some angle walks a way the arrow shows at that same angle.
        for i in 0..16 {
            let a = i as f32 / 16.0 * std::f32::consts::TAU - std::f32::consts::PI + 0.01;
            // Clockwise from up, as the arrow turns.
            let stick = Vec2::new(a.sin(), a.cos());
            assert!((screen_angle(screen_to_ground(stick)) - a).abs() < 1e-4, "{a}");
        }
    }
}
