use glam::Vec3;

use crate::camera::ThirdPersonCamera;
use crate::character_asset::CharacterAsset;
use crate::game_objects::enemy_object::{EnemyCategory, EnemyObject};
use crate::game_objects::game_object::GameObject;
use crate::game_objects::item_object::ItemObject;
use crate::game_objects::nature_object::NatureObject;
use crate::game_objects::player_object::PlayerObject;
use crate::game_objects::terrain_object::TerrainObject;
use crate::item::ItemType;
use crate::renderer::{InstanceRaw, SkinnedDrawCall};

#[allow(dead_code)]
pub struct Scene {
    pub player: PlayerObject,
    pub terrain: TerrainObject,
    pub nature: Vec<NatureObject>,
    pub enemies: Vec<EnemyObject>,
    pub items: Vec<ItemObject>,
    pub elapsed_time: f32,
    static_instances_cache: Vec<InstanceRaw>,
    drop_rng: u32,
}

impl Scene {
    pub fn new() -> Self {
        let terrain = TerrainObject::new();
        let mut nature = Vec::with_capacity(400);

        for i in 0..400 {
            let angle = (i as f32) * 2.39996;
            let radius = 8.0 + (i as f32).sqrt() * 5.2;
            let x = angle.cos() * radius;
            let z = angle.sin() * radius;
            let height = 2.0 + ((i * 17) % 5) as f32 * 0.9;
            nature.push(NatureObject::new(Vec3::new(x, 0.0, z), height));
        }

        let mut static_instances_cache = Vec::with_capacity(1 + nature.len() * 2);
        terrain.collect_instances(&mut static_instances_cache);
        for tree in &nature {
            tree.collect_instances(&mut static_instances_cache);
        }

        // 200 inimigos distribuídos pelo mapa (nível sobe com a distância do spawn)
        let mut enemies = Vec::with_capacity(200);
        for i in 0..200 {
            let angle = (i as f32) * 2.39996 + 0.7;
            let radius = 10.0 + (i as f32).sqrt() * 8.5;
            let pos = Vec3::new(angle.cos() * radius, 0.0, angle.sin() * radius);
            let category = match i % 3 {
                0 => EnemyCategory::Blob,
                1 => EnemyCategory::Flying,
                _ => EnemyCategory::Big,
            };
            let level = (1 + (radius / 18.0) as u32).min(15);
            let aggr = 0.25 + ((i * 31) % 75) as f32 / 100.0;
            enemies.push(EnemyObject::new(
                category,
                level,
                pos,
                aggr,
                (i as u32).wrapping_mul(7919).wrapping_add(17),
            ));
        }

        let items = vec![
            ItemObject::new(Vec3::new(3.0, 0.0, 2.5), ItemType::Sword, 0.0),
            ItemObject::new(Vec3::new(-3.2, 0.0, 2.5), ItemType::Axe, 1.0),
            ItemObject::new(Vec3::new(2.2, 0.0, -3.0), ItemType::Potion, 2.0),
            ItemObject::new(Vec3::new(3.2, 0.0, -3.5), ItemType::Potion, 2.7),
            ItemObject::new(Vec3::new(-2.8, 0.0, -2.5), ItemType::ArmorRanger, 3.5),
            ItemObject::new(Vec3::new(0.0, 0.0, 4.5), ItemType::ArmorPeasant, 4.2),
        ];

        Self {
            player: PlayerObject::new(),
            terrain,
            nature,
            enemies,
            items,
            elapsed_time: 0.0,
            static_instances_cache,
            drop_rng: 1337,
        }
    }

    fn next_drop_rand(&mut self) -> f32 {
        self.drop_rng = self
            .drop_rng
            .wrapping_mul(1664525)
            .wrapping_add(1013904223);
        ((self.drop_rng >> 8) as f32) / ((u32::MAX >> 8) as f32)
    }

