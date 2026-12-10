use glam::{Mat4, Quat, Vec3};

use crate::character_asset::{AnimState, CharacterAnimator, CharacterAsset};
use crate::item::{Inventory, ItemType};
use crate::renderer::{InstanceRaw, SkinnedDrawCall};
use super::game_object::{Aabb, GameObject};
use super::nature_object::NatureObject;
use super::terrain_object::TerrainObject;

pub struct PlayerObject {
    pub pos: Vec3,
    pub vel_y: f32,
    pub yaw: f32,
    pub on_ground: bool,
    pub animator: CharacterAnimator,

    pub level: u32,
    pub hp: f32,
    pub max_hp: f32,
    pub xp: f32,
    pub xp_to_next: f32,
    pub gold: u32,

    pub attack_timer: f32,
    pub attack_hit_pending: bool,
    pub inventory: Inventory,
}

impl PlayerObject {
    pub fn new() -> Self {
        Self {
            pos: Vec3::new(0.0, 0.0, 0.0),
            vel_y: 0.0,
            yaw: 0.0,
            on_ground: true,
            animator: CharacterAnimator::new(),
            level: 1,
            hp: 100.0,
            max_hp: 100.0,
            xp: 0.0,
            xp_to_next: 100.0,
            gold: 0,
            attack_timer: 0.0,
            attack_hit_pending: false,
            inventory: Inventory::new(),
        }
    }

    pub fn start_attack(&mut self) -> bool {
        if self.attack_timer <= 0.0 {
            self.attack_timer = 0.34;
            self.attack_hit_pending = true;
            true
        } else {
            false
        }
    }

    pub fn take_attack_hit(&mut self) -> bool {
        if self.attack_hit_pending && self.attack_timer <= 0.22 {
            self.attack_hit_pending = false;
            return true;
        }
        false
    }

    /// Aplica dano mitigado pela defesa; retorna true se o player morreu
    pub fn take_damage(&mut self, raw_damage: f32) -> bool {
        let dmg = (raw_damage - self.defense() * 0.4).max(1.0);
        self.hp = (self.hp - dmg).max(0.0);
        self.hp <= 0.0
    }

    pub fn respawn(&mut self, ground_y: f32) {
        self.pos = Vec3::new(0.0, ground_y, 0.0);
        self.vel_y = 0.0;
        self.on_ground = true;
        self.hp = self.max_hp;
        self.attack_timer = 0.0;
        self.attack_hit_pending = false;
    }

    pub fn attack_power(&self) -> f32 {
        let base = 10.0 + (self.level as f32 - 1.0) * 3.0;
        let bonus = self
            .inventory
            .equipped_weapon
            .map(|w| w.attack_bonus())
            .unwrap_or(0.0);
        base + bonus
    }

    pub fn defense(&self) -> f32 {
        let base = 2.0 + (self.level as f32 - 1.0) * 1.5;
        let bonus = self
            .inventory
            .equipped_armor
            .map(|a| a.defense_bonus())
            .unwrap_or(0.0);
        base + bonus
    }

    #[allow(dead_code)]
    pub fn add_xp(&mut self, amount: f32) {
        self.xp += amount;
        while self.xp >= self.xp_to_next {
            self.xp -= self.xp_to_next;
            self.level += 1;
            self.max_hp += 20.0;
            self.hp = self.max_hp;
            self.xp_to_next *= 1.35;
        }
    }

    pub fn use_or_equip_slot(&mut self, idx: usize) {
        let Some(item) = self.inventory.slots.get(idx).and_then(|s| s.item_type) else {
            return;
        };

        if item == ItemType::Potion {
            if self.hp < self.max_hp {
                self.inventory.take_one(idx);
                self.hp = (self.hp + 35.0).min(self.max_hp);
            }
        } else if item.is_weapon() {
            let prev = self.inventory.equipped_weapon.replace(item);
            self.inventory.take_one(idx);
            if let Some(old) = prev {
                self.inventory.add_item(old);
            }
        } else if item.is_armor() {
            let prev = self.inventory.equipped_armor.replace(item);
            self.inventory.take_one(idx);
            if let Some(old) = prev {
                self.inventory.add_item(old);
            }
        }
    }

    pub fn unequip_weapon(&mut self) {
        if let Some(w) = self.inventory.equipped_weapon.take() {
            if !self.inventory.add_item(w) {
                self.inventory.equipped_weapon = Some(w);
            }
        }
    }

