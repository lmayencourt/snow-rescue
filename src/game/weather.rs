//! Weather and light on the snow: falling snow, sparkles twinkling on the surface, and low clouds
//! drifting over the upper slope.
//!
//! Flakes and sparkles live in a box around the point the camera looks at and wrap round it, so a
//! few hundred are enough. All are tiny unlit meshes sharing one mesh and material each, which
//! Bevy draws in a few batched calls.

use std::f32::consts::{FRAC_PI_4, TAU};

use bevy::prelude::*;

use super::{AppState, camera, rocks};
use crate::sim::{rng::Rng, terrain};

const FLAKES: usize = 600;
/// Size of the box of falling snow round the camera focus (x, y, z), metres.
const SNOW_BOX: Vec3 = Vec3::new(56.0, 30.0, 56.0);
const SPARKLES: usize = 140;
/// Sparkles twinkle on the snow within this distance of the camera focus.
const SPARKLE_RADIUS: f32 = 18.0;

#[derive(Component)]
struct Flake {
    speed: f32,
    phase: f32,
    size: f32,
}

#[derive(Component)]
struct Sparkle {
    phase: f32,
    rate: f32,
}

#[derive(Component)]
struct Cloud {
    speed: f32,
}

#[derive(Resource)]
struct WeatherRng(Rng);

pub fn plugin(app: &mut App) {
    app.insert_resource(WeatherRng(Rng::new(77)))
        .add_systems(Startup, spawn_clouds)
        .add_systems(OnEnter(AppState::Playing), spawn_snow)
        .add_systems(Update, drift_clouds)
        .add_systems(Update, (fall, twinkle).run_if(in_state(AppState::Playing)));
}

/// Rotation that turns a mesh facing +z towards the playing camera.
fn facing_camera() -> Quat {
    Transform::IDENTITY.looking_to(camera::iso_look(), Vec3::Y).rotation
}

fn spawn_snow(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut rng: ResMut<WeatherRng>,
) {
    let rng = &mut rng.0;
    let unlit = |c: Color| StandardMaterial { base_color: c, unlit: true, ..default() };
    let flake = meshes.add(RegularPolygon::new(0.07, 6));
    let flake_mat = materials.add(unlit(Color::srgb(0.98, 0.99, 1.0)));
    let face = facing_camera();
    for _ in 0..FLAKES {
        let p = Vec3::new(rng.range(-0.5, 0.5), rng.range(-0.5, 0.5), rng.range(-0.5, 0.5)) * SNOW_BOX;
        commands.spawn((
            Flake { speed: rng.range(0.6, 1.3), phase: rng.range(0.0, TAU), size: rng.range(0.6, 1.3) },
            Mesh3d(flake.clone()),
            MeshMaterial3d(flake_mat.clone()),
            Transform::from_translation(p).with_rotation(face),
            DespawnOnExit(AppState::Playing),
        ));
    }

    // A glint: a small four-pointed star, tinted like light split by an ice crystal.
    let star = meshes.add(star_mesh());
    let tints = [Color::srgb(0.75, 0.92, 1.0), Color::srgb(1.0, 0.95, 0.72), Color::srgb(1.0, 1.0, 1.0)]
        .map(|c| materials.add(unlit(c)));
    for i in 0..SPARKLES {
        commands.spawn((
            Sparkle { phase: rng.range(0.0, TAU), rate: rng.range(1.5, 3.5) },
            Mesh3d(star.clone()),
            MeshMaterial3d(tints[i % tints.len()].clone()),
            // Placed round the focus on the first frame.
            Transform::from_translation(Vec3::splat(1e4)).with_rotation(face).with_scale(Vec3::ZERO),
            DespawnOnExit(AppState::Playing),
        ));
    }
}

