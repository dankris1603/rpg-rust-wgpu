use glam::{Mat4, Quat, Vec3};
use std::fs;
use std::io::{Read, Write};
use std::path::Path;

use crate::audio_system::AudioCue;
use crate::camera::ThirdPersonCamera;
use crate::character_asset::CharacterAsset;
use crate::game_objects::enemy_object::{EnemyCategory, EnemyObject, EnemyState};
use crate::game_objects::game_object::GameObject;
use crate::game_objects::item_object::ItemObject;
use crate::game_objects::nature_object::{LodLevel, NatureKind, NatureObject};
use crate::game_objects::npc_object::{NPCObject, NpcKind, QuestData};
use crate::game_objects::player_object::PlayerObject;
use crate::game_objects::terrain_object::TerrainObject;
use crate::item::ItemType;
use crate::render_culling::Frustum;
use crate::renderer::{InstanceRaw, SkinnedDrawCall};

pub const DEFAULT_LEVEL_PATH: &str = "Assets/level.evlvl1";
const LEVEL_MAGIC: &[u8; 8] = b"EVLVL1\0\0";

#[derive(Clone, Copy, Debug)]
pub struct LodSettings {
    pub high_dist: f32,
    pub medium_dist: f32,
    pub cull_dist: f32,
    pub prop_cull_dist: f32,
    pub show_radii: bool,
}

impl Default for LodSettings {
    fn default() -> Self {
        Self {
            high_dist: 55.0,
            medium_dist: 125.0,
            cull_dist: 260.0,
            prop_cull_dist: 140.0,
            show_radii: false,
        }
    }
}

#[allow(dead_code)]
pub struct Scene {
    pub player: PlayerObject,
    pub terrain: TerrainObject,
    pub nature: Vec<NatureObject>,
    pub enemies: Vec<EnemyObject>,
    pub items: Vec<ItemObject>,
    pub npcs: Vec<NPCObject>,
    pub active_quest: Option<QuestData>,
    pub lod: LodSettings,
    pub minimap_dirty: bool,
    pub elapsed_time: f32,
    pub pending_audio: Vec<AudioCue>,
    footstep_timer: f32,
    static_instances_cache: Vec<InstanceRaw>,
    drop_rng: u32,
}

impl Scene {
    pub fn new() -> Self {
        let mut scene = Self::new_default();
        if Path::new(DEFAULT_LEVEL_PATH).exists() {
            if let Err(e) = scene.load_level_binary(DEFAULT_LEVEL_PATH) {
                log::warn!("Falha ao carregar {}: {} (usando mapa padrao)", DEFAULT_LEVEL_PATH, e);
            } else {
                log::info!("Level carregado de {}", DEFAULT_LEVEL_PATH);
            }
        }
        scene
    }

