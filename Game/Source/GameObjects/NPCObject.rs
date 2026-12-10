use glam::{Mat4, Quat, Vec3};

use super::enemy_object::EnemyCategory;
use super::game_object::{Aabb, GameObject};
use crate::renderer::InstanceRaw;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum NpcKind {
    Lyra = 0,
    Seraphina = 1,
    Kaelen = 2,
    Mira = 3,
    Thalor = 4,
}

impl NpcKind {
    pub const ALL: [NpcKind; 5] = [
        NpcKind::Lyra,
        NpcKind::Seraphina,
        NpcKind::Kaelen,
        NpcKind::Mira,
        NpcKind::Thalor,
    ];

    pub fn from_u8(v: u8) -> Option<Self> {
        Self::ALL.get(v as usize).copied()
    }

    pub fn default_name(self) -> &'static str {
        match self {
            NpcKind::Lyra => "Lyra (Guia)",
            NpcKind::Seraphina => "Seraphina (Alquimista)",
            NpcKind::Kaelen => "Kaelen (Capitao)",
            NpcKind::Mira => "Mira (Exploradora)",
            NpcKind::Thalor => "Thalor (Ferreiro)",
        }
    }

    pub fn outfit_color(self) -> [f32; 3] {
        match self {
            NpcKind::Lyra => [0.22, 0.54, 0.85],
            NpcKind::Seraphina => [0.58, 0.28, 0.78],
            NpcKind::Kaelen => [0.76, 0.22, 0.24],
            NpcKind::Mira => [0.24, 0.62, 0.34],
            NpcKind::Thalor => [0.78, 0.52, 0.20],
        }
    }

    pub fn hair_color(self) -> [f32; 3] {
        match self {
            NpcKind::Lyra => [0.88, 0.72, 0.32],
            NpcKind::Seraphina => [0.22, 0.14, 0.28],
            NpcKind::Kaelen => [0.24, 0.18, 0.14],
            NpcKind::Mira => [0.72, 0.34, 0.18],
            NpcKind::Thalor => [0.42, 0.38, 0.36],
        }
    }
}

#[derive(Clone, Debug)]
pub struct QuestData {
    pub npc_index: usize,
    pub npc_name: String,
    pub target_category: EnemyCategory,
    #[allow(dead_code)]
    pub target_level: u32,
    pub required_kills: u32,
    pub current_kills: u32,
    pub reward_xp: f32,
    pub reward_gold: u32,
    pub target_spawn_pos: Option<Vec3>,
}

impl QuestData {
    pub fn is_completed(&self) -> bool {
        self.current_kills >= self.required_kills
    }

    pub fn enemy_label(&self) -> &'static str {
        match self.target_category {
            EnemyCategory::Flying => "Morcego Sombrio",
            EnemyCategory::Blob => "Slime Acido",
            EnemyCategory::Big => "Golem de Pedra",
        }
    }
}

#[derive(Clone)]
pub struct NPCObject {
    pub kind: NpcKind,
    pub name: String,
    pub pos: Vec3,
    pub yaw: f32,
}

impl NPCObject {
    pub fn new(kind: NpcKind, pos: Vec3, yaw: f32) -> Self {
        Self {
            kind,
            name: kind.default_name().to_string(),
            pos,
            yaw,
        }
    }

    pub fn head_world_pos(&self) -> Vec3 {
        self.pos + Vec3::new(0.0, 2.25, 0.0)
    }

    pub fn collect_npc_instances(&self, time: f32, has_quest_marker: bool, out: &mut Vec<InstanceRaw>) {
        let rot = Quat::from_rotation_y(self.yaw);
        let p = self.pos;
        let outfit = self.kind.outfit_color();
        let hair = self.kind.hair_color();
        let skin = [0.92, 0.76, 0.64];

        let mut push = |local: Vec3, scale: Vec3, col: [f32; 3]| {
            let wp = p + rot * local;
            out.push(InstanceRaw::from_matrix(
                Mat4::from_scale_rotation_translation(scale, rot, wp),
                [col[0], col[1], col[2], 0.0],
            ));
        };

        // Pernas
        push(Vec3::new(-0.14, 0.42, 0.0), Vec3::new(0.20, 0.84, 0.22), [0.22, 0.20, 0.24]);
        push(Vec3::new(0.14, 0.42, 0.0), Vec3::new(0.20, 0.84, 0.22), [0.22, 0.20, 0.24]);
        // Tronco / Roupa
        push(Vec3::new(0.0, 1.15, 0.0), Vec3::new(0.52, 0.70, 0.30), outfit);
        // Braços
        push(Vec3::new(-0.36, 1.12, 0.0), Vec3::new(0.16, 0.58, 0.18), outfit);
        push(Vec3::new(0.36, 1.12, 0.0), Vec3::new(0.16, 0.58, 0.18), outfit);
        // Cabeça + Cabelo
        push(Vec3::new(0.0, 1.72, 0.0), Vec3::new(0.36, 0.38, 0.36), skin);
        push(Vec3::new(0.0, 1.88, -0.02), Vec3::new(0.40, 0.18, 0.40), hair);

        // Indicador flutuante de Quest (!)
        if has_quest_marker {
            let bob = (time * 3.0).sin() * 0.08 + 2.45;
            out.push(InstanceRaw::from_matrix(
                Mat4::from_scale_rotation_translation(
                    Vec3::new(0.14, 0.32, 0.14),
                    Quat::from_rotation_y(time * 1.8),
                    p + Vec3::new(0.0, bob, 0.0),
                ),
                [0.98, 0.82, 0.18, 0.0],
            ));
        }
    }
}

impl GameObject for NPCObject {
    fn collect_instances(&self, out: &mut Vec<InstanceRaw>) {
        self.collect_npc_instances(0.0, true, out);
    }

    fn get_world_bounds(&self) -> Aabb {
        Aabb::from_center_size(self.pos + Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.9, 2.2, 0.9))
    }
}
