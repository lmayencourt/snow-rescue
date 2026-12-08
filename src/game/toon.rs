//! Toon look (design doc §7) without custom shaders.
//!
//! * Cel lighting is baked into the vertex colours of flat-shaded meshes, which are drawn unlit:
//!   three bands (lit, half shade, shade) from a fixed sun direction.
//! * Shade is tinted blue–violet instead of grey, so white snow stays readable.
//! * Convex objects get an ink outline with an inverted hull: a slightly larger copy of the mesh,
//!   drawn in ink with its front faces culled.
//!
//! This costs nothing at run time and behaves the same on WebGL2 and on weak phones. Limitation:
//! the shading is baked in each mesh's local space, so a rotating object (the player) carries its
//! light with it, and objects cast no shadows.

use bevy::{mesh::VertexAttributeValues, prelude::*, render::render_resource::Face};

/// Direction towards the sun: low and from the side, so the debris bumps read well.
pub fn sun() -> Vec3 {
    Vec3::new(0.6, 0.55, 0.25).normalize()
}

/// Ink colour of the outlines.
pub const INK: Color = Color::srgb(0.10, 0.11, 0.22);

/// Multiplier applied to a colour in full shade: blue–violet.
const SHADE: Vec3 = Vec3::new(0.52, 0.56, 0.86);

/// Cel-shaded colour (linear RGBA, as vertex colours are) of a surface with this normal.
pub fn shade(base: Color, normal: Vec3) -> [f32; 4] {
    let light = normal.normalize_or_zero().dot(sun());
    let base = base.to_linear();
    let lit = Vec3::new(base.red, base.green, base.blue);
    let dark = lit * SHADE;
    let c = if light > 0.42 {
        lit
    } else if light > 0.08 {
        lit.lerp(dark, 0.55)
    } else {
        dark
    };
    [c.x, c.y, c.z, base.alpha]
}

/// Bakes cel lighting into a flat-shaded copy of `mesh`, coloured `base`. `rotation` is the
/// orientation the mesh will mostly have in the world.
pub fn mesh(mesh: impl Into<Mesh>, base: Color, rotation: Quat) -> Mesh {
    let mut mesh = mesh.into();
    mesh.duplicate_vertices();
    mesh.compute_flat_normals();
    bake(&mut mesh, base, rotation);
    mesh
}

/// Sets the vertex colours of `mesh` from its normals.
pub fn bake(mesh: &mut Mesh, base: Color, rotation: Quat) {
    let Some(VertexAttributeValues::Float32x3(normals)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) else {
        return;
    };
    let colors: Vec<[f32; 4]> = normals.iter().map(|n| shade(base, rotation * Vec3::from(*n))).collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
}

/// The two materials every toon object uses.
#[derive(Resource, Clone)]
pub struct ToonMaterials {
    /// Unlit, coloured by the baked vertex colours.
    pub surface: Handle<StandardMaterial>,
    /// Inverted hull outline.
    pub ink: Handle<StandardMaterial>,
}

pub fn plugin(app: &mut App) {
    let mut materials = app.world_mut().resource_mut::<Assets<StandardMaterial>>();
    let surface = materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, ..default() });
    let ink = materials.add(StandardMaterial {
        base_color: INK,
        unlit: true,
        cull_mode: Some(Face::Front),
        ..default()
    });
    app.insert_resource(ToonMaterials { surface, ink });
}

/// Components for a toon object: the baked mesh, drawn unlit.
pub fn object(mesh: Handle<Mesh>, toon: &ToonMaterials) -> impl Bundle {
    (Mesh3d(mesh), MeshMaterial3d(toon.surface.clone()))
}

/// Components for the outline of a convex object, to spawn as its child.
/// `width` is the outline thickness relative to the object size.
pub fn outline(mesh: Handle<Mesh>, toon: &ToonMaterials, width: f32) -> impl Bundle {
    (
        Mesh3d(mesh),
        MeshMaterial3d(toon.ink.clone()),
        Transform::from_scale(Vec3::splat(1.0 + width)),
        Pickable::IGNORE,
    )
}

/// Spawns a toon object with an outline as a child of `parent`.
pub fn spawn_outlined(
    parent: &mut ChildSpawnerCommands,
    mesh: Handle<Mesh>,
    toon: &ToonMaterials,
    transform: Transform,
    width: f32,
) {
    parent.spawn((object(mesh.clone(), toon), transform)).with_children(|o| {
        o.spawn(outline(mesh, toon, width));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_bands_with_blue_shade() {
        let white = Color::WHITE;
        let lit = shade(white, sun());
        let dark = shade(white, -sun());
        // A normal at a grazing angle to the sun (light = 0.25) is in the half-shade band.
        let side = sun().cross(Vec3::Y).normalize();
        let half = shade(white, 0.25 * sun() + (1.0f32 - 0.25 * 0.25).sqrt() * side);
        assert_eq!(lit, [1.0, 1.0, 1.0, 1.0]);
        // Shade is darker and bluer than it is red.
        assert!(dark[0] < 0.6 && dark[2] > dark[0]);
        assert!(half[0] < lit[0] && half[0] > dark[0]);
    }
}
