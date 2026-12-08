//! The static mountain: terrain mesh, light, trees, rocks and distant peaks.

use bevy::{asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology};

use super::toon::{self, ToonMaterials};
use crate::sim::{rng::Rng, terrain};

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn_world);
}

fn spawn_world(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, toon: Res<ToonMaterials>) {
    // Terrain
    commands.spawn((toon::object(meshes.add(terrain_mesh()), &toon), Name::new("Terrain")));

    // Sun. Everything is drawn unlit with baked toon shading (see `toon`), so the light only
    // matters for the few lit materials; no shadow maps, which are costly on phones.
    commands.spawn((
        DirectionalLight { illuminance: 9_000.0, color: Color::srgb(1.0, 0.97, 0.90), ..default() },
        Transform::from_translation(toon::sun()).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    let trunk = meshes.add(toon::mesh(Cylinder::new(0.18, 1.6), Color::srgb(0.35, 0.24, 0.18), Quat::IDENTITY));
    let crown = meshes.add(toon::mesh(
        Cone { radius: 1.4, height: 4.5 }.mesh().resolution(7),
        Color::srgb(0.13, 0.30, 0.27),
        Quat::IDENTITY,
    ));
    let rock = meshes.add(toon::mesh(
        Sphere::new(1.0).mesh().ico(1).unwrap(),
        Color::srgb(0.38, 0.36, 0.42),
        Quat::IDENTITY,
    ));

    let mut rng = Rng::new(2026);
    // Trees and rocks around the avalanche path, never on the debris.
    for _ in 0..260 {
        let x = rng.range(terrain::TERRAIN_MIN_X, terrain::TERRAIN_MAX_X);
        let z = rng.range(terrain::TERRAIN_MIN_Z + 20.0, terrain::TERRAIN_MAX_Z);
        if x.abs() < terrain::DEBRIS_MAX_X + 10.0 {
            continue;
        }
        let y = terrain::height(x, z);
        let scale = rng.range(0.7, 1.4);
        if rng.next_f32() < 0.8 {
            commands
                .spawn((Transform::from_xyz(x, y, z).with_scale(Vec3::splat(scale)), Visibility::default()))
                .with_children(|tree| {
                    tree.spawn((toon::object(trunk.clone(), &toon), Transform::from_xyz(0.0, 0.8, 0.0)));
                    toon::spawn_outlined(tree, crown.clone(), &toon, Transform::from_xyz(0.0, 3.6, 0.0), 0.06);
                });
        } else {
            spawn_rock(&mut commands, &rock, &toon, Transform::from_xyz(x, y, z).with_scale(Vec3::new(1.6, 0.9, 1.3) * scale));
        }
    }

    // A few rocks at the top of the avalanche path, where it released.
    for i in 0..6 {
        let x = -20.0 + i as f32 * 8.0 + rng.range(-2.0, 2.0);
        let z = -45.0 + rng.range(-4.0, 4.0);
        let t = Transform::from_xyz(x, terrain::height(x, z), z).with_scale(Vec3::new(3.0, 2.0, 2.5));
        spawn_rock(&mut commands, &rock, &toon, t);
    }

    // Distant peaks.
    for (x, z, r, h) in [
        (-160.0, -220.0, 90.0, 130.0),
        (-20.0, -260.0, 110.0, 170.0),
        (140.0, -230.0, 95.0, 140.0),
        (-260.0, 40.0, 100.0, 120.0),
        (260.0, 0.0, 110.0, 150.0),
    ] {
        let peak = toon::mesh(Cone { radius: r, height: h }.mesh().resolution(9), Color::srgb(0.88, 0.90, 0.97), Quat::IDENTITY);
        commands.spawn((
            toon::object(meshes.add(peak), &toon),
            Transform::from_xyz(x, terrain::height(0.0, -70.0) + h * 0.3, z),
        ));
    }
}

fn spawn_rock(commands: &mut Commands, rock: &Handle<Mesh>, toon: &ToonMaterials, transform: Transform) {
    commands.spawn((toon::object(rock.clone(), toon), transform)).with_children(|r| {
        r.spawn(toon::outline(rock.clone(), toon, 0.08));
    });
}

/// Grid mesh of the slope with per-vertex colours: the debris is slightly darker and bluer.
fn terrain_mesh() -> Mesh {
    let step = 1.0;
    let nx = ((terrain::TERRAIN_MAX_X - terrain::TERRAIN_MIN_X) / step) as u32 + 1;
    let nz = ((terrain::TERRAIN_MAX_Z - terrain::TERRAIN_MIN_Z) / step) as u32 + 1;
    let mut positions = Vec::with_capacity((nx * nz) as usize);
    let mut normals = Vec::with_capacity((nx * nz) as usize);
    let mut colors = Vec::with_capacity((nx * nz) as usize);
    for j in 0..nz {
        for i in 0..nx {
            let x = terrain::TERRAIN_MIN_X + i as f32 * step;
            let z = terrain::TERRAIN_MIN_Z + j as f32 * step;
            positions.push([x, terrain::height(x, z), z]);
            normals.push(terrain::normal(x, z));
            let d = terrain::debris_factor(x, z);
            let speckle = 0.03 * ((x * 3.7).sin() * (z * 2.3).cos());
            let snow = Color::linear_rgb(0.97 - 0.10 * d + speckle, 0.98 - 0.07 * d + speckle, 1.0 - 0.02 * d + speckle);
            colors.push(toon::shade(snow, Vec3::from(terrain::normal(x, z))));
        }
    }
    let mut indices = Vec::with_capacity(((nx - 1) * (nz - 1) * 6) as usize);
    for j in 0..nz - 1 {
        for i in 0..nx - 1 {
            let a = j * nx + i;
            let b = a + 1;
            let c = a + nx;
            let d = c + 1;
            // Counter-clockwise when seen from above.
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}
