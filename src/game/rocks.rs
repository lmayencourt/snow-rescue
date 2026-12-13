//! Procedural low-poly lumps: avalanche debris blocks and snow-capped boulders.
//!
//! A lump starts as a rounded box (a superellipsoid sampled on an icosphere), gets gentle
//! bumps, then a few flat cuts that read as fracture faces, like hard slab broken in the slide
//! or granite split by frost. Every face is coloured from its world normal (snow on the faces
//! looking up, the material itself on the sides), then lit like the rest of the world (see
//! `look`).

use bevy::{asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology};

use super::look;
use crate::sim::rng::Rng;

/// What a lump is made of: sets its shape and colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    /// Hard avalanche snow: rounded by tumbling, a few clean breaks, icy blue on the sides.
    Slab,
    /// Small balls of debris snow around the blocks.
    Snowball,
    /// Granite with snow lying on top.
    Granite,
    /// A puff of low cloud: round and smooth, a little greyer underneath.
    Cloud,
}

impl Material {
    /// Superellipsoid exponent (2 = ellipsoid, higher = boxier), bump size, fracture cuts and how
    /// deep they may go (fraction of the size along the cut).
    fn shape(self) -> (f32, f32, usize, f32) {
        match self {
            Material::Slab => (5.0, 0.02, 6, 0.4),
            Material::Snowball => (2.2, 0.10, 1, 0.20),
            Material::Granite => (3.0, 0.04, 9, 0.42),
            Material::Cloud => (2.0, 0.08, 0, 0.0),
        }
    }

    /// Unshaded colour of a face with this world normal.
    fn color(self, normal: Vec3, rng: &mut Rng) -> Color {
        let up = normal.y;
        let j = rng.range(-1.0, 1.0);
        match self {
            Material::Slab => {
                if up > 0.55 {
                    // Fresh dusting on top.
                    Color::srgb(0.96 + 0.02 * j, 0.97 + 0.02 * j, 1.0)
                } else {
                    // Compacted snow: denser, so bluer, more so on the faces that look down.
                    let ice = (0.55 - up).clamp(0.0, 1.2) / 1.2;
                    Color::srgb(0.84 - 0.12 * ice + 0.03 * j, 0.89 - 0.07 * ice + 0.02 * j, 0.99)
                }
            }
            Material::Snowball => Color::srgb(0.93 + 0.03 * j, 0.95 + 0.03 * j, 1.0),
            Material::Cloud => {
                let under = (-up).clamp(0.0, 1.0);
                Color::srgb(1.0 - 0.12 * under, 1.0 - 0.09 * under, 1.0 - 0.02 * under)
            }
            Material::Granite => {
                if up > 0.62 {
                    Color::srgb(0.95 + 0.02 * j, 0.96 + 0.02 * j, 1.0)
                } else {
                    // Grey with a touch of brown, each face a bit different, like lichen and
                    // weathering on real rock.
                    let g = 0.40 + 0.06 * j;
                    Color::srgb(g + 0.03, g, g - 0.01)
                }
            }
        }
    }
}

/// A lump of half size `half`, turned by `rotation` and centred at the origin. The rotation is
/// applied to the vertices so the baked light matches the lump's place in the world: spawn it
/// without rotating its transform.
pub fn lump(rng: &mut Rng, material: Material, half: Vec3, rotation: Quat) -> Mesh {
    let (power, bumps, cuts, cut_depth) = material.shape();
    let (dirs, indices) = if matches!(material, Material::Snowball | Material::Cloud) {
        sphere_dirs()
    } else {
        cube_dirs(if half.max_element() > 0.6 { 4 } else { 2 })
    };

    // Low frequency bumps: a few sine waves in random directions.
    let waves: Vec<(Vec3, f32)> = (0..3)
        .map(|_| (random_dir(rng) * rng.range(2.0, 4.0), rng.range(0.0, std::f32::consts::TAU)))
        .collect();
    let mut points: Vec<Vec3> = dirs
        .iter()
        .map(|&d| {
            let a = d / half;
            let r = (a.x.abs().powf(power) + a.y.abs().powf(power) + a.z.abs().powf(power)).powf(-1.0 / power);
            let bump: f32 = waves.iter().map(|(k, phase)| (k.dot(d) + phase).sin()).sum::<f32>() / 3.0;
            d * r * (1.0 + bumps * bump)
        })
        .collect();

    // Fracture faces: everything beyond a plane is pressed onto it.
    for _ in 0..cuts {
        let n = random_dir(rng);
        let reach = points.iter().map(|p| p.dot(n)).fold(f32::MIN, f32::max);
        let plane = reach * (1.0 - rng.range(0.1, cut_depth));
        for p in &mut points {
            let over = p.dot(n) - plane;
            if over > 0.0 {
                *p -= n * over;
            }
        }
    }

    // Flat shaded triangles, coloured per face.
    let mut positions = Vec::with_capacity(indices.len());
    let mut normals = Vec::with_capacity(indices.len());
    let mut colors = Vec::with_capacity(indices.len());
    for tri in indices.as_chunks::<3>().0 {
        let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| rotation * points[i]);
        let cross = (b - a).cross(c - a);
        if cross.length_squared() < 1e-10 {
            continue;
        }
        let mut normal = cross.normalize();
        let (b, c) = if normal.dot(a + b + c) < 0.0 {
            // Folded by a cut: keep it facing out.
            normal = -normal;
            (c, b)
        } else {
            (b, c)
        };
        let color = look::shade(material.color(normal, rng), normal);
        for p in [a, b, c] {
            positions.push(p.to_array());
            normals.push(normal.to_array());
            colors.push(color);
        }
    }
    let count = positions.len() as u32;
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32((0..count).collect()))
}

