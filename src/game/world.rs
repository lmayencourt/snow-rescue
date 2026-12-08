//! The static mountain: terrain mesh, light, trees, rocks and distant peaks.

use bevy::{asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology};

use crate::sim::{rng::Rng, terrain};

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn_world);
}

fn spawn_world(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Terrain
    commands.spawn((
        Mesh3d(meshes.add(terrain_mesh())),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.95,
            reflectance: 0.2,
            ..default()
        })),
        Name::new("Terrain"),
    ));

    // Sun, low and from the side so the debris bumps cast readable shadows.
    commands.spawn((
        DirectionalLight {
            illuminance: 9_000.0,
            color: Color::srgb(1.0, 0.97, 0.90),
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(60.0, 50.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    let trunk = meshes.add(Cylinder::new(0.18, 1.6));
    let crown = meshes.add(Cone { radius: 1.4, height: 4.5 });
    let trunk_mat = materials.add(Color::srgb(0.35, 0.24, 0.18));
    let crown_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.13, 0.30, 0.27),
        perceptual_roughness: 1.0,
        ..default()
    });
    let rock = meshes.add(Sphere::new(1.0).mesh().ico(1).unwrap());
    let rock_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.38, 0.36, 0.42),
        perceptual_roughness: 1.0,
        ..default()
    });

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
                    tree.spawn((Mesh3d(trunk.clone()), MeshMaterial3d(trunk_mat.clone()), Transform::from_xyz(0.0, 0.8, 0.0)));
                    tree.spawn((Mesh3d(crown.clone()), MeshMaterial3d(crown_mat.clone()), Transform::from_xyz(0.0, 3.6, 0.0)));
                });
        } else {
            commands.spawn((
                Mesh3d(rock.clone()),
                MeshMaterial3d(rock_mat.clone()),
                Transform::from_xyz(x, y, z).with_scale(Vec3::new(1.6, 0.9, 1.3) * scale),
            ));
        }
    }

    // A few rocks at the top of the avalanche path, where it released.
    for i in 0..6 {
        let x = -20.0 + i as f32 * 8.0 + rng.range(-2.0, 2.0);
        let z = -45.0 + rng.range(-4.0, 4.0);
        commands.spawn((
            Mesh3d(rock.clone()),
            MeshMaterial3d(rock_mat.clone()),
            Transform::from_xyz(x, terrain::height(x, z), z).with_scale(Vec3::new(3.0, 2.0, 2.5)),
        ));
    }

    // Distant peaks.
    let peak_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.88, 0.90, 0.97),
        perceptual_roughness: 1.0,
        ..default()
    });
    for (x, z, r, h) in [
        (-160.0, -220.0, 90.0, 130.0),
        (-20.0, -260.0, 110.0, 170.0),
        (140.0, -230.0, 95.0, 140.0),
        (-260.0, 40.0, 100.0, 120.0),
        (260.0, 0.0, 110.0, 150.0),
    ] {
        commands.spawn((
            Mesh3d(meshes.add(Cone { radius: r, height: h })),
            MeshMaterial3d(peak_mat.clone()),
            Transform::from_xyz(x, terrain::height(0.0, -70.0) + h * 0.3, z),
        ));
    }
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
            let c = [
                0.97 - 0.10 * d + speckle,
                0.98 - 0.07 * d + speckle,
                1.0 - 0.02 * d + speckle,
                1.0,
            ];
            colors.push(c);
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
