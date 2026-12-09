use glam::Vec3;
use super::game_object::{Aabb, GameObject};

#[allow(dead_code)]
pub struct PropObject {
    pub pos: Vec3,
    pub scale: Vec3,
}

impl GameObject for PropObject {
    fn get_world_bounds(&self) -> Aabb {
        Aabb::from_center_size(self.pos, self.scale)
    }
}
