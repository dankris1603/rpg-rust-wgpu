use glam::Vec4;
use crate::game_objects::game_object::Aabb;

#[allow(dead_code)]
pub struct Frustum {
    pub planes: [Vec4; 6],
}

#[allow(dead_code)]
impl Frustum {
    pub fn intersects_aabb(&self, _aabb: &Aabb) -> bool {
        true
    }
}
