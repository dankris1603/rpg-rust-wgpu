use glam::{Mat4, Quat, Vec3};

use crate::renderer::InstanceRaw;
use super::game_object::{Aabb, GameObject};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum NatureKind {
    PineTree = 0,
    OakTree = 1,
    BirchTree = 2,
    DeadTree = 3,
    Bush = 4,
    Rock = 5,
    Boulder = 6,
    Mushroom = 7,
    FlowerPatch = 8,
    Log = 9,
    RuinsPillar = 10,
    Campfire = 11,
}

impl NatureKind {
    pub const ALL: [NatureKind; 12] = [
        NatureKind::PineTree,
        NatureKind::OakTree,
        NatureKind::BirchTree,
        NatureKind::DeadTree,
        NatureKind::Bush,
        NatureKind::Rock,
        NatureKind::Boulder,
        NatureKind::Mushroom,
        NatureKind::FlowerPatch,
        NatureKind::Log,
        NatureKind::RuinsPillar,
        NatureKind::Campfire,
    ];

    pub fn from_u8(v: u8) -> Option<Self> {
        Self::ALL.get(v as usize).copied()
    }

    pub fn label(self) -> &'static str {
        match self {
            NatureKind::PineTree => "Pinheiro",
            NatureKind::OakTree => "Carvalho",
            NatureKind::BirchTree => "Betula",
            NatureKind::DeadTree => "Arvore Seca",
            NatureKind::Bush => "Arbusto",
            NatureKind::Rock => "Pedra",
            NatureKind::Boulder => "Rocha Grande",
            NatureKind::Mushroom => "Cogumelo",
            NatureKind::FlowerPatch => "Flores",
            NatureKind::Log => "Tronco Caido",
            NatureKind::RuinsPillar => "Pilar Ruina",
            NatureKind::Campfire => "Fogueira",
        }
    }

    pub fn preview_color(self) -> [f32; 4] {
        match self {
            NatureKind::PineTree => [0.14, 0.42, 0.22, 1.0],
            NatureKind::OakTree => [0.22, 0.52, 0.20, 1.0],
            NatureKind::BirchTree => [0.65, 0.72, 0.28, 1.0],
            NatureKind::DeadTree => [0.45, 0.36, 0.28, 1.0],
            NatureKind::Bush => [0.20, 0.56, 0.25, 1.0],
            NatureKind::Rock => [0.52, 0.52, 0.55, 1.0],
            NatureKind::Boulder => [0.42, 0.44, 0.47, 1.0],
            NatureKind::Mushroom => [0.85, 0.26, 0.22, 1.0],
            NatureKind::FlowerPatch => [0.92, 0.78, 0.24, 1.0],
            NatureKind::Log => [0.46, 0.30, 0.16, 1.0],
            NatureKind::RuinsPillar => [0.68, 0.66, 0.60, 1.0],
            NatureKind::Campfire => [0.95, 0.48, 0.14, 1.0],
        }
    }

    /// Milestone 07: Árvores precisam de colisão; o restante, não.
    pub fn has_collision(self) -> bool {
        matches!(
            self,
            NatureKind::PineTree
                | NatureKind::OakTree
                | NatureKind::BirchTree
                | NatureKind::DeadTree
        )
    }

    pub fn collision_radius(self) -> f32 {
        match self {
            NatureKind::PineTree => 0.48,
            NatureKind::OakTree => 0.58,
            NatureKind::BirchTree => 0.38,
            NatureKind::DeadTree => 0.42,
            _ => 0.0,
        }
    }
}

#[derive(Clone)]
pub struct NatureObject {
    pub kind: NatureKind,
    pub position: Vec3,
    pub yaw: f32,
    pub scale: f32,
}

impl NatureObject {
    pub fn new(kind: NatureKind, position: Vec3, yaw: f32, scale: f32) -> Self {
        Self {
            kind,
            position,
            yaw,
            scale: scale.clamp(0.4, 2.8),
        }
    }