    pub fn new_default() -> Self {
        let mut terrain = TerrainObject::new();
        terrain.generate_procedural(42, 6.5, 0.018, 4, 6000);

        let mut nature = Vec::with_capacity(2500);
        for i in 0..2500 {
            let angle = (i as f32) * 2.39996;
            let radius = 10.0 + (i as f32).sqrt() * 9.6;
            let x = angle.cos() * radius;
            let z = angle.sin() * radius;
            if x.abs() > terrain.half_size() - 6.0 || z.abs() > terrain.half_size() - 6.0 {
                continue;
            }
            let y = terrain.sample_height(x, z);
            let kind = NatureKind::ALL[i % NatureKind::ALL.len()];
            let yaw = ((i * 73) % 360) as f32 * std::f32::consts::PI / 180.0;
            let scale = 0.75 + ((i * 17) % 6) as f32 * 0.12;
            nature.push(NatureObject::new(kind, Vec3::new(x, y, z), yaw, scale));
        }

        // 600 inimigos distribuídos pelo mapa (nível sobe com a distância do spawn)
        let mut enemies = Vec::with_capacity(600);
        for i in 0..600 {
            let angle = (i as f32) * 2.39996 + 0.7;
            let radius = 12.0 + (i as f32).sqrt() * 19.2;
            let x = angle.cos() * radius;
            let z = angle.sin() * radius;
            if x.abs() > terrain.half_size() - 8.0 || z.abs() > terrain.half_size() - 8.0 {
                continue;
            }
            let y = terrain.sample_height(x, z);
            let pos = Vec3::new(x, y, z);
            let category = match i % 3 {
                0 => EnemyCategory::Blob,
                1 => EnemyCategory::Flying,
                _ => EnemyCategory::Big,
            };
            let level = (1 + (radius / 26.0) as u32).min(20);
            let aggr = 0.25 + ((i * 31) % 75) as f32 / 100.0;
            enemies.push(EnemyObject::new(
                category,
                level,
                pos,
                aggr,
                (i as u32).wrapping_mul(7919).wrapping_add(17),
            ));
        }

        let item_coords = [
            (3.0, 2.5, ItemType::Sword, 0.0),
            (-3.2, 2.5, ItemType::Axe, 1.0),
            (2.2, -3.0, ItemType::Potion, 2.0),
            (3.2, -3.5, ItemType::Potion, 2.7),
            (-2.8, -2.5, ItemType::ArmorRanger, 3.5),
            (0.0, 4.5, ItemType::ArmorPeasant, 4.2),
        ];
        let items = item_coords
            .iter()
            .map(|&(x, z, ty, phase)| {
                ItemObject::new(Vec3::new(x, terrain.sample_height(x, z), z), ty, phase)
            })
            .collect();

        let mut player = PlayerObject::new();
        player.pos.y = terrain.sample_height(player.pos.x, player.pos.z);

        let npcs = Self::default_npcs(&terrain);

        let mut scene = Self {
            player,
            terrain,
            nature,
            enemies,
            items,
            npcs,
            active_quest: None,
            lod: LodSettings::default(),
            minimap_dirty: true,
            elapsed_time: 0.0,
            pending_audio: Vec::with_capacity(16),
            footstep_timer: 0.05,
            static_instances_cache: Vec::with_capacity(2048),
            drop_rng: 1337,
        };
        scene.rebuild_static_cache();
        scene
    }

    fn default_npcs(terrain: &TerrainObject) -> Vec<NPCObject> {
        let spots = [
            (NpcKind::Lyra, 4.5, 4.5, -2.3),
            (NpcKind::Seraphina, -5.0, 4.0, 2.2),
            (NpcKind::Kaelen, 6.0, -4.5, -0.7),
            (NpcKind::Mira, -6.0, -5.0, 0.8),
            (NpcKind::Thalor, 0.0, -6.5, 0.0),
        ];
        spots
            .iter()
            .map(|&(kind, x, z, yaw)| {
                let y = terrain.sample_height(x, z);
                NPCObject::new(kind, Vec3::new(x, y, z), yaw)
            })
            .collect()
    }

    pub fn rebuild_static_cache(&mut self) {
        self.static_instances_cache.clear();
        for prop in &self.nature {
            prop.collect_instances(&mut self.static_instances_cache);
        }
        self.minimap_dirty = true;
    }

    pub fn resnap_entities_to_terrain(&mut self) {
        for prop in &mut self.nature {
            prop.position.y = self.terrain.sample_height(prop.position.x, prop.position.z);
        }
        for enemy in &mut self.enemies {
            enemy.spawn_pos.y = self.terrain.sample_height(enemy.spawn_pos.x, enemy.spawn_pos.z);
            enemy.pos.y = self.terrain.sample_height(enemy.pos.x, enemy.pos.z);
        }
        for item in &mut self.items {
            item.pos.y = self.terrain.sample_height(item.pos.x, item.pos.z);
        }
        for npc in &mut self.npcs {
            npc.pos.y = self.terrain.sample_height(npc.pos.x, npc.pos.z);
        }
        let py = self.terrain.sample_height(self.player.pos.x, self.player.pos.z);
        if self.player.pos.y < py || self.player.on_ground {
            self.player.pos.y = py;
        }
        self.rebuild_static_cache();
    }

