//! Marks on the snow: the rescuer's soft shadow, the footprints they leave, and ski tracks that
//! tell the story (the rescuer's coming down to where they stopped, the friend's running into
//! the avalanche path, where they end).
//!
//! All are flat meshes lying just above the surface, coloured by vertex colours (with alpha) and
//! drawn with one translucent unlit material.

use std::collections::VecDeque;

use bevy::{asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology};

use super::{AppState, look::{self, LookMaterials}, player::Player, rescue::Rescue};
use crate::sim::terrain;

/// Height of the marks above the analytic surface, so the terrain mesh (a 1 m grid) never
/// covers them.
const LIFT: f32 = 0.05;
/// Distance walked between two footprints, metres.
const STEP: f32 = 0.45;
/// Footprints kept; the oldest go first.
const MAX_PRINTS: usize = 260;

/// Colours (linear RGBA): shadow, a print pressed in the snow, a ski track.
const SHADOW: [f32; 4] = [0.10, 0.14, 0.38, 0.38];
const PRINT: [f32; 4] = [0.40, 0.52, 0.86, 0.45];
const TRACK: [f32; 4] = [0.45, 0.56, 0.88, 0.5];

#[derive(Component)]
struct Shadow;

#[derive(Resource)]
struct TraceAssets {
    material: Handle<StandardMaterial>,
    print: Handle<Mesh>,
}

#[derive(Default)]
struct Walk {
    last: Option<Vec3>,
    walked: f32,
    left: bool,
    prints: VecDeque<Entity>,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, load)
        .add_systems(OnEnter(AppState::Playing), spawn_marks.after(super::rescue::setup))
        // After the figure is animated (`Update`), before transforms are propagated.
        .add_systems(
            PostUpdate,
            follow_feet.before(TransformSystems::Propagate).run_if(in_state(AppState::Playing)),
        );
}

fn load(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    // A boot print: an oval, solid in the middle and soft at the rim.
    let print = meshes.add(disc(Vec2::new(0.07, 0.14), PRINT, 0.4));
    commands.insert_resource(TraceAssets { material, print });
}

/// A flat oval of half sizes `half` (x, z) in the ground plane, `color` in the middle fading to
/// `rim` times its alpha at the edge.
fn disc(half: Vec2, color: [f32; 4], rim: f32) -> Mesh {
    let n = 12;
    let mut positions = vec![[0.0, 0.0, 0.0]];
    let mut colors = vec![color];
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        positions.push([a.cos() * half.x, 0.0, a.sin() * half.y]);
        colors.push([color[0], color[1], color[2], color[3] * rim]);
    }
    let mut indices = Vec::new();
    for i in 0..n {
        // Counter-clockwise seen from above.
        indices.extend_from_slice(&[0, 1 + (i + 1) % n, 1 + i]);
    }
    flat_mesh(positions, colors, indices)
}

