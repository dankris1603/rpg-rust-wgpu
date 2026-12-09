use glam::{Mat4, Quat, Vec3};

use crate::item::ItemType;
use crate::renderer::InstanceRaw;
use super::game_object::{Aabb, GameObject};

pub struct ItemObject {
    pub pos: Vec3,
    pub item_type: ItemType,
    pub bob_phase: f32,
}

impl ItemObject {
    pub fn new(pos: Vec3, item_type: ItemType, bob_phase: f32) -> Self {
        Self {
            pos,
            item_type,
            bob_phase,
        }
    }

    pub fn collect_animated_instance(&self, time: f32, out: &mut Vec<InstanceRaw>) {
        let hover = (time * 2.4 + self.bob_phase).sin() * 0.12 + 0.35;
        let rot = Quat::from_rotation_y(time * 1.6 + self.bob_phase);
        let scale = match self.item_type {
            ItemType::Sword => Vec3::new(0.14, 0.75, 0.14),
            ItemType::Axe => Vec3::new(0.28, 0.65, 0.14),
            ItemType::Potion => Vec3::new(0.28, 0.38, 0.28),
            ItemType::ArmorRanger | ItemType::ArmorPeasant => Vec3::new(0.45, 0.45, 0.30),
        };
        let c = self.item_type.color();
        out.push(InstanceRaw::from_matrix(
            Mat4::from_scale_rotation_translation(
                scale,
                rot,
                Vec3::new(self.pos.x, self.pos.y + hover, self.pos.z),
            ),
            [c[0], c[1], c[2], 0.0],
        ));
    }
}

impl GameObject for ItemObject {
    fn get_world_bounds(&self) -> Aabb {
        Aabb::from_center_size(self.pos + Vec3::new(0.0, 0.35, 0.0), Vec3::splat(0.6))
    }
}