    pub fn save_level_binary(&self, path: &str) -> std::io::Result<()> {
        if let Some(parent) = Path::new(path).parent() {
            fs::create_dir_all(parent)?;
        }
        let mut buf = Vec::with_capacity(128 * 1024);
        buf.write_all(LEVEL_MAGIC)?;
        buf.write_all(&(self.terrain.grid_size as u32).to_le_bytes())?;
        buf.write_all(&self.terrain.world_size.to_le_bytes())?;

        for &h in &self.terrain.heights {
            buf.write_all(&h.to_le_bytes())?;
        }

        // Nature / Props
        buf.write_all(&(self.nature.len() as u32).to_le_bytes())?;
        for obj in &self.nature {
            buf.write_all(&[obj.kind as u8])?;
            buf.write_all(&obj.position.x.to_le_bytes())?;
            buf.write_all(&obj.position.y.to_le_bytes())?;
            buf.write_all(&obj.position.z.to_le_bytes())?;
            buf.write_all(&obj.yaw.to_le_bytes())?;
            buf.write_all(&obj.scale.to_le_bytes())?;
        }

        // Enemy Spawns (salva apenas o spawn de cada inimigo e qual inimigo é)
        buf.write_all(&(self.enemies.len() as u32).to_le_bytes())?;
        for enemy in &self.enemies {
            let cat: u8 = match enemy.category {
                EnemyCategory::Flying => 0,
                EnemyCategory::Blob => 1,
                EnemyCategory::Big => 2,
            };
            buf.write_all(&[cat])?;
            buf.write_all(&enemy.level.to_le_bytes())?;
            buf.write_all(&enemy.spawn_pos.x.to_le_bytes())?;
            buf.write_all(&enemy.spawn_pos.y.to_le_bytes())?;
            buf.write_all(&enemy.spawn_pos.z.to_le_bytes())?;
            buf.write_all(&enemy.aggressiveness.to_le_bytes())?;
            buf.write_all(&enemy.rng_seed.to_le_bytes())?;
        }

        // Itens coletáveis
        buf.write_all(&(self.items.len() as u32).to_le_bytes())?;
        for item in &self.items {
            let ty: u8 = match item.item_type {
                ItemType::Sword => 0,
                ItemType::Axe => 1,
                ItemType::Potion => 2,
                ItemType::ArmorRanger => 3,
                ItemType::ArmorPeasant => 4,
            };
            buf.write_all(&[ty])?;
            buf.write_all(&item.pos.x.to_le_bytes())?;
            buf.write_all(&item.pos.y.to_le_bytes())?;
            buf.write_all(&item.pos.z.to_le_bytes())?;
        }

        // NPCs
        buf.write_all(&(self.npcs.len() as u32).to_le_bytes())?;
        for npc in &self.npcs {
            buf.write_all(&[npc.kind as u8])?;
            buf.write_all(&npc.pos.x.to_le_bytes())?;
            buf.write_all(&npc.pos.y.to_le_bytes())?;
            buf.write_all(&npc.pos.z.to_le_bytes())?;
            buf.write_all(&npc.yaw.to_le_bytes())?;
        }

        fs::write(path, buf)
    }

