//! Shapes of the figures' body parts (the rescuer, and the buried friend in other clothes): rounded, tapered low-poly forms instead of boxes.
//!
//! Each part is a *loft*: a stack of horizontal oval rings joined into a closed surface, so a
//! jacket can widen at the chest and narrow to a collar, a leg taper to the ankle, a boot reach
//! forward to the toe. Each ring also gives the colour of the band above or below it (a hem, a
//! cuff, a stripe), and the mesh comes out flat shaded with its light baked in, like every
//! other object (see `look`).
//!
//! Parts are built in the frame of the joint that carries them (see `player`): the torso and
//! head in the torso's, a leg segment hanging down -y from its hip or knee, and so on.

use bevy::{asset::RenderAssetUsages, mesh::VertexAttributeValues, prelude::*, render::render_resource::PrimitiveTopology};

use super::look;

/// One ring of a loft: height, centre (x, z), half widths (x, z), and the colour of the band
/// from this ring to the next one.
#[derive(Clone, Copy, Debug)]
pub struct Ring {
    pub y: f32,
    pub at: Vec2,
    pub half: Vec2,
    pub color: Color,
}

/// A ring centred on the axis.
pub const fn ring(y: f32, hx: f32, hz: f32, color: Color) -> Ring {
    Ring { y, at: Vec2::ZERO, half: Vec2::new(hx, hz), color }
}

/// A ring off the axis, centred at (x, z).
pub const fn ring_at(y: f32, x: f32, z: f32, hx: f32, hz: f32, color: Color) -> Ring {
    Ring { y, at: Vec2::new(x, z), half: Vec2::new(hx, hz), color }
}

/// Rings of an ellipsoid with centre `center` and half sizes `radii`: `n` bands from bottom to
/// top, the poles closed by small caps.
pub fn ellipsoid(center: Vec3, radii: Vec3, n: usize, color: Color) -> Vec<Ring> {
    (0..=n)
        .map(|i| {
            // From just above the bottom pole to just below the top one.
            let a = std::f32::consts::PI * (0.04 + 0.92 * i as f32 / n as f32);
            let (s, c) = a.sin_cos();
            ring_at(center.y - radii.y * c, center.x, center.z, radii.x * s, radii.z * s, color)
        })
        .collect()
}

/// Closed, flat-shaded mesh through `rings` (in order along y, up or down), with `segments`
/// facets round, in the plain colours of the rings (light them with `bake`). The ends are
/// capped.
pub fn loft_base(rings: &[Ring], segments: usize) -> Mesh {
    let point = |r: &Ring, k: usize| {
        // Start half a facet off the front, so a flat facet faces forward rather than an edge.
        let a = std::f32::consts::TAU * (k as f32 + 0.5) / segments as f32;
        Vec3::new(r.at.x + r.half.x * a.sin(), r.y, r.at.y - r.half.y * a.cos())
    };
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();
    // Adds a triangle, wound so that it faces away from `inside`.
    let mut triangle = |mut t: [Vec3; 3], inside: Vec3, color: Color| {
        let mut n = (t[1] - t[0]).cross(t[2] - t[0]);
        if n.length_squared() < 1e-12 {
            return;
        }
        if n.dot((t[0] + t[1] + t[2]) / 3.0 - inside) < 0.0 {
            t.swap(1, 2);
            n = -n;
        }
        let n = n.normalize();
        let plain = color.to_linear().to_f32_array();
        for p in t {
            positions.push(p.to_array());
            normals.push(n.to_array());
            colors.push(plain);
        }
    };

    for pair in rings.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let color = if b.y > a.y { a.color } else { b.color };
        let mid = Vec3::new((a.at.x + b.at.x) / 2.0, (a.y + b.y) / 2.0, (a.at.y + b.at.y) / 2.0);
        for k in 0..segments {
            let (a0, a1, b0, b1) = (point(a, k), point(a, k + 1), point(b, k), point(b, k + 1));
            // The facet's own axis point, at its height, so the outward test holds on tapers.
            triangle([a0, a1, b0], mid, color);
            triangle([a1, b1, b0], mid, color);
        }
    }
    // Caps: fans from the ring centre, facing away from the neighbouring ring.
    for (end, next) in [(&rings[0], &rings[1]), (&rings[rings.len() - 1], &rings[rings.len() - 2])] {
        let c = Vec3::new(end.at.x, end.y, end.at.y);
        let inside = c + Vec3::Y * (next.y - end.y).signum() * 0.01;
        let color = if next.y > end.y { end.color } else { next.color };
        for k in 0..segments {
            triangle([c, point(end, k), point(end, k + 1)], inside, color);
        }
    }

    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

