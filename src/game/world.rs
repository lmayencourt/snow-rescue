//! The static mountain: terrain mesh, light, trees, rocks and distant peaks.

use bevy::{asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology};

use super::{
    rocks,
    look::{self, LookMaterials},
};
use crate::sim::{rng::Rng, terrain};

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn_world)
        // Chunks dug away in the last scenario are back for the next one.
        .add_systems(OnEnter(super::AppState::Playing), |mut chunks: Query<&mut Visibility, With<DebrisChunk>>| {
            for mut v in &mut chunks {
                *v = Visibility::Inherited;
            }
        });
}

/// Small snow chunks strewn over the debris.
const DEBRIS_CHUNKS: usize = 450;

/// One of those chunks (hidden when the rescuer digs where it lies).
#[derive(Component)]
pub struct DebrisChunk;

fn spawn_world(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, look: Res<LookMaterials>) {
    // Terrain
    commands.spawn((look::object(meshes.add(terrain_mesh()), &look), Name::new("Terrain")));

    // Sun. Everything is drawn unlit with baked lighting (see `look`), so the light only
    // matters for the few lit materials; no shadow maps, which are costly on phones.
    commands.spawn((
        DirectionalLight { illuminance: 9_000.0, color: Color::srgb(1.0, 0.97, 0.90), ..default() },
        Transform::from_translation(look::sun()).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    let trunk = meshes.add(look::mesh(Cylinder::new(0.18, 1.6), Color::srgb(0.42, 0.28, 0.2), Quat::IDENTITY));
    // A chunky fir: three tiers of branches, each with snow lying on its upper part.
    let tiers: Vec<(Handle<Mesh>, Handle<Mesh>, f32, f32)> = [(1.55, 2.1, 1.6), (1.2, 1.8, 2.75), (0.8, 1.5, 3.8)]
        .into_iter()
        .map(|(radius, height, y)| {
            let needles = look::mesh(Cone { radius, height }.mesh().resolution(7), Color::srgb(0.22, 0.50, 0.38), Quat::IDENTITY);
            let snow = look::mesh(
                Cone { radius: radius * 0.8, height: height * 0.6 }.mesh().resolution(7),
                Color::srgb(0.97, 0.98, 1.0),
                Quat::IDENTITY,
            );
            // Snow cap on the top 60 % of the tier, flatter than the needles, so it shows as snow
            // lying on the branches with green hanging out below.
            (meshes.add(needles), meshes.add(snow), y, height)
        })
        .collect();
    let mut rng = Rng::new(2026);
    // A handful of boulder shapes shared by all rocks.
    // Their shading is baked for a level ground, so they are only scaled and moved.
    let rocks: Vec<Handle<Mesh>> = (0..10)
        .map(|_| {
            let half = Vec3::new(1.0, rng.range(0.55, 0.8), rng.range(0.7, 0.95));
            let yaw = rng.range(0.0, std::f32::consts::TAU);
            let rotation = rocks::tilted(&mut rng, yaw, 0.15);
            meshes.add(rocks::lump(&mut rng, rocks::Material::Granite, half, rotation))
        })
        .collect();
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
                    tree.spawn((look::object(trunk.clone(), &look), Transform::from_xyz(0.0, 0.8, 0.0)));
                    for (needles, snow, y, height) in &tiers {
                        look::spawn(tree, needles.clone(), &look, Transform::from_xyz(0.0, *y, 0.0));
                        let cap = Transform::from_xyz(0.0, y + height * 0.2 + 0.03, 0.0).with_scale(Vec3::new(1.04, 1.0, 1.04));
                        look::spawn(tree, snow.clone(), &look, cap);
                    }
                });
        } else {
            let rock = &rocks[rng.next_u64() as usize % rocks.len()];
            // Sunk a little, as if partly buried.
            let t = Transform::from_xyz(x, y - 0.2 * scale, z).with_scale(Vec3::splat(1.5 * scale));
            spawn_rock(&mut commands, rock, &look, t);
        }
    }

    // Small chunks and balls of snow strewn over the debris, in clusters. A few shared shapes,
    // only moved and scaled (their light is baked for lying flat).
    let chunks: Vec<Handle<Mesh>> = (0..12)
        .map(|i| {
            let material = if i % 3 == 0 { rocks::Material::Slab } else { rocks::Material::Snowball };
            let half = Vec3::new(1.0, rng.range(0.6, 0.85), rng.range(0.75, 1.0));
            let yaw = rng.range(0.0, std::f32::consts::TAU);
            let rotation = rocks::tilted(&mut rng, yaw, 0.35);
            meshes.add(rocks::lump(&mut rng, material, half, rotation))
        })
        .collect();
    let mut placed = 0;
    while placed < DEBRIS_CHUNKS {
        let x = rng.range(terrain::DEBRIS_MIN_X, terrain::DEBRIS_MAX_X);
        let z = rng.range(terrain::DEBRIS_MIN_Z, terrain::DEBRIS_MAX_Z);
        // More where the noise says so, and towards the toe; none off the deposit.
        let cluster = (terrain::noise(x * 0.15 + 40.0, z * 0.15) + 0.3).max(0.0) * (0.5 + z / 200.0);
        if terrain::debris_factor(x, z) < 0.8 || rng.next_f32() > cluster {
            continue;
        }
        placed += 1;
        let size = rng.range(0.12, 0.38);
        let mesh = chunks[rng.next_u64() as usize % chunks.len()].clone();
        let at = Vec3::new(x, terrain::height(x, z) - 0.3 * size, z);
        commands.spawn((
            DebrisChunk,
            look::object(mesh, &look),
            Transform::from_translation(at).with_scale(Vec3::splat(size)),
            Visibility::default(),
        ));
    }

    // A few rocks at the top of the avalanche path, where it released.
    for i in 0..6 {
        let x = -20.0 + i as f32 * 8.0 + rng.range(-2.0, 2.0);
        let z = -45.0 + rng.range(-4.0, 4.0);
        let t = Transform::from_xyz(x, terrain::height(x, z) - 0.3, z).with_scale(Vec3::splat(rng.range(2.4, 3.2)));
        spawn_rock(&mut commands, &rocks[i % rocks.len()], &look, t);
    }

    // Distant peaks.
    for (x, z, r, h) in [
        (-160.0, -220.0, 90.0, 130.0),
        (-20.0, -260.0, 110.0, 170.0),
        (140.0, -230.0, 95.0, 140.0),
        (-260.0, 40.0, 100.0, 120.0),
        (260.0, 0.0, 110.0, 150.0),
    ] {
        let peak = look::mesh(Cone { radius: r, height: h }.mesh().resolution(9), Color::srgb(0.88, 0.90, 0.97), Quat::IDENTITY);
        commands.spawn((
            look::object(meshes.add(peak), &look),
            Transform::from_xyz(x, terrain::height(0.0, -70.0) + h * 0.3, z),
        ));
    }
}