    pub fn load_level_binary(&mut self, path: &str) -> std::io::Result<()> {
        let data = fs::read(path)?;
        let mut cursor = std::io::Cursor::new(&data);

        let mut magic = [0u8; 8];
        cursor.read_exact(&mut magic)?;
        if &magic != LEVEL_MAGIC {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Magic EVLVL1 invalido",
            ));
        }

        let grid_size = read_u32(&mut cursor)? as usize;
        let world_size = read_f32(&mut cursor)?;
        if grid_size != self.terrain.grid_size || (world_size - self.terrain.world_size).abs() > 0.01 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Dimensoes de terreno incompativeis",
            ));
        }

        for h in &mut self.terrain.heights {
            *h = read_f32(&mut cursor)?;
        }
        self.terrain.mark_dirty();

        let nature_count = read_u32(&mut cursor)? as usize;
        let mut nature = Vec::with_capacity(nature_count);
        for _ in 0..nature_count {
            let kind_u8 = read_u8(&mut cursor)?;
            let kind = NatureKind::from_u8(kind_u8).unwrap_or(NatureKind::Rock);
            let x = read_f32(&mut cursor)?;
            let y = read_f32(&mut cursor)?;
            let z = read_f32(&mut cursor)?;
            let yaw = read_f32(&mut cursor)?;
            let scale = read_f32(&mut cursor)?;
            nature.push(NatureObject::new(kind, Vec3::new(x, y, z), yaw, scale));
        }

        let enemy_count = read_u32(&mut cursor)? as usize;
        let mut enemies = Vec::with_capacity(enemy_count);
        for _ in 0..enemy_count {
            let cat = match read_u8(&mut cursor)? {
                0 => EnemyCategory::Flying,
                1 => EnemyCategory::Blob,
                _ => EnemyCategory::Big,
            };
            let level = read_u32(&mut cursor)?;
            let x = read_f32(&mut cursor)?;
            let y = read_f32(&mut cursor)?;
            let z = read_f32(&mut cursor)?;
            let aggr = read_f32(&mut cursor)?;
            let seed = read_u32(&mut cursor)?;
            enemies.push(EnemyObject::new(cat, level, Vec3::new(x, y, z), aggr, seed));
        }

        let item_count = read_u32(&mut cursor)? as usize;
        let mut items = Vec::with_capacity(item_count);
        for i in 0..item_count {
            let ty = match read_u8(&mut cursor)? {
                0 => ItemType::Sword,
                1 => ItemType::Axe,
                2 => ItemType::Potion,
                3 => ItemType::ArmorRanger,
                _ => ItemType::ArmorPeasant,
            };
            let x = read_f32(&mut cursor)?;
            let y = read_f32(&mut cursor)?;
            let z = read_f32(&mut cursor)?;
            items.push(ItemObject::new(Vec3::new(x, y, z), ty, i as f32 * 0.7));
        }

        let mut npcs = Vec::new();
        if let Ok(npc_count) = read_u32(&mut cursor) {
            for _ in 0..(npc_count as usize) {
                let kind = NpcKind::from_u8(read_u8(&mut cursor)?).unwrap_or(NpcKind::Lyra);
                let x = read_f32(&mut cursor)?;
                let y = read_f32(&mut cursor)?;
                let z = read_f32(&mut cursor)?;
                let yaw = read_f32(&mut cursor)?;
                npcs.push(NPCObject::new(kind, Vec3::new(x, y, z), yaw));
            }
        }
        if npcs.is_empty() {
            npcs = Self::default_npcs(&self.terrain);
        }

        self.nature = nature;
        self.enemies = enemies;
        self.items = items;
        self.npcs = npcs;
        self.player.pos.y = self.terrain.sample_height(self.player.pos.x, self.player.pos.z);
        self.rebuild_static_cache();
        Ok(())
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
        self.player.update_movement(
            dt,
            move_dir,
            sprint,
            jump,
            character,
            &self.terrain,
            &self.nature,
        );

        let is_moving = forward_input.abs() > 0.01 || right_input.abs() > 0.01;
        if self.player.on_ground && is_moving {
            self.footstep_timer -= dt;
            if self.footstep_timer <= 0.0 {
                self.pending_audio.push(AudioCue::Footstep);
                self.footstep_timer = if sprint { 0.30 } else { 0.44 };
            }
        } else {
            self.footstep_timer = 0.05;
        }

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
                    if dot > -0.15 {
                        if enemy.take_damage(atk) {
                            self.pending_audio.push(AudioCue::EnemyDeath);
                            gained_xp += enemy.xp_reward();
                            gained_gold += enemy.gold_reward();
                            drops.push((enemy.pos, ItemType::Potion));
                            if let Some(q) = &mut self.active_quest {
                                if enemy.category == q.target_category
                                    && q.current_kills < q.required_kills
                                {
                                    q.current_kills += 1;
                                }
                            }
                        } else {
                            self.pending_audio.push(AudioCue::Hit);
                        }
                    }
                }
            }

            if gained_xp > 0.0 {
                let prev_level = self.player.level;
                self.player.add_xp(gained_xp);
                self.player.gold += gained_gold;
                if self.player.level > prev_level {
                    self.pending_audio.push(AudioCue::LevelUp);
                }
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
                    let drop_y = self.terrain.sample_height(pos.x, pos.z);
                    self.items.push(ItemObject::new(
                        Vec3::new(pos.x, drop_y, pos.z),
                        item,
                        self.elapsed_time,
                    ));
                }
            }
        }

        // Atualiza IA de todos os inimigos e verifica morte do player
        let mut total_damage = 0.0;
        let p_pos = self.player.pos;
        let p_lvl = self.player.level;
        for enemy in &mut self.enemies {
            let prev_state = enemy.state;
            total_damage += enemy.update_ai(dt, p_pos, p_lvl, &self.terrain);
            if prev_state != EnemyState::Chase && enemy.state == EnemyState::Chase {
                self.pending_audio.push(AudioCue::EnemyAlert);
            }
            if prev_state != EnemyState::Attack && enemy.state == EnemyState::Attack {
                self.pending_audio.push(AudioCue::EnemyAttack);
            }
        }

        if total_damage > 0.0 {
            if self.player.take_damage(total_damage) {
                self.pending_audio.push(AudioCue::PlayerDeath);
                let spawn_y = self.terrain.sample_height(0.0, 0.0);
                self.player.respawn(spawn_y);
                for enemy in &mut self.enemies {
                    enemy.reset_to_patrol();
                }
            } else {
                self.pending_audio.push(AudioCue::PlayerHit);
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
        let mut drop_pos = self.player.pos + forward * 1.6;
        drop_pos.y = self.terrain.sample_height(drop_pos.x, drop_pos.z);
        self.items
            .push(ItemObject::new(drop_pos, item_type, self.elapsed_time));
    }

    pub fn nearest_npc(&self) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (i, npc) in self.npcs.iter().enumerate() {
            let d = npc.pos.distance(self.player.pos);
            if d <= 3.2 && best.map_or(true, |(_, bd)| d < bd) {
                best = Some((i, d));
            }
        }
        best.map(|(idx, _)| idx)
    }

    pub fn generate_quest_for_npc(&mut self, npc_idx: usize) -> QuestData {
        let npc_name = self
            .npcs
            .get(npc_idx)
            .map(|n| n.name.clone())
            .unwrap_or_else(|| "Guia".to_string());
        let cats = [
            EnemyCategory::Blob,
            EnemyCategory::Flying,
            EnemyCategory::Big,
        ];
        let r = self.next_drop_rand();
        let target_category = cats[(r * cats.len() as f32) as usize % cats.len()];
        let required_kills = 3 + ((self.next_drop_rand() * 8.0) as u32).min(7);
        let target_level = self.player.level;

        // Procura um inimigo vivo daquela categoria com nível próximo ao do player
        let target_spawn_pos = self
            .enemies
            .iter()
            .filter(|e| {
                e.is_alive()
                    && e.category == target_category
                    && (e.level as i32 - target_level as i32).abs() <= 2
            })
            .min_by(|a, b| {
                a.spawn_pos
                    .distance_squared(self.player.pos)
                    .partial_cmp(&b.spawn_pos.distance_squared(self.player.pos))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .or_else(|| {
                self.enemies
                    .iter()
                    .find(|e| e.is_alive() && e.category == target_category)
            })
            .map(|e| e.spawn_pos);

        let reward_xp = (required_kills as f32) * (35.0 + target_level as f32 * 12.0);
        let reward_gold = required_kills * (12 + target_level * 5);

        QuestData {
            npc_index: npc_idx,
            npc_name,
            target_category,
            target_level,
            required_kills,
            current_kills: 0,
            reward_xp,
            reward_gold,
            target_spawn_pos,
        }
    }

    pub fn accept_quest(&mut self, quest: QuestData) {
        self.active_quest = Some(quest);
    }

    pub fn complete_active_quest(&mut self) -> bool {
        let Some(q) = self.active_quest.take() else {
            return false;
        };
        if !q.is_completed() {
            self.active_quest = Some(q);
            return false;
        }
        self.player.add_xp(q.reward_xp);
        self.player.gold += q.reward_gold;
        true
    }

    pub fn collect_instances(&self, view_proj: Mat4, camera_pos: Vec3, out: &mut Vec<InstanceRaw>) {
        out.clear();
        let frustum = Frustum::from_view_proj(view_proj);

        // Props e árvores com Frustum Culling, Distância e LOD configurável
        for obj in &self.nature {
            let dist = obj.position.distance(camera_pos);
            if !obj.has_collision() && dist > self.lod.prop_cull_dist {
                continue;
            }
            if dist > self.lod.cull_dist {
                continue;
            }
            if !frustum.intersects_aabb(&obj.get_world_bounds()) {
                continue;
            }
            let lod = if dist < self.lod.high_dist {
                LodLevel::High
            } else if dist < self.lod.medium_dist {
                LodLevel::Medium
            } else {
                LodLevel::Billboard
            };
            obj.collect_lod_instances(lod, out);
        }

        // Visualização dos raios de LOD na cena (anéis no terreno ao redor da câmera)
        if self.lod.show_radii {
            let rings = [
                (self.lod.high_dist, [0.20, 0.95, 0.35, 0.0], 48),
                (self.lod.medium_dist, [0.98, 0.78, 0.18, 0.0], 64),
                (self.lod.cull_dist, [0.95, 0.22, 0.22, 0.0], 80),
            ];
            let half = self.terrain.half_size();
            for (r, col, segs) in rings {
                for i in 0..segs {
                    let ang = (i as f32 / segs as f32) * std::f32::consts::TAU;
                    let wx = camera_pos.x + ang.cos() * r;
                    let wz = camera_pos.z + ang.sin() * r;
                    if wx.abs() > half || wz.abs() > half {
                        continue;
                    }
                    let wy = self.terrain.sample_height(wx, wz) + 0.35;
                    out.push(InstanceRaw::from_matrix(
                        Mat4::from_scale_rotation_translation(
                            Vec3::new(1.1, 0.35, 0.45),
                            Quat::from_rotation_y(-ang),
                            Vec3::new(wx, wy, wz),
                        ),
                        col,
                    ));
                }
            }
        }

        // Itens coletáveis (culling de distância + frustum)
        for item in &self.items {
            if item.pos.distance_squared(camera_pos) <= 110.0 * 110.0
                && frustum.intersects_aabb(&item.get_world_bounds())
            {
                item.collect_animated_instance(self.elapsed_time, out);
            }
        }

        // Inimigos (culling de distância + frustum)
        for enemy in &self.enemies {
            if enemy.is_alive()
                && enemy.pos.distance_squared(camera_pos) <= 180.0 * 180.0
                && frustum.intersects_sphere(enemy.pos + Vec3::Y, 2.4)
            {
                enemy.collect_enemy_instances(out);
            }
        }

        // NPCs
        for (idx, npc) in self.npcs.iter().enumerate() {
            if npc.pos.distance_squared(camera_pos) <= 180.0 * 180.0
                && frustum.intersects_sphere(npc.pos + Vec3::Y, 2.2)
            {
                let has_marker = self
                    .active_quest
                    .as_ref()
                    .map_or(true, |q| q.npc_index == idx && q.is_completed());
                npc.collect_npc_instances(self.elapsed_time, has_marker, out);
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

fn read_u8(r: &mut impl Read) -> std::io::Result<u8> {
    let mut b = [0u8; 1];
    r.read_exact(&mut b)?;
    Ok(b[0])
}

fn read_u32(r: &mut impl Read) -> std::io::Result<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

fn read_f32(r: &mut impl Read) -> std::io::Result<f32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(f32::from_le_bytes(b))
}