/// Lights a mesh in plain colours (from `loft_base` or `unlit_parts`) with `look::shade`, as
/// it will be seen turned by `rotation`.
pub fn bake(mesh: &mut Mesh, rotation: Quat) {
    let (Some(VertexAttributeValues::Float32x3(normals)), Some(VertexAttributeValues::Float32x4(colors))) =
        (mesh.attribute(Mesh::ATTRIBUTE_NORMAL), mesh.attribute(Mesh::ATTRIBUTE_COLOR))
    else {
        return;
    };
    let lit: Vec<[f32; 4]> = normals
        .iter()
        .zip(colors)
        .map(|(n, c)| look::shade(Color::LinearRgba(LinearRgba::from_f32_array(*c)), rotation * Vec3::from(*n)))
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, lit);
}

/// The colours of a figure's clothes.
pub struct Clothes {
    pub jacket: Color,
    pub jacket_dark: Color,
    pub stripe: Color,
    pub pants: Color,
    pub beanie: Color,
    pub beanie_band: Color,
    pub pack: Color,
    pub pack_lid: Color,
}

/// The rescuer: blue jacket, red beanie, orange pack.
pub const RESCUER: Clothes = Clothes {
    jacket: Color::srgb(0.15, 0.45, 0.78),
    jacket_dark: Color::srgb(0.09, 0.27, 0.5),
    stripe: Color::srgb(0.95, 0.96, 1.0),
    pants: Color::srgb(0.17, 0.19, 0.29),
    beanie: Color::srgb(0.86, 0.2, 0.2),
    beanie_band: Color::srgb(0.62, 0.12, 0.14),
    pack: Color::srgb(0.95, 0.55, 0.1),
    pack_lid: Color::srgb(0.78, 0.38, 0.06),
};

/// The buried friend: red jacket, grey trousers, teal beanie, green pack, easy to tell apart
/// from the rescuer and from the snow.
pub const VICTIM: Clothes = Clothes {
    jacket: Color::srgb(0.84, 0.16, 0.2),
    jacket_dark: Color::srgb(0.52, 0.08, 0.12),
    stripe: Color::srgb(0.98, 0.85, 0.2),
    pants: Color::srgb(0.24, 0.24, 0.27),
    beanie: Color::srgb(0.18, 0.62, 0.6),
    beanie_band: Color::srgb(0.1, 0.42, 0.42),
    pack: Color::srgb(0.3, 0.55, 0.25),
    pack_lid: Color::srgb(0.2, 0.4, 0.17),
};

/// Colours shared by every figure.
const BOOT: Color = Color::srgb(0.36, 0.22, 0.13);
const SOLE: Color = Color::srgb(0.12, 0.11, 0.12);
const SKIN: Color = Color::srgb(0.95, 0.78, 0.66);
const WHITE: Color = Color::srgb(0.97, 0.97, 1.0);
const LENS: Color = Color::srgb(0.98, 0.72, 0.2);
const GLOVE: Color = Color::srgb(0.16, 0.16, 0.2);

/// Meshes of the figure's parts, each in the frame of its joint.
pub struct Parts {
    /// Pelvis frame.
    pub hips: Mesh,
    /// Hip frame, hanging down to the knee; knee frame, down to the ankle and the boot.
    pub thigh: Mesh,
    pub shin: Mesh,
    pub boot: Mesh,
    /// Torso frame: jacket, head, beanie with its bobble and goggles, backpack.
    pub torso: Mesh,
    pub head: Mesh,
    pub beanie: Mesh,
    pub bobble: Mesh,
    pub goggles: Mesh,
    pub pack: Mesh,
    /// Shoulder frame, down to the elbow; elbow frame, down to the hand.
    pub upper_arm: Mesh,
    pub forearm: Mesh,
    pub mitten: Mesh,
    /// Round caps centred on the shoulder, elbow and knee joints, so the limbs stay joined to
    /// the body and to each other however they turn.
    pub shoulder: Mesh,
    pub elbow: Mesh,
    pub knee: Mesh,
}

impl Parts {
    /// Applies `f` to every part.
    pub fn map(self, mut f: impl FnMut(Mesh) -> Mesh) -> Parts {
        Parts {
            hips: f(self.hips),
            thigh: f(self.thigh),
            shin: f(self.shin),
            boot: f(self.boot),
            torso: f(self.torso),
            head: f(self.head),
            beanie: f(self.beanie),
            bobble: f(self.bobble),
            goggles: f(self.goggles),
            pack: f(self.pack),
            upper_arm: f(self.upper_arm),
            forearm: f(self.forearm),
            mitten: f(self.mitten),
            shoulder: f(self.shoulder),
            elbow: f(self.elbow),
            knee: f(self.knee),
        }
    }
}

