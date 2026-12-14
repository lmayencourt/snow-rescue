//! The buried friend, as found at the bottom of the hole: the same rounded figure as the rescuer
//! (see `figure`), in their own clothes, lying on their back half sunk in the snow, one arm
//! thrown up beside the head and one knee drawn up, as avalanche victims are often found.
//!
//! The posed parts are merged into one mesh and lit once in their final place, so the light
//! falls on the figure as it lies, not as it would stand.

use bevy::{asset::RenderAssetUsages, mesh::VertexAttributeValues, prelude::*, render::render_resource::PrimitiveTopology};

use super::{
    figure::{self, VICTIM},
    player::{ARM_SEGMENT, LEG_SEGMENT, SHOULDER_AT, TORSO_AT},
};

/// Where the hips hang from the pelvis (as on the rescuer, see `player`).
const HIP_AT: Vec2 = Vec2::new(0.1, -0.04);
/// How far the figure is sunk into the snow, metres.
const SINK: f32 = 0.03;

/// The friend lying on their back, lit, turned by `rotation`. Before the rotation the head points
/// +z and the face up; the origin is the middle of the body, on the snow under their back.
pub fn mesh(rotation: Quat) -> Mesh {
    let parts = figure::unlit_parts(LEG_SEGMENT, ARM_SEGMENT, &VICTIM);
    // Pose, in the standing figure's frame (pelvis at the origin, y up, face towards -z).
    let pelvis = Transform::IDENTITY;
    let torso = pelvis * Transform::from_translation(TORSO_AT).with_rotation(Quat::from_rotation_x(-0.08));
    let hip = |side: f32, flex: f32, out: f32| {
        pelvis
            * Transform::from_xyz(HIP_AT.x * side, HIP_AT.y, 0.0)
                .with_rotation(Quat::from_rotation_z(out * side) * Quat::from_rotation_x(flex))
    };
    let knee = |hip: Transform, bend: f32| {
        hip * Transform::from_xyz(0.0, -LEG_SEGMENT, 0.0).with_rotation(Quat::from_rotation_x(-bend))
    };
    // The upper arm is twisted a quarter turn, so the elbow bends flat along the snow (towards
    // the body) rather than forwards, which is up for someone lying on their back.
    let shoulder = |side: f32, raise: f32, flex: f32| {
        torso
            * Transform::from_translation(SHOULDER_AT * Vec3::new(side, 1.0, 1.0)).with_rotation(
                Quat::from_rotation_z(raise * side)
                    * Quat::from_rotation_x(flex)
                    * Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
            )
    };
    let elbow = |shoulder: Transform, bend: f32| {
        shoulder * Transform::from_xyz(0.0, -ARM_SEGMENT, 0.0).with_rotation(Quat::from_rotation_x(bend))
    };
    // One leg stretched out, the other knee drawn up.
    let (right_hip, left_hip) = (hip(1.0, 0.12, 0.1), hip(-1.0, 0.8, 0.12));
    let (right_knee, left_knee) = (knee(right_hip, 0.2), knee(left_hip, 1.4));
    // The right arm thrown up beside the head, the left one along the side.
    let (right_shoulder, left_shoulder) = (shoulder(1.0, 2.55, -0.1), shoulder(-1.0, 0.4, -0.1));
    let (right_elbow, left_elbow) = (elbow(right_shoulder, 0.9), elbow(left_shoulder, 0.5));

    let mut body = Merged::default();
    body.add(&parts.hips, pelvis);
    // No pack: they lie on it (it would lift them off the snow).
    for part in [&parts.torso, &parts.head, &parts.beanie, &parts.bobble, &parts.goggles] {
        body.add(part, torso);
    }
    for (hip, knee) in [(right_hip, right_knee), (left_hip, left_knee)] {
        body.add(&parts.thigh, hip);
        for part in [&parts.knee, &parts.shin, &parts.boot] {
            body.add(part, knee);
        }
    }
    for (shoulder, elbow) in [(right_shoulder, right_elbow), (left_shoulder, left_elbow)] {
        for part in [&parts.shoulder, &parts.upper_arm] {
            body.add(part, shoulder);
        }
        for part in [&parts.elbow, &parts.forearm, &parts.mitten] {
            body.add(part, elbow);
        }
    }

    // Laid down on the back: the head goes to +z, the face up. The middle of the body (between
    // the top of the head and the stretched foot) comes to the origin, the back on the snow.
    let middle = (TORSO_AT.y + 0.9 - 2.0 * LEG_SEGMENT - 0.05) / 2.0;
    let back = 0.13;
    let lying = Transform::from_xyz(0.0, back - SINK, 0.0).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
        * Transform::from_xyz(0.0, -middle, 0.0);
    let mut mesh = body.into_mesh(Transform::from_rotation(rotation) * lying);
    figure::bake(&mut mesh, Quat::IDENTITY);
    mesh
}

/// Parts gathered into one mesh, each placed by its joint's transform.
#[derive(Default)]
struct Merged {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    colors: Vec<[f32; 4]>,
}

impl Merged {
    fn add(&mut self, part: &Mesh, at: Transform) {
        let (
            Some(VertexAttributeValues::Float32x3(positions)),
            Some(VertexAttributeValues::Float32x3(normals)),
            Some(VertexAttributeValues::Float32x4(colors)),
        ) = (
            part.attribute(Mesh::ATTRIBUTE_POSITION),
            part.attribute(Mesh::ATTRIBUTE_NORMAL),
            part.attribute(Mesh::ATTRIBUTE_COLOR),
        )
        else {
            return;
        };
        self.positions.extend(positions.iter().map(|p| at.transform_point(Vec3::from(*p))));
        self.normals.extend(normals.iter().map(|n| at.rotation * Vec3::from(*n)));
        self.colors.extend_from_slice(colors);
    }

    fn into_mesh(self, at: Transform) -> Mesh {
        let positions: Vec<[f32; 3]> = self.positions.iter().map(|p| at.transform_point(*p).to_array()).collect();
        let normals: Vec<[f32; 3]> = self.normals.iter().map(|n| (at.rotation * *n).to_array()).collect();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn positions(mesh: &Mesh) -> Vec<Vec3> {
        match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(VertexAttributeValues::Float32x3(v)) => v.iter().map(|p| Vec3::from(*p)).collect(),
            _ => panic!("no positions"),
        }
    }

    #[test]
    fn lies_on_the_snow_head_towards_z() {
        let points = positions(&mesh(Quat::IDENTITY));
        let (min, max) = points.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        // About a person's length, from the feet (-z) to the head and the raised hand (+z).
        assert!(max.z - min.z > 1.6 && max.z - min.z < 2.4, "{min} {max}");
        assert!(min.z > -1.1 && max.z < 1.4, "{min} {max}");
        // Low: a body lying down, the drawn-up knee the highest point, barely sunk in the snow.
        assert!(max.y > 0.25 && max.y < 0.65, "{max}");
        assert!(min.y > -0.25, "{min}");
        // The head is at the +z end: the beanie's bobble is the part furthest out along the body.
        let head = points.iter().filter(|p| p.x.abs() < 0.15).map(|p| p.z).fold(f32::MIN, f32::max);
        assert!(head > 0.75, "{head}");
    }
}