fn star_mesh() -> Mesh {
    let (long, short) = (0.12, 0.025);
    let mut positions = Vec::new();
    for k in 0..4 {
        let a = k as f32 * std::f32::consts::FRAC_PI_2;
        let tip = Vec2::from_angle(a) * long;
        let l = Vec2::from_angle(a + FRAC_PI_4) * short;
        let r = Vec2::from_angle(a - FRAC_PI_4) * short;
        for p in [Vec2::ZERO, r, tip, Vec2::ZERO, tip, l] {
            positions.push([p.x, p.y, 0.0]);
        }
    }
    let normals = vec![[0.0, 0.0, 1.0]; positions.len()];
    Mesh::new(bevy::render::render_resource::PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
}

/// Wraps `p` into the box of `size` centred on `center`.
fn wrap(p: Vec3, center: Vec3, size: Vec3) -> Vec3 {
    center + (p - center + size / 2.0).rem_euclid(size) - size / 2.0
}

/// The camera, as the snowfall reads it.
type CameraView<'w, 's> = Single<'w, 's, (&'static Transform, &'static Projection), (With<camera::MainCamera>, Without<Flake>)>;

fn fall(
    time: Res<Time>,
    camera: CameraView,
    mut flakes: Query<(&Flake, &mut Transform)>,
) {
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    let (camera, projection) = *camera;
    let focus = camera::focus(camera);
    // Flakes keep about the same size on screen when the view zooms in (probing, digging).
    let zoom = match projection {
        Projection::Orthographic(o) => match o.scaling_mode {
            bevy::camera::ScalingMode::FixedVertical { viewport_height } => viewport_height / camera::VIEW_WALK,
            _ => 1.0,
        },
        _ => 1.0,
    }
    .clamp(0.25, 1.0);
    for (flake, mut transform) in &mut flakes {
        // Falling, swaying, and carried a little by a breeze across the slope.
        let sway = (t * 0.8 + flake.phase).sin() * 0.35;
        let motion = Vec3::new(0.35 + sway, -flake.speed, 0.1 * (t * 0.5 + flake.phase).cos());
        transform.translation = wrap(transform.translation + motion * dt, focus, SNOW_BOX);
        transform.scale = Vec3::splat(flake.size * zoom);
    }
}

fn twinkle(
    time: Res<Time>,
    mut rng: ResMut<WeatherRng>,
    camera: Single<&Transform, (With<camera::MainCamera>, Without<Sparkle>)>,
    mut sparkles: Query<(&mut Sparkle, &mut Transform)>,
) {
    let t = time.elapsed_secs();
    let focus = camera::focus(&camera);
    let rng = &mut rng.0;
    for (mut sparkle, mut transform) in &mut sparkles {
        let ground = Vec2::new(transform.translation.x, transform.translation.z);
        let wave = (t * sparkle.rate + sparkle.phase).sin();
        // Off the area, or between two glints: move to a new spot round the focus.
        let far = ground.distance(Vec2::new(focus.x, focus.z)) > SPARKLE_RADIUS;
        if far || (wave < -0.99 && rng.next_f32() < 0.5) {
            let p = Vec2::new(focus.x, focus.z)
                + Vec2::from_angle(rng.range(0.0, TAU)) * SPARKLE_RADIUS * rng.next_f32().sqrt();
            transform.translation = Vec3::new(p.x, terrain::height(p.x, p.y) + 0.08, p.y);
            sparkle.phase = rng.range(0.0, TAU);
        }
        // A short, sharp glint, then nothing for a while.
        let glint = wave.max(0.0).powi(16);
        transform.scale = Vec3::splat(glint);
    }
}

fn spawn_clouds(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut rng = Rng::new(404);
    let mist = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 1.0, 1.0, 0.72),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    for _ in 0..8 {
        let x = rng.range(terrain::TERRAIN_MIN_X, terrain::TERRAIN_MAX_X);
        let z = rng.range(terrain::TERRAIN_MIN_Z + 5.0, -15.0);
        let y = terrain::height(x, z) + rng.range(6.0, 14.0);
        commands
            .spawn((
                Cloud { speed: rng.range(0.4, 0.9) },
                Transform::from_xyz(x, y, z),
                Visibility::default(),
            ))
            .with_children(|cloud| {
                // A few soft lumps side by side, flatter and wider than tall.
                let size = rng.range(5.0, 9.0);
                for i in 0..rng.range(3.0, 5.0) as usize {
                    let half = Vec3::new(size * rng.range(0.4, 0.6), size * rng.range(0.18, 0.28), size * rng.range(0.3, 0.45));
                    let mesh = rocks::lump(&mut rng, rocks::Material::Cloud, half, Quat::IDENTITY);
                    let at = Vec3::new((i as f32 - 1.5) * size * 0.45, rng.range(-0.3, 0.5) * half.y, rng.range(-0.3, 0.3) * size);
                    cloud.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(mist.clone()), Transform::from_translation(at)));
                }
            });
    }
}

fn drift_clouds(time: Res<Time>, mut clouds: Query<(&Cloud, &mut Transform)>) {
    let span = terrain::TERRAIN_MAX_X - terrain::TERRAIN_MIN_X + 40.0;
    for (cloud, mut transform) in &mut clouds {
        let x = transform.translation.x + cloud.speed * time.delta_secs();
        // Leaving on one side, back on the other.
        transform.translation.x = (x - terrain::TERRAIN_MIN_X + 20.0).rem_euclid(span) + terrain::TERRAIN_MIN_X - 20.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapping_keeps_points_in_the_box() {
        let center = Vec3::new(10.0, -5.0, 40.0);
        for p in [Vec3::new(100.0, 3.0, -7.0), Vec3::new(10.0, -5.0, 40.0), Vec3::new(-60.0, 90.0, 41.0)] {
            let w = wrap(p, center, SNOW_BOX);
            assert!(((w - center).abs() - SNOW_BOX / 2.0).max_element() <= 1e-3, "{w}");
            // Moved by whole box sizes only.
            let steps = (w - p) / SNOW_BOX;
            assert!((steps - steps.round()).abs().max_element() < 1e-3);
        }
    }
}