    pub fn update(
        &mut self,
        dt: f32,
        camera: &ThirdPersonCamera,
        forward_input: f32,
        right_input: f32,
        sprint: bool,
        jump: bool,
        character: &CharacterAsset,
    ) {
        self.elapsed_time += dt;
        let move_dir = camera.forward_xz() * forward_input + camera.right_xz() * right_input;
        self.player
            .update_movement(dt, move_dir, sprint, jump, character);

        // Ataque do player contra inimigos próximos à frente
        if self.player.take_attack_hit() {
            let atk = self.player.attack_power();
            let p_pos = self.player.pos;
            let p_fwd = Vec3::new(self.player.yaw.sin(), 0.0, self.player.yaw.cos());
            let mut gained_xp = 0.0;
            let mut gained_gold = 0u32;
            let mut drops: Vec<(Vec3, ItemType)> = Vec::new();

            for enemy in &mut self.enemies {
                if !enemy.is_alive() {
                    continue;
                }
                let diff = enemy.pos - p_pos;
                let flat = Vec3::new(diff.x, 0.0, diff.z);
                let dist = flat.length();
                if dist <= 3.0 {
                    let dot = if dist > 0.01 {
                        (flat / dist).dot(p_fwd)
                    } else {
                        1.0
                    };
                    if dot > -0.15 && enemy.take_damage(atk) {
                        gained_xp += enemy.xp_reward();
                        gained_gold += enemy.gold_reward();
                        drops.push((enemy.pos, ItemType::Potion));
                    }
                }
            }

            if gained_xp > 0.0 {
                self.player.add_xp(gained_xp);
                self.player.gold += gained_gold;
            }
            for (pos, _) in drops {
                // ~10% de chance de dropar um item aleatório ao derrotar inimigo
                let r = self.next_drop_rand();
                if r < 0.10 {
                    let item = match ((r * 100.0) as u32) % 5 {
                        0 => ItemType::Potion,
                        1 => ItemType::Sword,
                        2 => ItemType::Axe,
                        3 => ItemType::ArmorRanger,
                        _ => ItemType::ArmorPeasant,
                    };
                    self.items.push(ItemObject::new(pos, item, self.elapsed_time));
                }
            }
        }

        // Atualiza IA de todos os inimigos e verifica morte do player
        let mut total_damage = 0.0;
        let p_pos = self.player.pos;
        let p_lvl = self.player.level;
        for enemy in &mut self.enemies {
            total_damage += enemy.update_ai(dt, p_pos, p_lvl);
        }

        if total_damage > 0.0 && self.player.take_damage(total_damage) {
            self.player.respawn();
            for enemy in &mut self.enemies {
                enemy.reset_to_patrol();
            }
        }
    }

    pub fn nearest_item(&self) -> Option<(usize, ItemType)> {
        let mut best: Option<(usize, f32)> = None;
        for (i, item) in self.items.iter().enumerate() {
            let d = item.pos.distance(self.player.pos);
            if d <= 2.8 && best.map_or(true, |(_, bd)| d < bd) {
                best = Some((i, d));
            }
        }
        best.map(|(idx, _)| (idx, self.items[idx].item_type))
    }

    pub fn try_pickup_nearest(&mut self) -> bool {
        let Some((idx, item_type)) = self.nearest_item() else {
            return false;
        };
        if self.player.inventory.add_item(item_type) {
            self.items.remove(idx);
            true
        } else {
            false
        }
    }

    pub fn drop_item(&mut self, item_type: ItemType) {
        let forward = Vec3::new(self.player.yaw.sin(), 0.0, self.player.yaw.cos());
        let drop_pos = self.player.pos + forward * 1.6;
        self.items
            .push(ItemObject::new(drop_pos, item_type, self.elapsed_time));
    }

    pub fn collect_instances(&self, out: &mut Vec<InstanceRaw>) {
        out.clear();
        out.extend_from_slice(&self.static_instances_cache);
        for item in &self.items {
            item.collect_animated_instance(self.elapsed_time, out);
        }
        for enemy in &self.enemies {
            if enemy.is_alive() && enemy.pos.distance_squared(self.player.pos) < 180.0 * 180.0 {
                enemy.collect_enemy_instances(out);
            }
        }
        self.player.collect_weapon_instance(out);
    }

    pub fn skinned_draw(&self) -> SkinnedDrawCall {
        self.player.skinned_draw()
    }

    pub fn camera_target(&self) -> Vec3 {
        self.player.pos + Vec3::new(0.0, 1.35, 0.0)
    }
}
