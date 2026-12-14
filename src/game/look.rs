//! The look of the world (design doc §7): soft-lit low-poly, without custom shaders.
//!
//! * Meshes are flat shaded (one normal per facet, for the chunky low-poly shapes), and their
//!   lighting is baked into vertex colours: they are drawn unlit.
//! * Bold light and shade: a low sun lights the snow a soft lavender white, and everything facing
//!   away from it falls into a deep, saturated blue. The edge between them is soft but clear, so
//!   the shapes of the mountain read from far away.
//!
//! This costs nothing at run time and behaves the same on WebGL2 and on weak phones. Limitation:
//! the light is baked in each mesh's local space, so a rotating object (the player) carries its
//! light with it, and objects cast no shadows (see `traces` for the rescuer's soft shadow).

use bevy::{
    asset::uuid_handle,
    mesh::VertexAttributeValues,
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

/// Direction towards the sun: low (15°), from the left of the playing view and a little uphill,
/// so even gentle rolls of the slope turn from light into blue shade.
pub fn sun() -> Vec3 {
    Vec3::new(-0.888, 0.259, 0.381).normalize()
}

/// Light (linear) on a surface facing the sun, and in full shade: lavender white, deep blue.
const LIT: Vec3 = Vec3::new(0.93, 0.89, 0.98);
const SHADE: Vec3 = Vec3::new(0.13, 0.19, 0.56);

/// Lit colour (linear RGBA, as vertex colours are) of a surface with this normal.
pub fn shade(base: Color, normal: Vec3) -> [f32; 4] {
    let n = normal.normalize_or_zero();
    let facing = n.dot(sun());
    // A wide, soft band from light into shade, so the large forms of the mountain read as
    // gradients, and small steep faces turn deep blue.
    let t = ((facing + 0.1) / 0.55).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    // Brighter still where the sun hits square on; shade a little lighter on faces looking up
    // (sky light).
    let light = SHADE.lerp(LIT, t) * (0.9 + 0.12 * facing.max(0.0)) + Vec3::splat(0.05 * n.y.max(0.0)) * (1.0 - t);
    let base = base.to_linear();
    let c = Vec3::new(base.red, base.green, base.blue) * light;
    [c.x, c.y, c.z, base.alpha]
}

/// Bakes the light into a flat-shaded copy of `mesh`, coloured `base`. `rotation` is the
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

/// The materials baked objects use.
#[derive(Resource, Clone)]
pub struct LookMaterials {
    /// Unlit, coloured by the baked vertex colours.
    pub surface: Handle<StandardMaterial>,
    /// The same for figures and their gear, marked as objects for the ink (see `ink`).
    pub figure: Handle<FigureMaterial>,
}

/// Draws a mesh in its baked vertex colours, like `surface`, and marks its pixels as an object's
/// (alpha 0.5) for the ink pass.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct FigureMaterial {}

const FIGURE_SHADER: Handle<Shader> = uuid_handle!("6f1d2c8a-3b47-4e0f-9a51-2d7c4e8b9f10");

impl Material for FigureMaterial {
    fn fragment_shader() -> ShaderRef {
        FIGURE_SHADER.into()
    }
}

pub fn plugin(app: &mut App) {
    let _ = app
        .world_mut()
        .resource_mut::<Assets<Shader>>()
        .insert(&FIGURE_SHADER, Shader::from_wgsl(include_str!("shaders/figure.wgsl"), "snow_rescue/figure.wgsl"));
    app.add_plugins(MaterialPlugin::<FigureMaterial>::default());
    let surface = app
        .world_mut()
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial { base_color: Color::WHITE, unlit: true, ..default() });
    let figure = app.world_mut().resource_mut::<Assets<FigureMaterial>>().add(FigureMaterial {});
    app.insert_resource(LookMaterials { surface, figure });
}

/// Components for a baked object, drawn unlit.
pub fn object(mesh: Handle<Mesh>, look: &LookMaterials) -> impl Bundle {
    (Mesh3d(mesh), MeshMaterial3d(look.surface.clone()))
}

/// Spawns a baked object as a child of `parent`.
pub fn spawn(parent: &mut ChildSpawnerCommands, mesh: Handle<Mesh>, look: &LookMaterials, transform: Transform) {
    parent.spawn((object(mesh, look), transform));
}

/// Components for a part of a figure or of their gear: a baked object, marked for the ink.
pub fn figure(mesh: Handle<Mesh>, look: &LookMaterials) -> impl Bundle {
    (Mesh3d(mesh), MeshMaterial3d(look.figure.clone()))
}

/// Spawns a part of a figure or of their gear as a child of `parent`.
pub fn spawn_figure(parent: &mut ChildSpawnerCommands, mesh: Handle<Mesh>, look: &LookMaterials, transform: Transform) {
    parent.spawn((figure(mesh, look), transform));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soft_light_with_blue_shade() {
        let white = Color::WHITE;
        let lit = shade(white, sun());
        let side = shade(white, sun().cross(Vec3::Y).normalize());
        let dark = shade(white, -sun());
        // Brightest towards the sun, smoothly darker round the shape.
        assert!(lit[0] > side[0] && side[0] > dark[0]);
        // Lit snow is nearly white, not blown out; shade is a deep blue, not grey.
        assert!(lit[0] > 0.85 && lit[0] < 1.1);
        assert!(dark[2] > dark[0] * 3.0 && dark[2] > 0.4);
    }
}
