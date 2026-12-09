use glam::Vec3;

use crate::renderer::InstanceRaw;

/// Bounding box alinhada aos eixos para Frustum / Shadow Culling
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn from_center_size(center: Vec3, size: Vec3) -> Self {
        let half = size * 0.5;
        Self {
            min: center - half,
            max: center + half,
        }
    }
}

#[allow(dead_code)]
pub trait GameObject {
    fn initialize(&mut self) {}
    fn update(&mut self, _dt: f32) {}
    fn collect_instances(&self, _out: &mut Vec<InstanceRaw>) {}
    fn get_world_bounds(&self) -> Aabb;
}