/// Directions from the centre to the vertices of an icosphere, and its triangles.
fn sphere_dirs() -> (Vec<Vec3>, Vec<usize>) {
    let sphere = Sphere::new(1.0).mesh().ico(1).unwrap();
    let Some(bevy::mesh::VertexAttributeValues::Float32x3(dirs)) = sphere.attribute(Mesh::ATTRIBUTE_POSITION) else {
        unreachable!("an icosphere has positions")
    };
    let dirs = dirs.iter().map(|d| Vec3::from(*d)).collect();
    (dirs, sphere.indices().expect("an icosphere is indexed").iter().collect())
}

/// Directions to the vertices of a cube with each face split in `n` x `n` squares, and its
/// triangles. Unlike an icosphere, the vertices line up with the faces, edges and corners of a
/// box, so a boxy lump keeps flat sides and crisp, slightly rounded edges.
fn cube_dirs(n: usize) -> (Vec<Vec3>, Vec<usize>) {
    let mut dirs = Vec::new();
    let mut indices = Vec::new();
    for axis in 0..3 {
        for sign in [-1.0f32, 1.0] {
            let base = dirs.len();
            for j in 0..=n {
                for i in 0..=n {
                    let u = i as f32 / n as f32 * 2.0 - 1.0;
                    let v = j as f32 / n as f32 * 2.0 - 1.0;
                    let mut p = [0.0; 3];
                    p[axis] = sign;
                    p[(axis + 1) % 3] = u;
                    p[(axis + 2) % 3] = v;
                    dirs.push(Vec3::from(p).normalize());
                }
            }
            // Winding does not matter: `lump` turns every triangle outwards.
            for j in 0..n {
                for i in 0..n {
                    let a = base + j * (n + 1) + i;
                    let (b, c, d) = (a + 1, a + n + 1, a + n + 2);
                    indices.extend_from_slice(&[a, b, d, a, d, c]);
                }
            }
        }
    }
    (dirs, indices)
}

/// A random orientation, tilted at most `tilt` radians from upright.
pub fn tilted(rng: &mut Rng, yaw: f32, tilt: f32) -> Quat {
    Quat::from_rotation_y(yaw) * Quat::from_rotation_x(rng.range(-tilt, tilt)) * Quat::from_rotation_z(rng.range(-tilt, tilt))
}

fn random_dir(rng: &mut Rng) -> Vec3 {
    loop {
        let v = Vec3::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0));
        let l = v.length_squared();
        if l > 0.01 && l <= 1.0 {
            return v / l.sqrt();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lumps_fit_their_size_and_face_outwards() {
        let mut rng = Rng::new(7);
        for material in [Material::Slab, Material::Snowball, Material::Granite, Material::Cloud] {
            let half = Vec3::new(2.0, 0.8, 1.2);
            let mesh = lump(&mut rng, material, half, Quat::IDENTITY);
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
                panic!()
            };
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(nor)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) else {
                panic!()
            };
            assert!(pos.len() > 100);
            for (p, n) in pos.iter().zip(nor) {
                let p = Vec3::from(*p);
                // Bumps may push a little past the box, never far.
                assert!((p.abs() / half).max_element() < 1.15, "{material:?} {p}");
                assert!(Vec3::from(*n).is_normalized());
            }
            // Triangles face away from the centre.
            for (tri, n) in pos.as_chunks::<3>().0.iter().zip(nor.as_chunks::<3>().0) {
                let centre = tri.iter().map(|p| Vec3::from(*p)).sum::<Vec3>();
                assert!(Vec3::from(n[0]).dot(centre) >= 0.0);
            }
        }
    }
}
