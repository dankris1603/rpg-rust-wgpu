use glam::{Mat4, Quat, Vec3};

use crate::renderer::InstanceRaw;
use super::game_object::{Aabb, GameObject};

pub struct NatureObject {
    pub position: Vec3,
    pub trunk_height: f32,
}

impl NatureObject {
    pub fn new(position: Vec3, trunk_height: f32) -> Self {
        Self {
            position,
            trunk_height,
        }
    }
}

impl GameObject for NatureObject {
    fn collect_instances(&self, out: &mut Vec<InstanceRaw>) {
        // Tronco
        out.push(InstanceRaw::from_matrix(
            Mat4::from_scale_rotation_translation(
                Vec3::new(0.6, self.trunk_height, 0.6),
                Quat::IDENTITY,
                Vec3::new(self.position.x, self.trunk_height * 0.5, self.position.z),
            ),
            [0.42, 0.28, 0.16, 0.0],
        ));

        // Copa
        out.push(InstanceRaw::from_matrix(
            Mat4::from_scale_rotation_translation(
                Vec3::new(2.2, 2.0, 2.2),
                Quat::IDENTITY,
                Vec3::new(self.position.x, self.trunk_height + 0.9, self.position.z),
            ),
            [0.18, 0.48, 0.22, 0.0],
        ));
    }

    fn get_world_bounds(&self) -> Aabb {
        let total_height = self.trunk_height + 1.9;
        Aabb::from_center_size(
            Vec3::new(self.position.x, total_height * 0.5, self.position.z),
            Vec3::new(2.2, total_height, 2.2),
        )
    }
}