    pub fn unequip_armor(&mut self) {
        if let Some(a) = self.inventory.equipped_armor.take() {
            if !self.inventory.add_item(a) {
                self.inventory.equipped_armor = Some(a);
            }
        }
    }

    pub fn update_movement(
        &mut self,
        dt: f32,
        move_dir: Vec3,
        sprint: bool,
        jump: bool,
        character: &CharacterAsset,
        terrain: &TerrainObject,
        nature: &[NatureObject],
    ) {
        if self.attack_timer > 0.0 {
            self.attack_timer = (self.attack_timer - dt).max(0.0);
        }

        let speed = if sprint { 11.5 } else { 5.5 };
        let moving = move_dir.length_squared() > 0.001;

        if moving {
            let dir = move_dir.normalize();
            self.pos.x += dir.x * speed * dt;
            self.pos.z += dir.z * speed * dt;
            self.yaw = dir.x.atan2(dir.z);
        }

        // Limite do mundo
        let half = terrain.half_size() - 1.5;
        self.pos.x = self.pos.x.clamp(-half, half);
        self.pos.z = self.pos.z.clamp(-half, half);

        // Colisão cilíndrica contra árvores (Milestone 07)
        let player_radius = 0.42;
        for obj in nature {
            if !obj.has_collision() {
                continue;
            }
            let min_dist = player_radius + obj.collision_radius();
            let dx = self.pos.x - obj.position.x;
            let dz = self.pos.z - obj.position.z;
            let dist_sq = dx * dx + dz * dz;
            if dist_sq < min_dist * min_dist {
                let dist = dist_sq.sqrt();
                if dist > 0.0001 {
                    let push = (min_dist - dist) / dist;
                    self.pos.x += dx * push;
                    self.pos.z += dz * push;
                } else {
                    self.pos.x += min_dist;
                }
            }
        }

        let ground_y = terrain.sample_height(self.pos.x, self.pos.z);

        if jump && self.on_ground {
            self.vel_y = 8.5;
            self.on_ground = false;
        }

        self.vel_y -= 22.0 * dt;
        self.pos.y += self.vel_y * dt;
        if self.pos.y <= ground_y {
            self.pos.y = ground_y;
            self.vel_y = 0.0;
            self.on_ground = true;
        }

        let anim_state = if self.attack_timer > 0.0 {
            AnimState::Attack
        } else if !self.on_ground {
            AnimState::Jump
        } else if moving && sprint {
            AnimState::Run
        } else if moving {
            AnimState::Walk
        } else {
            AnimState::Idle
        };

        self.animator.update(character, anim_state, dt);
    }

    pub fn world_matrix(&self) -> Mat4 {
        Mat4::from_rotation_translation(Quat::from_rotation_y(self.yaw), self.pos)
    }

    pub fn skinned_draw(&self) -> SkinnedDrawCall {
        let tint = match self.inventory.equipped_armor {
            Some(ItemType::ArmorRanger) => [0.65, 1.15, 0.72, 1.0],
            Some(ItemType::ArmorPeasant) => [1.15, 0.92, 0.68, 1.0],
            _ => [1.0, 1.0, 1.0, 1.0],
        };
        SkinnedDrawCall {
            model: self.world_matrix(),
            tint,
            bones: self.animator.as_cols_array(),
        }
    }

    pub fn collect_weapon_instance(&self, out: &mut Vec<InstanceRaw>) {
        let Some(weapon) = self.inventory.equipped_weapon else {
            return;
        };
        let hand_world = self.world_matrix() * self.animator.hand_r_local;
        let (scale, offset, color) = match weapon {
            ItemType::Sword => (
                Vec3::new(0.08, 0.78, 0.10),
                Vec3::new(0.0, 0.28, 0.24),
                [0.82, 0.86, 0.94, 0.0],
            ),
            ItemType::Axe => (
                Vec3::new(0.18, 0.68, 0.14),
                Vec3::new(0.0, 0.24, 0.22),
                [0.65, 0.36, 0.24, 0.0],
            ),
            _ => return,
        };
        let local_weapon = Mat4::from_scale_rotation_translation(
            scale,
            Quat::from_rotation_x(1.15),
            offset,
        );
        out.push(InstanceRaw::from_matrix(hand_world * local_weapon, color));
    }
}

impl GameObject for PlayerObject {
    fn get_world_bounds(&self) -> Aabb {
        Aabb::from_center_size(self.pos + Vec3::new(0.0, 0.95, 0.0), Vec3::new(0.8, 1.9, 0.8))
    }
}
