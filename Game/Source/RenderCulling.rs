use glam::{Mat4, Vec3, Vec4};
use crate::game_objects::game_object::Aabb;

pub struct Frustum {
    pub planes: [Vec4; 6],
}

impl Frustum {
    /// Extrai os 6 planos (Left, Right, Bottom, Top, Near, Far) de uma matriz view_proj (Gribb-Hartmann)
    pub fn from_view_proj(m: Mat4) -> Self {
        let r0 = m.row(0);
        let r1 = m.row(1);
        let r2 = m.row(2);
        let r3 = m.row(3);

        let raw = [
            r3 + r0, // Left
            r3 - r0, // Right
            r3 + r1, // Bottom
            r3 - r1, // Top
            r2,      // Near (wgpu NDC z in 0..1)
            r3 - r2, // Far
        ];

        let planes = raw.map(|p| {
            let len = p.truncate().length();
            if len > 1e-6 {
                p / len
            } else {
                p
            }
        });

        Self { planes }
    }

    pub fn intersects_aabb(&self, aabb: &Aabb) -> bool {
        for plane in &self.planes {
            let n = plane.truncate();
            let px = if n.x >= 0.0 { aabb.max.x } else { aabb.min.x };
            let py = if n.y >= 0.0 { aabb.max.y } else { aabb.min.y };
            let pz = if n.z >= 0.0 { aabb.max.z } else { aabb.min.z };
            if n.dot(Vec3::new(px, py, pz)) + plane.w < 0.0 {
                return false;
            }
        }
        true
    }

    pub fn intersects_sphere(&self, center: Vec3, radius: f32) -> bool {
        for plane in &self.planes {
            if plane.truncate().dot(center) + plane.w < -radius {
                return false;
            }
        }
        true
    }
}
