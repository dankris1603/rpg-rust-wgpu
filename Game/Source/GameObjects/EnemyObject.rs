use glam::{Mat4, Quat, Vec3};

use crate::renderer::InstanceRaw;
use super::game_object::{Aabb, GameObject};
use super::terrain_object::TerrainObject;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyCategory {
    Flying,
    Blob,
    Big,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyState {
    PatrolIdle,
    PatrolMove,
    Chase,
    AttackPause,
    Attack,
    Dead,
}

pub struct EnemyObject {
    pub name: &'static str,
    pub category: EnemyCategory,
    pub level: u32,
    pub hp: f32,
    pub max_hp: f32,
    pub attack: f32,
    pub aggressiveness: f32, // 0.0 .. 1.0
    pub patrol_radius: f32,

    pub spawn_pos: Vec3,
    pub pos: Vec3,
    pub yaw: f32,
    pub state: EnemyState,
    pub provoked: bool,

    state_timer: f32,
    patrol_target: Vec3,
    anim_phase: f32,
    hit_flash: f32,
    pub rng_seed: u32,
    attack_dealt: bool,
}

impl EnemyObject {
    pub fn new(
        category: EnemyCategory,
        level: u32,
        spawn_pos: Vec3,
        aggressiveness: f32,
        rng_seed: u32,
    ) -> Self {
        let (name, base_hp, base_atk) = match category {
            EnemyCategory::Flying => ("Morcego Sombrio", 30.0, 6.0),
            EnemyCategory::Blob => ("Slime Acido", 45.0, 8.0),
            EnemyCategory::Big => ("Golem de Pedra", 85.0, 14.0),
        };
        let scale = 1.0 + (level as f32 - 1.0) * 0.25;
        let max_hp = (base_hp * scale).round();
        let attack = (base_atk * (1.0 + (level as f32 - 1.0) * 0.18)).round();

        Self {
            name,
            category,
            level,
            hp: max_hp,
            max_hp,
            attack,
            aggressiveness: aggressiveness.clamp(0.1, 1.0),
            patrol_radius: 7.0,
            spawn_pos,
            pos: spawn_pos,
            yaw: (rng_seed as f32) * 0.7,
            state: EnemyState::PatrolIdle,
            provoked: false,
            state_timer: 0.5 + ((rng_seed % 20) as f32) * 0.1,
            patrol_target: spawn_pos,
            anim_phase: (rng_seed as f32) * 0.37,
            hit_flash: 0.0,
            rng_seed,
            attack_dealt: false,
        }
    }

    fn next_rand(&mut self) -> f32 {
        self.rng_seed = self
            .rng_seed
            .wrapping_mul(1664525)
            .wrapping_add(1013904223);
        ((self.rng_seed >> 8) as f32) / ((u32::MAX >> 8) as f32)
    }

    pub fn is_alive(&self) -> bool {
        self.state != EnemyState::Dead
    }

    pub fn take_damage(&mut self, amount: f32) -> bool {
        if !self.is_alive() {
            return false;
        }
        self.hp = (self.hp - amount).max(0.0);
        self.hit_flash = 0.18;
        self.provoked = true;
        if self.hp <= 0.0 {
            self.state = EnemyState::Dead;
            return true;
        }
        if matches!(self.state, EnemyState::PatrolIdle | EnemyState::PatrolMove) {
            self.state = EnemyState::Chase;
        }
        false
    }

    pub fn reset_to_patrol(&mut self) {
        self.pos = self.spawn_pos;
        self.hp = self.max_hp;
        self.provoked = false;
        self.hit_flash = 0.0;
        self.state = EnemyState::PatrolIdle;
        self.state_timer = 1.0;
    }

    pub fn xp_reward(&self) -> f32 {
        let mult = match self.category {
            EnemyCategory::Flying => 22.0,
            EnemyCategory::Blob => 28.0,
            EnemyCategory::Big => 50.0,
        };
        mult * (1.0 + (self.level as f32 - 1.0) * 0.3)
    }

    pub fn gold_reward(&self) -> u32 {
        let base = match self.category {
            EnemyCategory::Flying => 5,
            EnemyCategory::Blob => 8,
            EnemyCategory::Big => 18,
        };
        base + self.level * 3
    }

    /// Atualiza IA e retorna dano causado ao player neste frame (se houver)
    pub fn update_ai(
        &mut self,
        dt: f32,
        player_pos: Vec3,
        player_level: u32,
        terrain: &TerrainObject,
    ) -> f32 {
        if !self.is_alive() {
            return 0.0;
        }

        if self.hit_flash > 0.0 {
            self.hit_flash = (self.hit_flash - dt).max(0.0);
        }

        let to_player = player_pos - self.pos;
        let dist_player = Vec3::new(to_player.x, 0.0, to_player.z).length();
        let can_aggro = player_level < self.level + 5 || self.provoked;

        let detect_range = 14.0;
        let attack_range = match self.category {
            EnemyCategory::Big => 2.5,
            _ => 2.0,
        };
        let chase_speed = match self.category {
            EnemyCategory::Flying => 5.6,
            EnemyCategory::Blob => 4.2,
            EnemyCategory::Big => 3.5,
        };
        let patrol_speed = chase_speed * 0.48;

        let mut damage_to_player = 0.0;

        match self.state {
            EnemyState::PatrolIdle => {
                self.anim_phase += dt * 2.0;
                if can_aggro && dist_player < detect_range {
                    self.state = EnemyState::Chase;
                    return 0.0;
                }
                self.state_timer -= dt;
                if self.state_timer <= 0.0 {
                    let angle = self.next_rand() * std::f32::consts::TAU;
                    let r = 2.0 + self.next_rand() * (self.patrol_radius - 2.0);
                    self.patrol_target =
                        self.spawn_pos + Vec3::new(angle.cos() * r, 0.0, angle.sin() * r);
                    self.state = EnemyState::PatrolMove;
                }
            }
            EnemyState::PatrolMove => {
                self.anim_phase += dt * 4.5;
                if can_aggro && dist_player < detect_range {
                    self.state = EnemyState::Chase;
                    return 0.0;
                }
                let diff = self.patrol_target - self.pos;
                let flat = Vec3::new(diff.x, 0.0, diff.z);
                let d = flat.length();
                if d < 0.35 {
                    self.state = EnemyState::PatrolIdle;
                    self.state_timer = 1.0 + self.next_rand() * 1.2;
                } else {
                    let dir = flat / d;
                    self.pos += dir * patrol_speed * dt;
                    self.yaw = dir.x.atan2(dir.z);
                }
            }
            EnemyState::Chase => {
                self.anim_phase += dt * 7.5;
                if !can_aggro || dist_player > detect_range * 1.75 {
                    self.provoked = false;
                    self.state = EnemyState::PatrolIdle;
                    self.state_timer = 1.0;
                    return 0.0;
                }
                if dist_player <= attack_range {
                    self.state = EnemyState::AttackPause;
                    // Inimigos mais agressivos pausam menos antes de atacar
                    let pause_base = 1.15 - self.aggressiveness * 0.85;
                    self.state_timer = (pause_base + self.next_rand() * 0.45).max(0.18);
                } else {
                    let dir = Vec3::new(to_player.x, 0.0, to_player.z).normalize_or_zero();
                    self.pos += dir * chase_speed * dt;
                    self.yaw = dir.x.atan2(dir.z);
                }
            }
            EnemyState::AttackPause => {
                self.anim_phase += dt * 2.5;
                let dir = Vec3::new(to_player.x, 0.0, to_player.z).normalize_or_zero();
                if dir.length_squared() > 0.001 {
                    self.yaw = dir.x.atan2(dir.z);
                }
                if dist_player > attack_range + 0.8 {
                    self.state = EnemyState::Chase;
                    return 0.0;
                }
                self.state_timer -= dt;
                if self.state_timer <= 0.0 {
                    self.state = EnemyState::Attack;
                    self.state_timer = 0.40;
                    self.attack_dealt = false;
                }
            }
            EnemyState::Attack => {
                self.anim_phase += dt * 12.0;
                self.state_timer -= dt;
                if !self.attack_dealt && self.state_timer <= 0.22 {
                    self.attack_dealt = true;
                    if dist_player <= attack_range + 0.7 {
                        damage_to_player = self.attack;
                    }
                }
                if self.state_timer <= 0.0 {
                    self.state = EnemyState::AttackPause;
                    let pause_base = 1.25 - self.aggressiveness * 0.85;
                    self.state_timer = (pause_base + self.next_rand() * 0.5).max(0.2);
                }
            }
            EnemyState::Dead => {}
        }

        self.pos.y = terrain.sample_height(self.pos.x, self.pos.z);

        damage_to_player
    }

    pub fn head_world_pos(&self) -> Vec3 {
        let h = match self.category {
            EnemyCategory::Flying => 2.35,
            EnemyCategory::Blob => 1.25,
            EnemyCategory::Big => 2.75,
        };
        self.pos + Vec3::new(0.0, h, 0.0)
    }

    pub fn collect_enemy_instances(&self, out: &mut Vec<InstanceRaw>) {
        if !self.is_alive() {
            return;
        }
        let flash = if self.hit_flash > 0.0 {
            [1.6, 0.35, 0.35, 0.0]
        } else {
            [1.0, 1.0, 1.0, 0.0]
        };
        let rot = Quat::from_rotation_y(self.yaw);
        let lunge = if self.state == EnemyState::Attack {
            0.35 * (1.0 - (self.state_timer / 0.40)).sin()
        } else {
            0.0
        };
        let forward = rot * Vec3::Z * lunge;

        match self.category {
            EnemyCategory::Flying => {
                let hover = 1.55 + self.anim_phase.sin() * 0.25;
                let base_pos = self.pos + Vec3::new(0.0, hover, 0.0) + forward;
                let body_col = [0.42 * flash[0], 0.24 * flash[1], 0.58 * flash[2], 0.0];
                out.push(InstanceRaw::from_matrix(
                    Mat4::from_scale_rotation_translation(
                        Vec3::new(0.65, 0.55, 0.85),
                        rot,
                        base_pos,
                    ),
                    body_col,
                ));
                // Asas batendo
                let flap = (self.anim_phase * 2.2).sin() * 0.55;
                let wing_col = [0.28 * flash[0], 0.16 * flash[1], 0.40 * flash[2], 0.0];
                for side in [-1.0_f32, 1.0] {
                    let wing_rot = rot * Quat::from_rotation_z(side * flap);
                    let offset = rot * Vec3::new(side * 0.65, 0.1, 0.0);
                    out.push(InstanceRaw::from_matrix(
                        Mat4::from_scale_rotation_translation(
                            Vec3::new(0.75, 0.10, 0.45),
                            wing_rot,
                            base_pos + offset,
                        ),
                        wing_col,
                    ));
                }
            }
            EnemyCategory::Blob => {
                let bounce = (self.anim_phase.sin().abs()) * 0.28;
                let squash = 1.0 - bounce * 0.45;
                let base_pos = self.pos + Vec3::new(0.0, 0.45 * squash + bounce, 0.0) + forward;
                let body_col = [0.20 * flash[0], 0.78 * flash[1], 0.44 * flash[2], 0.0];
                out.push(InstanceRaw::from_matrix(
                    Mat4::from_scale_rotation_translation(
                        Vec3::new(0.95 / squash, 0.85 * squash, 0.95 / squash),
                        rot,
                        base_pos,
                    ),
                    body_col,
                ));
            }
            EnemyCategory::Big => {
                let stomp = (self.anim_phase.sin().abs()) * 0.10;
                let base_pos = self.pos + Vec3::new(0.0, 1.15 + stomp, 0.0) + forward;
                let body_col = [0.54 * flash[0], 0.34 * flash[1], 0.30 * flash[2], 0.0];
                // Tronco largo
                out.push(InstanceRaw::from_matrix(
                    Mat4::from_scale_rotation_translation(
                        Vec3::new(1.35, 1.45, 0.95),
                        rot,
                        base_pos,
                    ),
                    body_col,
                ));
                // Cabeça
                out.push(InstanceRaw::from_matrix(
                    Mat4::from_scale_rotation_translation(
                        Vec3::new(0.65, 0.55, 0.65),
                        rot,
                        base_pos + Vec3::new(0.0, 0.95, 0.0),
                    ),
                    [0.68 * flash[0], 0.42 * flash[1], 0.35 * flash[2], 0.0],
                ));
            }
        }
    }
}

impl GameObject for EnemyObject {
    fn get_world_bounds(&self) -> Aabb {
        Aabb::from_center_size(self.pos + Vec3::new(0.0, 0.9, 0.0), Vec3::splat(1.4))
    }
}
