use glam::{Mat4, Quat, Vec3};

use crate::renderer::InstanceRaw;
use super::game_object::{Aabb, GameObject};

pub struct TerrainObject {
    pub size: Vec3,
    pub position: Vec3,
}

impl TerrainObject {
    pub fn new() -> Self {
        Self {
            size: Vec3::new(300.0, 0.5, 300.0),
            position: Vec3::new(0.0, -0.25, 0.0),
        }
    }
}

impl GameObject for TerrainObject {
    fn collect_instances(&self, out: &mut Vec<InstanceRaw>) {
        out.push(InstanceRaw::from_matrix(
            Mat4::from_scale_rotation_translation(self.size, Quat::IDENTITY, self.position),
            [0.28, 0.56, 0.28, 1.0], // a = 1.0 ativa o grid procedural no shader
        ));
    }

    fn get_world_bounds(&self) -> Aabb {
        Aabb::from_center_size(self.position, self.size)
    }
}
