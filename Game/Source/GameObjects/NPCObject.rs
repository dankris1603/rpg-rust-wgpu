use glam::Vec3;
use super::game_object::{Aabb, GameObject};

#[allow(dead_code)]
pub struct NPCObject {
    pub name: String,
    pub pos: Vec3,
}

impl GameObject for NPCObject {
    fn get_world_bounds(&self) -> Aabb {
        Aabb::from_center_size(self.pos, Vec3::new(0.8, 1.8, 0.8))
    }
}