fn spawn_rock(commands: &mut Commands, rock: &Handle<Mesh>, look: &LookMaterials, transform: Transform) {
    commands.spawn((look::object(rock.clone(), look), transform));
}

/// Colour of the snow at (x, z), before lighting. The debris is a little duller and bluer than
/// the fresh snow around, and blotchy: brighter broken chunks, duller patches of churned snow.
fn snow_color(x: f32, z: f32) -> Color {
    let d = terrain::debris_factor(x, z);
    let speckle = 0.03 * ((x * 3.7).sin() * (z * 2.3).cos());
    let fresh = Vec3::new(0.97, 0.98, 1.0) + Vec3::splat(speckle);
    let blotch = 0.06 * terrain::noise(x * 0.8 + 31.0, z * 0.8) + 0.04 * terrain::noise(x * 2.3 + 5.0, z * 2.1);
    let dull = 0.07 * terrain::noise(x * 0.22 + 20.0, z * 0.2).max(0.0);
    let debris = Vec3::new(0.88, 0.91, 0.99) + Vec3::new(blotch, blotch, blotch * 0.4) - Vec3::new(dull, dull * 0.8, dull * 0.3);
    let c = fresh.lerp(debris, d);
    Color::linear_rgb(c.x, c.y, c.z)
}

/// The slope: a 1 m grid, with a finer 0.5 m grid over the debris so its lumps show.
fn terrain_mesh() -> Mesh {
    let debris = Rect::new(terrain::DEBRIS_MIN_X, terrain::DEBRIS_MIN_Z, terrain::DEBRIS_MAX_X, terrain::DEBRIS_MAX_Z);
    let all = Rect::new(terrain::TERRAIN_MIN_X, terrain::TERRAIN_MIN_Z, terrain::TERRAIN_MAX_X, terrain::TERRAIN_MAX_Z);
    let mut mesh = Grid::default();
    mesh.add(all, 1.0, Some(debris));
    mesh.add(debris, 0.5, None);
    mesh.into_mesh()
}

/// Vertices and triangles of terrain grids.
#[derive(Default)]
struct Grid {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Grid {
    /// A grid over `area` with squares of `step`, leaving out the squares inside `hole`. The
    /// grids must line up: a finer grid filling the hole of a coarser one has its edge vertices
    /// that the coarse grid lacks put on the coarse edges, so no crack opens between them.
    fn add(&mut self, area: Rect, step: f32, hole: Option<Rect>) {
        let nx = (area.width() / step).round() as u32 + 1;
        let nz = (area.height() / step).round() as u32 + 1;
        let base = self.positions.len() as u32;
        for j in 0..nz {
            for i in 0..nx {
                let x = area.min.x + i as f32 * step;
                let z = area.min.y + j as f32 * step;
                let edge_x = (i == 0 || i == nx - 1) && j % 2 == 1;
                let edge_z = (j == 0 || j == nz - 1) && i % 2 == 1;
                let y = if hole.is_none() && edge_x {
                    (terrain::height(x, z - step) + terrain::height(x, z + step)) / 2.0
                } else if hole.is_none() && edge_z {
                    (terrain::height(x - step, z) + terrain::height(x + step, z)) / 2.0
                } else {
                    terrain::height(x, z)
                };
                let normal = terrain::normal(x, z);
                self.positions.push([x, y, z]);
                self.normals.push(normal);
                self.colors.push(look::shade(snow_color(x, z), Vec3::from(normal)));
            }
        }
        for j in 0..nz - 1 {
            for i in 0..nx - 1 {
                let center = area.min + (Vec2::new(i as f32, j as f32) + 0.5) * step;
                if hole.is_some_and(|h| h.contains(center)) {
                    continue;
                }
                let a = base + j * nx + i;
                let b = a + 1;
                let c = a + nx;
                let d = c + 1;
                // Counter-clockwise when seen from above.
                self.indices.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
    }

    fn into_mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}
