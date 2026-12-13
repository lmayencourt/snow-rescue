//! Big blocks of hard avalanche snow lying on the debris: obstacles the rescuer walks around.
//!
//! A block is a box seen from above: a rotated rectangle on the ground with a height. The
//! rescuer is a circle, pushed out of every block so they slide along its sides.

use bevy::math::Vec2;

use super::{rng::Rng, terrain};

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// Centre on the ground (x, z).
    pub center: Vec2,
    /// Half sizes along the block's own axes.
    pub half: Vec2,
    /// Height above the snow, metres.
    pub height: f32,
    /// Rotation of the block's axes from the world x and z axes, radians, counter-clockwise in
    /// the (x, z) plane (in 3D: a rotation of `-yaw` about y).
    pub yaw: f32,
}

impl Block {
    /// Radius of the circle around the block.
    pub fn reach(&self) -> f32 {
        self.half.length()
    }

    fn to_local(&self, p: Vec2) -> Vec2 {
        Vec2::from_angle(-self.yaw).rotate(p - self.center)
    }

    fn to_world(&self, local: Vec2) -> Vec2 {
        self.center + Vec2::from_angle(self.yaw).rotate(local)
    }

    /// The corners on the ground, in order around the block.
    pub fn corners(&self) -> [Vec2; 4] {
        let (x, z) = (self.half.x, self.half.y);
        [Vec2::new(x, z), Vec2::new(-x, z), Vec2::new(-x, -z), Vec2::new(x, -z)].map(|c| self.to_world(c))
    }

    pub fn contains(&self, p: Vec2) -> bool {
        let l = self.to_local(p);
        l.x.abs() <= self.half.x && l.y.abs() <= self.half.y
    }

    /// Moves a circle of `radius` centred at `p` out of the block, to the nearest free spot.
    pub fn push_out(&self, p: Vec2, radius: f32) -> Vec2 {
        let local = self.to_local(p);
        let closest = local.clamp(-self.half, self.half);
        let off = local - closest;
        let d = off.length();
        if d >= radius {
            return p;
        }
        let local = if d > 1e-4 {
            closest + off / d * radius
        } else {
            // Centre inside the block: leave through the nearest side.
            let gap = self.half - local.abs();
            if gap.x < gap.y {
                Vec2::new((self.half.x + radius).copysign(local.x), local.y)
            } else {
                Vec2::new(local.x, (self.half.y + radius).copysign(local.y))
            }
        };
        self.to_world(local)
    }
}

/// Pushes a circle out of all blocks (twice, for spots between two blocks).
pub fn resolve(blocks: &[Block], mut p: Vec2, radius: f32) -> Vec2 {
    for _ in 0..2 {
        for b in blocks {
            if b.center.distance(p) < b.reach() + radius {
                p = b.push_out(p, radius);
            }
        }
    }
    p
}

/// Scatters `count` blocks over the debris, at least `clearance` metres (edge to point) away
/// from every point in `keep_clear`, and not piled on each other.
pub fn scatter(rng: &mut Rng, count: usize, max_half: f32, keep_clear: &[Vec2], clearance: f32) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::with_capacity(count);
    for _ in 0..count * 30 {
        if blocks.len() == count {
            break;
        }
        let half = Vec2::new(rng.range(0.7, max_half), rng.range(0.6, max_half * 0.8));
        // Whole block on the debris, whatever its rotation.
        let margin = half.length() + 0.5;
        let block = Block {
            center: Vec2::new(
                rng.range(terrain::DEBRIS_MIN_X + margin, terrain::DEBRIS_MAX_X - margin),
                rng.range(terrain::DEBRIS_MIN_Z + margin, terrain::DEBRIS_MAX_Z - margin),
            ),
            half,
            height: rng.range(0.9, 1.1 + half.x * 0.6),
            yaw: rng.range(0.0, std::f32::consts::PI),
        };
        // On the deposit itself, not on the fresh snow inside its wavy edge.
        let on_deposit = block.corners().iter().all(|c| terrain::debris_factor(c.x, c.y) > 0.3);
        let clear = on_deposit && keep_clear.iter().all(|k| k.distance(block.center) > clearance + block.reach());
        // A walkable gap between blocks.
        let apart = blocks.iter().all(|b| b.center.distance(block.center) > b.reach() + block.reach() + 1.5);
        if clear && apart {
            blocks.push(block);
        }
    }
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block() -> Block {
        Block { center: Vec2::new(10.0, 20.0), half: Vec2::new(2.0, 1.0), height: 1.5, yaw: 0.6 }
    }

    #[test]
    fn corners_are_inside_and_far_points_outside() {
        let b = block();
        for c in b.corners() {
            assert!(b.contains(b.center + (c - b.center) * 0.99));
            assert!(!b.contains(b.center + (c - b.center) * 1.01));
        }
        assert!(!b.contains(b.center + Vec2::splat(3.0)));
    }

    #[test]
    fn push_out_leaves_the_circle_touching_the_block() {
        let b = block();
        let r = 0.35;
        for i in 0..64 {
            let dir = Vec2::from_angle(i as f32 / 64.0 * std::f32::consts::TAU);
            for dist in [0.0, 0.5, 1.2, 2.1] {
                let gap = |p: Vec2| {
                    let local = Vec2::from_angle(-b.yaw).rotate(p - b.center);
                    (local - local.clamp(-b.half, b.half)).length()
                };
                let p = b.center + dir * dist;
                let out = b.push_out(p, r);
                if gap(p) >= r {
                    assert_eq!(out, p, "clear points do not move");
                } else {
                    // Pushed just far enough: touching the block, not further.
                    assert!(!b.contains(out), "{out} still inside");
                    assert!((gap(out) - r).abs() < 1e-3, "gap {}", gap(out));
                }
            }
        }
    }

    #[test]
    fn scattered_blocks_respect_clearance_and_stay_on_the_debris() {
        let mut rng = Rng::new(3);
        let keep = [Vec2::new(0.0, 60.0)];
        let blocks = scatter(&mut rng, 30, 2.6, &keep, 6.0);
        assert_eq!(blocks.len(), 30);
        for b in &blocks {
            assert!(b.corners().iter().all(|c| terrain::in_debris(c.x, c.y)));
            assert!(keep[0].distance(b.center) > 6.0 + b.reach());
        }
    }
}