    #[inline]
    pub fn has_collision(&self) -> bool {
        self.kind.has_collision()
    }

    #[inline]
    pub fn collision_radius(&self) -> f32 {
        self.kind.collision_radius() * self.scale
    }

    pub fn collect_preview_instances(
        &self,
        tint_override: Option<[f32; 4]>,
        out: &mut Vec<InstanceRaw>,
    ) {
        let rot = Quat::from_rotation_y(self.yaw);
        let s = self.scale;
        let p = self.position;

        let mut push_part = |local_pos: Vec3, part_scale: Vec3, local_rot: Quat, color: [f32; 3]| {
            let world_pos = p + rot * (local_pos * s);
            let world_rot = rot * local_rot;
            let tint = tint_override.unwrap_or([color[0], color[1], color[2], 0.0]);
            out.push(InstanceRaw::from_matrix(
                Mat4::from_scale_rotation_translation(part_scale * s, world_rot, world_pos),
                tint,
            ));
        };

        match self.kind {
            NatureKind::PineTree => {
                push_part(Vec3::new(0.0, 1.3, 0.0), Vec3::new(0.48, 2.6, 0.48), Quat::IDENTITY, [0.38, 0.25, 0.14]);
                push_part(Vec3::new(0.0, 2.4, 0.0), Vec3::new(2.2, 1.3, 2.2), Quat::IDENTITY, [0.13, 0.38, 0.19]);
                push_part(Vec3::new(0.0, 3.4, 0.0), Vec3::new(1.65, 1.2, 1.65), Quat::IDENTITY, [0.16, 0.44, 0.22]);
                push_part(Vec3::new(0.0, 4.3, 0.0), Vec3::new(1.05, 1.0, 1.05), Quat::IDENTITY, [0.19, 0.50, 0.25]);
            }
            NatureKind::OakTree => {
                push_part(Vec3::new(0.0, 1.4, 0.0), Vec3::new(0.65, 2.8, 0.65), Quat::IDENTITY, [0.42, 0.28, 0.16]);
                push_part(Vec3::new(0.0, 3.2, 0.0), Vec3::new(2.6, 2.0, 2.6), Quat::IDENTITY, [0.18, 0.48, 0.21]);
                push_part(Vec3::new(0.6, 3.8, 0.3), Vec3::new(1.6, 1.3, 1.6), Quat::IDENTITY, [0.22, 0.54, 0.23]);
            }
            NatureKind::BirchTree => {
                push_part(Vec3::new(0.0, 1.6, 0.0), Vec3::new(0.36, 3.2, 0.36), Quat::IDENTITY, [0.82, 0.80, 0.74]);
                push_part(Vec3::new(0.0, 3.3, 0.0), Vec3::new(1.9, 1.7, 1.9), Quat::IDENTITY, [0.56, 0.66, 0.24]);
            }
            NatureKind::DeadTree => {
                push_part(Vec3::new(0.0, 1.35, 0.0), Vec3::new(0.45, 2.7, 0.45), Quat::IDENTITY, [0.36, 0.29, 0.23]);
                push_part(
                    Vec3::new(0.55, 2.1, 0.0),
                    Vec3::new(0.20, 1.1, 0.20),
                    Quat::from_rotation_z(-0.7),
                    [0.34, 0.27, 0.21],
                );
                push_part(
                    Vec3::new(-0.50, 1.85, 0.2),
                    Vec3::new(0.18, 0.95, 0.18),
                    Quat::from_rotation_z(0.65),
                    [0.34, 0.27, 0.21],
                );
            }
            NatureKind::Bush => {
                push_part(Vec3::new(0.0, 0.45, 0.0), Vec3::new(1.3, 0.9, 1.3), Quat::IDENTITY, [0.18, 0.50, 0.22]);
                push_part(Vec3::new(0.35, 0.38, 0.25), Vec3::new(0.85, 0.7, 0.85), Quat::IDENTITY, [0.22, 0.56, 0.25]);
            }
            NatureKind::Rock => {
                push_part(
                    Vec3::new(0.0, 0.35, 0.0),
                    Vec3::new(1.1, 0.75, 0.95),
                    Quat::from_rotation_y(0.4),
                    [0.50, 0.50, 0.53],
                );
            }
            NatureKind::Boulder => {
                push_part(
                    Vec3::new(0.0, 0.75, 0.0),
                    Vec3::new(2.1, 1.55, 1.85),
                    Quat::from_rotation_x(0.12),
                    [0.43, 0.44, 0.47],
                );
                push_part(
                    Vec3::new(0.7, 0.45, 0.5),
                    Vec3::new(1.0, 0.9, 1.0),
                    Quat::IDENTITY,
                    [0.48, 0.48, 0.50],
                );
            }
            NatureKind::Mushroom => {
                push_part(Vec3::new(0.0, 0.22, 0.0), Vec3::new(0.18, 0.44, 0.18), Quat::IDENTITY, [0.88, 0.84, 0.76]);
                push_part(Vec3::new(0.0, 0.48, 0.0), Vec3::new(0.56, 0.24, 0.56), Quat::IDENTITY, [0.85, 0.22, 0.18]);
            }
            NatureKind::FlowerPatch => {
                push_part(Vec3::new(0.0, 0.12, 0.0), Vec3::new(0.75, 0.22, 0.75), Quat::IDENTITY, [0.20, 0.52, 0.22]);
                push_part(Vec3::new(-0.18, 0.28, 0.12), Vec3::new(0.16, 0.16, 0.16), Quat::IDENTITY, [0.95, 0.80, 0.22]);
                push_part(Vec3::new(0.16, 0.30, -0.14), Vec3::new(0.16, 0.16, 0.16), Quat::IDENTITY, [0.92, 0.38, 0.55]);
            }
            NatureKind::Log => {
                push_part(
                    Vec3::new(0.0, 0.24, 0.0),
                    Vec3::new(0.45, 0.45, 2.2),
                    Quat::from_rotation_y(0.2),
                    [0.44, 0.29, 0.16],
                );
            }
            NatureKind::RuinsPillar => {
                push_part(Vec3::new(0.0, 0.20, 0.0), Vec3::new(1.1, 0.40, 1.1), Quat::IDENTITY, [0.60, 0.58, 0.54]);
                push_part(Vec3::new(0.0, 1.50, 0.0), Vec3::new(0.68, 2.2, 0.68), Quat::IDENTITY, [0.68, 0.66, 0.60]);
                push_part(Vec3::new(0.0, 2.75, 0.0), Vec3::new(0.95, 0.30, 0.95), Quat::IDENTITY, [0.62, 0.60, 0.55]);
            }
            NatureKind::Campfire => {
                push_part(
                    Vec3::new(0.0, 0.12, 0.0),
                    Vec3::new(0.95, 0.16, 0.24),
                    Quat::from_rotation_y(0.6),
                    [0.36, 0.22, 0.12],
                );
                push_part(
                    Vec3::new(0.0, 0.12, 0.0),
                    Vec3::new(0.95, 0.16, 0.24),
                    Quat::from_rotation_y(-0.6),
                    [0.36, 0.22, 0.12],
                );
                push_part(Vec3::new(0.0, 0.36, 0.0), Vec3::new(0.32, 0.42, 0.32), Quat::IDENTITY, [0.98, 0.48, 0.12]);
            }
        }
    }
}

impl GameObject for NatureObject {
    fn collect_instances(&self, out: &mut Vec<InstanceRaw>) {
        self.collect_preview_instances(None, out);
    }

    fn get_world_bounds(&self) -> Aabb {
        let total_height = 4.8 * self.scale;
        Aabb::from_center_size(
            self.position + Vec3::new(0.0, total_height * 0.5, 0.0),
            Vec3::new(2.4 * self.scale, total_height, 2.4 * self.scale),
        )
    }
}