fn flat_mesh(positions: Vec<[f32; 3]>, colors: Vec<[f32; 4]>, indices: Vec<u32>) -> Mesh {
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

/// Lying on the snow at (x, z): position just above it, turned to `yaw` and tilted to the slope.
fn on_snow(p: Vec2, yaw: f32) -> Transform {
    let normal = Vec3::from(terrain::normal(p.x, p.y));
    let tilt = Quat::from_rotation_arc(Vec3::Y, normal);
    Transform::from_xyz(p.x, terrain::height(p.x, p.y) + LIFT, p.y).with_rotation(tilt * Quat::from_rotation_y(yaw))
}

fn spawn_marks(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    assets: Res<TraceAssets>,
    look: Res<LookMaterials>,
    rescue: Res<Rescue>,
) {
    commands.spawn((
        Shadow,
        Mesh3d(meshes.add(disc(Vec2::new(0.42, 0.36), SHADOW, 0.0))),
        MeshMaterial3d(assets.material.clone()),
        Transform::default(),
        DespawnOnExit(AppState::Playing),
    ));

    // The group skied down together from the top of the slope; the rescuer stopped above the
    // debris, the friend's tracks run into the avalanche path and are lost there.
    let start = rescue.scenario.start;
    let top = Vec2::new(start.x * 0.5 + 12.0, terrain::TERRAIN_MIN_Z + 6.0);
    let lost = Vec2::new(rescue.scenario.body.center.x.clamp(-20.0, 20.0), terrain::DEBRIS_MIN_Z + 1.0);
    // The rescuer's track ends where they took their skis off, next to the start.
    let skis = start + SKIS_FROM_START;
    for (end, turns, phase) in [(skis, 5.0, 0.0), (lost, 6.0, 1.3)] {
        commands.spawn((
            Mesh3d(meshes.add(ski_track(top, end, turns, phase))),
            MeshMaterial3d(assets.material.clone()),
            DespawnOnExit(AppState::Playing),
        ));
    }
    spawn_skis(&mut commands, &mut meshes, &look, skis);
}

/// Where the rescuer left their skis, from the start: a little uphill and to the side, at the
/// end of their tracks.
const SKIS_FROM_START: Vec2 = Vec2::new(1.1, -0.9);

/// The rescuer's skis and poles, taken off and planted upright in the snow, as you do before
/// a search: tails in the snow, the two skis leaning together, the poles beside them.
fn spawn_skis(commands: &mut Commands, meshes: &mut Assets<Mesh>, look: &LookMaterials, at: Vec2) {
    let ground = terrain::height(at.x, at.y);
    let mut part = |shape: Mesh, color: Color, rotation: Quat, position: Vec3| {
        commands.spawn((
            look::figure(meshes.add(look::mesh(shape, color, rotation)), look),
            Transform::from_translation(position).with_rotation(rotation),
            DespawnOnExit(AppState::Playing),
        ));
    };
    let topsheet = Color::srgb(0.95, 0.85, 0.15);
    let base = Color::srgb(0.12, 0.12, 0.16);
    let binding = Color::srgb(0.2, 0.2, 0.25);
    // Planted about 0.3 m deep, leaning back a little and against each other.
    for side in [-1.0_f32, 1.0] {
        let rotation = Quat::from_rotation_z(-0.07 * side) * Quat::from_rotation_x(0.12);
        let foot = Vec3::new(at.x + 0.07 * side, ground - 0.3, at.y);
        let up = rotation * Vec3::Y;
        // The ski (1.7 m), its yellow top sheet facing the slope below, and its binding.
        part(Cuboid::new(0.085, 1.7, 0.03).into(), topsheet, rotation, foot + up * 0.85);
        part(Cuboid::new(0.087, 1.7, 0.008).into(), base, rotation, foot + up * 0.85 + rotation * Vec3::new(0.0, 0.0, -0.018));
        part(Cuboid::new(0.09, 0.3, 0.06).into(), binding, rotation, foot + up * 0.95 + rotation * Vec3::new(0.0, 0.0, 0.03));
    }
    // Poles, planted beside the skis, with their baskets and grips.
    for (dx, lean) in [(0.32_f32, 0.1_f32), (0.42, -0.06)] {
        let rotation = Quat::from_rotation_z(lean) * Quat::from_rotation_x(-0.05);
        let foot = Vec3::new(at.x + dx, ground - 0.15, at.y + 0.1);
        let up = rotation * Vec3::Y;
        part(Cylinder::new(0.011, 1.25).into(), Color::srgb(0.75, 0.77, 0.82), rotation, foot + up * 0.625);
        part(Cylinder::new(0.05, 0.012).mesh().resolution(8).into(), base, rotation, foot + up * 0.22);
        part(Cylinder::new(0.022, 0.14).into(), base, rotation, foot + up * 1.2);
    }
}

/// Two parallel ski grooves from `from` to `to`, curving in `turns` linked turns.
fn ski_track(from: Vec2, to: Vec2, turns: f32, phase: f32) -> Mesh {
    let along = to - from;
    let side = along.perp().normalize();
    let samples = (along.length() / 0.4) as usize;
    let point = |s: f32| {
        // Wide turns at the top, tighter as the skier slows down, straight at the end.
        let swing = (s * turns * std::f32::consts::PI + phase).sin() * 3.2 * (1.0 - s).powf(0.7);
        from + along * s + side * swing
    };
    let (mut positions, mut colors, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for groove in [-0.09, 0.09] {
        for i in 0..samples {
            let (s0, s1) = (i as f32 / samples as f32, (i + 1) as f32 / samples as f32);
            let (a, b) = (point(s0), point(s1));
            let across = (b - a).perp().normalize_or_zero();
            let base = positions.len() as u32;
            for p in [a + across * (groove - 0.03), a + across * (groove + 0.03), b + across * (groove - 0.03), b + across * (groove + 0.03)] {
                positions.push([p.x, terrain::height(p.x, p.y) + LIFT, p.y]);
                // Fading in at the very top, out where the tracks end.
                let s = if p.distance(from) < p.distance(to) { s0 } else { s1 };
                let fade = (s / 0.05).min(1.0) * ((1.0 - s) / 0.03).min(1.0);
                colors.push([TRACK[0], TRACK[1], TRACK[2], TRACK[3] * fade]);
            }
            // Counter-clockwise seen from above, like every mark, or they would be culled.
            indices.extend_from_slice(&[base, base + 1, base + 2, base + 1, base + 3, base + 2]);
        }
    }
    flat_mesh(positions, colors, indices)
}

fn follow_feet(
    mut commands: Commands,
    mut walk: Local<Walk>,
    assets: Res<TraceAssets>,
    player: Single<&Player>,
    mut shadow: Single<&mut Transform, With<Shadow>>,
) {
    let feet = player.feet;
    let ground = Vec2::new(feet.x, feet.z);
    **shadow = on_snow(ground, 0.0);

    // A new scenario starts a new trail.
    let last = walk.last.filter(|l| l.distance(feet) < 3.0);
    walk.last = Some(feet);
    let Some(last) = last else {
        walk.walked = 0.0;
        walk.prints.retain(|e| commands.get_entity(*e).is_ok());
        return;
    };
    let moved = Vec2::new(feet.x - last.x, feet.z - last.z);
    walk.walked += moved.length();
    if walk.walked < STEP || moved.length() < 1e-4 {
        return;
    }
    walk.walked = 0.0;
    walk.left = !walk.left;
    let dir = moved.normalize();
    let side = if walk.left { -0.11 } else { 0.11 };
    let at = ground + dir.perp() * side;
    let print = commands
        .spawn((
            Mesh3d(assets.print.clone()),
            MeshMaterial3d(assets.material.clone()),
            on_snow(at, dir.x.atan2(dir.y)),
            DespawnOnExit(AppState::Playing),
        ))
        .id();
    walk.prints.push_back(print);
    while walk.prints.len() > MAX_PRINTS {
        if let Some(old) = walk.prints.pop_front()
            && let Ok(mut e) = commands.get_entity(old)
        {
            e.despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ski_track_runs_from_start_to_end() {
        let (from, to) = (Vec2::new(10.0, -60.0), Vec2::new(-2.0, -3.0));
        let mesh = ski_track(from, to, 5.0, 0.0);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!()
        };
        let ground = |p: &[f32; 3]| Vec2::new(p[0], p[2]);
        assert!(pos.iter().any(|p| ground(p).distance(from) < 0.2));
        assert!(pos.iter().any(|p| ground(p).distance(to) < 0.2));
        // On the snow, just above it.
        for p in pos {
            assert!((p[1] - terrain::height(p[0], p[2]) - LIFT).abs() < 1e-4);
        }
        assert_faces_up(&mesh);
    }

    /// Every triangle faces up (counter-clockwise seen from above), so none is culled.
    fn assert_faces_up(mesh: &Mesh) {
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!()
        };
        let indices: Vec<usize> = mesh.indices().unwrap().iter().collect();
        for tri in indices.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|i| Vec3::from(pos[i]));
            let n = (b - a).cross(c - a);
            assert!(n.y > 0.0 || n.length() < 1e-9, "triangle faces down: {n}");
        }
    }

    #[test]
    fn marks_face_up() {
        assert_faces_up(&disc(Vec2::new(0.4, 0.3), SHADOW, 0.0));
    }
}