/// Builds the parts. `leg` and `arm` are the lengths of a leg and an arm segment.
/// Builds the rescuer's parts, lit. `leg` and `arm` are the lengths of a leg and an arm segment.
pub fn parts(leg: f32, arm: f32) -> Parts {
    unlit_parts(leg, arm, &RESCUER).map(|mut mesh| {
        bake(&mut mesh, Quat::IDENTITY);
        mesh
    })
}

/// The parts in these clothes, with their plain colours (not lit yet: see `bake`), to be posed
/// first and lit in their final place.
pub fn unlit_parts(leg: f32, arm: f32, c: &Clothes) -> Parts {
    let l = leg;
    let a = arm;
    Parts {
        hips: loft_base(&[ring(0.08, 0.15, 0.11, c.pants), ring(-0.05, 0.155, 0.112, c.pants), ring(-0.12, 0.125, 0.1, c.pants)], 10),
        thigh: loft_base(
            &[
                ring(0.05, 0.085, 0.09, c.pants),
                ring(-0.2 * l, 0.09, 0.095, c.pants),
                ring(-0.75 * l, 0.07, 0.075, c.pants),
                ring(-1.07 * l, 0.062, 0.066, c.pants),
            ],
            9,
        ),
        shin: loft_base(
            &[
                ring(0.03, 0.066, 0.07, c.pants),
                ring_at(-0.3 * l, 0.0, 0.008, 0.066, 0.074, c.pants),
                ring(-0.7 * l, 0.06, 0.062, c.pants),
                ring(-0.78 * l, 0.064, 0.066, c.pants),
            ],
            9,
        ),
        // A chunky mountain boot: the cuff round the ankle, the toe reaching forward (-z),
        // a dark sole. Its bottom is on the snow, 0.05 m below the end of the shin.
        boot: loft_base(
            &[
                ring(-l + 0.12, 0.068, 0.072, SOLE),
                ring(-l + 0.1, 0.072, 0.077, BOOT),
                ring_at(-l + 0.03, 0.0, -0.03, 0.075, 0.11, BOOT),
                ring_at(-l - 0.02, 0.0, -0.05, 0.077, 0.148, SOLE),
                ring_at(-l - 0.05, 0.0, -0.05, 0.075, 0.145, SOLE),
            ],
            10,
        ),
        // Jacket: a dark hem, narrower at the waist, broad chest with a white stripe, sloping
        // shoulders and a high collar.
        torso: loft_base(
            &[
                ring(-0.15, 0.172, 0.128, c.jacket_dark),
                ring(-0.11, 0.17, 0.126, c.jacket),
                ring(0.08, 0.158, 0.116, c.jacket),
                ring(0.3, 0.19, 0.128, c.stripe),
                ring(0.34, 0.195, 0.128, c.jacket),
                ring(0.45, 0.2, 0.122, c.jacket),
                ring(0.53, 0.155, 0.1, c.jacket_dark),
                ring(0.58, 0.085, 0.08, c.jacket_dark),
                ring(0.64, 0.076, 0.072, c.jacket_dark),
            ],
            12,
        ),
        head: loft_base(&ellipsoid(Vec3::new(0.0, 0.72, 0.0), Vec3::new(0.122, 0.135, 0.128), 6, SKIN), 10),
        // Beanie pulled down to the ears, with a folded band.
        beanie: loft_base(
            &[
                ring_at(0.715, 0.0, 0.006, 0.136, 0.14, c.beanie_band),
                ring_at(0.76, 0.0, 0.006, 0.139, 0.142, c.beanie),
                ring_at(0.765, 0.0, 0.006, 0.13, 0.133, c.beanie),
                ring_at(0.81, 0.0, 0.008, 0.122, 0.125, c.beanie),
                ring_at(0.85, 0.0, 0.01, 0.092, 0.095, c.beanie),
                ring_at(0.875, 0.0, 0.012, 0.045, 0.047, c.beanie),
            ],
            10,
        ),
        bobble: loft_base(&ellipsoid(Vec3::new(0.0, 0.9, 0.012), Vec3::splat(0.042), 4, WHITE), 7),
        // Ski goggles pushed up on the beanie's band, over the forehead.
        goggles: loft_base(&ellipsoid(Vec3::new(0.0, 0.738, -0.125), Vec3::new(0.088, 0.03, 0.028), 3, LENS), 10),
        // A rounded pack on the back (+z), with its lid.
        pack: loft_base(
            &[
                ring_at(0.04, 0.0, 0.2, 0.135, 0.07, c.pack),
                ring_at(0.08, 0.0, 0.215, 0.155, 0.095, c.pack),
                ring_at(0.42, 0.0, 0.215, 0.16, 0.1, c.pack),
                ring_at(0.47, 0.0, 0.215, 0.158, 0.1, c.pack_lid),
                ring_at(0.53, 0.0, 0.205, 0.14, 0.088, c.pack_lid),
                ring_at(0.565, 0.0, 0.19, 0.085, 0.05, c.pack_lid),
            ],
            10,
        ),
        upper_arm: loft_base(
            &[
                ring(0.05, 0.06, 0.06, c.jacket),
                ring(-0.02, 0.072, 0.072, c.jacket),
                ring(-0.65 * a, 0.06, 0.06, c.jacket),
                ring(-1.03 * a, 0.054, 0.054, c.jacket),
            ],
            8,
        ),
        // Forearm ending in a dark cuff.
        forearm: loft_base(
            &[
                ring(0.02, 0.056, 0.056, c.jacket),
                ring(-0.55 * a, 0.05, 0.048, c.jacket),
                ring(-0.72 * a, 0.054, 0.054, c.jacket_dark),
                ring(-0.8 * a, 0.052, 0.052, c.jacket_dark),
            ],
            8,
        ),
        shoulder: loft_base(&ellipsoid(Vec3::ZERO, Vec3::new(0.085, 0.08, 0.085), 5, c.jacket), 9),
        elbow: loft_base(&ellipsoid(Vec3::ZERO, Vec3::splat(0.058), 4, c.jacket), 8),
        knee: loft_base(&ellipsoid(Vec3::ZERO, Vec3::splat(0.068), 4, c.pants), 8),
        // A mitten round the hand at the end of the forearm.
        mitten: loft_base(
            &[
                ring(-a + 0.06, 0.042, 0.04, GLOVE),
                ring_at(-a + 0.02, 0.0, -0.005, 0.055, 0.042, GLOVE),
                ring_at(-a - 0.02, 0.0, -0.005, 0.05, 0.038, GLOVE),
                ring(-a - 0.05, 0.032, 0.026, GLOVE),
                ring(-a - 0.06, 0.012, 0.01, GLOVE),
            ],
            8,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    fn attribute(mesh: &Mesh, id: bevy::mesh::MeshVertexAttribute) -> &Vec<[f32; 3]> {
        match mesh.attribute(id) {
            Some(VertexAttributeValues::Float32x3(v)) => v,
            _ => panic!("missing attribute"),
        }
    }

    #[test]
    fn lofts_are_closed_and_face_outwards() {
        let p = parts(0.4, 0.3);
        for (name, mesh) in [
            ("torso", &p.torso),
            ("boot", &p.boot),
            ("head", &p.head),
            ("beanie", &p.beanie),
            ("pack", &p.pack),
            ("thigh", &p.thigh),
            ("mitten", &p.mitten),
        ] {
            let pos = attribute(mesh, Mesh::ATTRIBUTE_POSITION);
            let nor = attribute(mesh, Mesh::ATTRIBUTE_NORMAL);
            assert_eq!(pos.len() % 3, 0);
            let points: Vec<Vec3> = pos.iter().map(|p| Vec3::from(*p)).collect();
            let center = points.iter().sum::<Vec3>() / points.len() as f32;
            // Facets face away from the middle of the part (all parts are roughly convex),
            // and the surface is closed: the flux of the normals through it adds up to zero.
            let mut flux = Vec3::ZERO;
            for (tri, n) in points.chunks(3).zip(nor.chunks(3)) {
                let n = Vec3::from(n[0]);
                assert!(n.is_normalized(), "{name}");
                let area = (tri[1] - tri[0]).cross(tri[2] - tri[0]).length() / 2.0;
                flux += n * area;
                let mid = (tri[0] + tri[1] + tri[2]) / 3.0;
                assert!(n.dot(mid - center) > -0.02, "{name}: facet at {mid} faces in");
            }
            assert!(flux.length() < 1e-3, "{name}: open surface, flux {flux}");
        }
    }

    #[test]
    fn boots_reach_the_ground_and_the_toes_point_forward() {
        let leg = 0.4;
        let pos = attribute(&parts(leg, 0.3).boot, Mesh::ATTRIBUTE_POSITION).clone();
        let lowest = pos.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        // The snow is 0.05 m below the end of the shin when standing (`player`).
        assert!((lowest - (-leg - 0.05)).abs() < 1e-4);
        let front = pos.iter().map(|p| p[2]).fold(f32::MAX, f32::min);
        let back = pos.iter().map(|p| p[2]).fold(f32::MIN, f32::max);
        assert!(-front > 1.5 * back, "toe {front}, heel {back}");
    }
}
