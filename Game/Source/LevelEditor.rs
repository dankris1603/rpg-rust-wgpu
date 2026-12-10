use glam::{Mat4, Quat, Vec3, Vec4};

use crate::game_objects::enemy_object::{EnemyCategory, EnemyObject};
use crate::game_objects::item_object::ItemObject;
use crate::game_objects::nature_object::{NatureKind, NatureObject};
use crate::game_objects::npc_object::{NPCObject, NpcKind};
use crate::item::ItemType;
use crate::renderer::{InstanceRaw, PostProcessSettings};
use crate::scene::{LodSettings, Scene, DEFAULT_LEVEL_PATH};
use crate::user_interface::{uistyle, UiDrawList, UiInput};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorTool {
    Terrain,
    Props,
    Enemies,
    Items,
    Npcs,
    Lod,
    Graphics,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextTarget {
    Prop(NatureKind),
    Enemy(EnemyCategory),
    Item(ItemType),
    Npc(NpcKind),
}

pub struct ContextMenuState {
    pub target: ContextTarget,
    pub x: f32,
    pub y: f32,
    pub spawn_radius: f32,
    pub spawn_count: f32,
}

pub struct LevelEditor {
    pub active: bool,
    pub tool: EditorTool,

    // Free camera
    pub cam_pos: Vec3,
    pub cam_yaw: f32,
    pub cam_pitch: f32,

    // Terrain brush & procedural params
    pub brush_radius: f32,
    pub brush_strength: f32,
    pub proc_seed: f32,
    pub proc_amplitude: f32,
    pub proc_frequency: f32,
    pub proc_octaves: f32,
    pub proc_erosion: f32,

    // Selection states
    pub selected_prop: NatureKind,
    pub prop_scale: f32,
    pub tree_distribute_count: f32,
    pub selected_enemy: EnemyCategory,
    pub enemy_level: f32,
    pub mob_distribute_count: f32,
    pub selected_item: ItemType,
    pub selected_npc: NpcKind,

    // Hover & context menu
    pub hover_hit: Option<Vec3>,
    pub context_menu: Option<ContextMenuState>,
    pub confirm_distribute: bool,
    pub status_msg: String,
    pub status_timer: f32,

    rng: u32,
}

impl LevelEditor {
    pub fn new() -> Self {
        Self {
            active: false,
            tool: EditorTool::Terrain,
            cam_pos: Vec3::new(0.0, 18.0, 24.0),
            cam_yaw: 0.0,
            cam_pitch: -0.5,
            brush_radius: 10.0,
            brush_strength: 0.45,
            proc_seed: 42.0,
            proc_amplitude: 7.5,
            proc_frequency: 0.018,
            proc_octaves: 4.0,
            proc_erosion: 8000.0,
            selected_prop: NatureKind::PineTree,
            prop_scale: 1.0,
            tree_distribute_count: 2500.0,
            selected_enemy: EnemyCategory::Blob,
            enemy_level: 1.0,
            mob_distribute_count: 600.0,
            selected_item: ItemType::Potion,
            selected_npc: NpcKind::Lyra,
            hover_hit: None,
            context_menu: None,
            confirm_distribute: false,
            status_msg: String::new(),
            status_timer: 0.0,
            rng: 98765,
        }
    }

    #[allow(dead_code)]
    pub fn toggle(&mut self, scene: &mut Scene, player_pos: Vec3) {
        if self.active {
            if let Err(e) = scene.save_level_binary(DEFAULT_LEVEL_PATH) {
                log::error!("Erro ao salvar level: {}", e);
            } else {
                log::info!("Level salvo em {}", DEFAULT_LEVEL_PATH);
            }
            self.active = false;
            self.context_menu = None;
            self.confirm_distribute = false;
        } else {
            self.active = true;
            self.cam_pos = player_pos + Vec3::new(0.0, 14.0, 18.0);
            self.cam_yaw = 0.0;
            self.cam_pitch = -0.55;
            self.set_status("Editor F1 ativo (salva ao sair)");
        }
    }

    pub fn set_status(&mut self, msg: &str) {
        self.status_msg = msg.to_string();
        self.status_timer = 3.0;
    }

    pub fn panel_rect(&self, screen_h: f32) -> (f32, f32, f32, f32) {
        (14.0, 14.0, 324.0, (screen_h - 28.0).min(680.0))
    }

    pub fn is_mouse_over_ui(&self, mx: f32, my: f32, screen_h: f32) -> bool {
        let (px, py, pw, ph) = self.panel_rect(screen_h);
        if mx >= px && mx <= px + pw && my >= py && my <= py + ph {
            return true;
        }
        if let Some(ctx) = &self.context_menu {
            if mx >= ctx.x && mx <= ctx.x + 210.0 && my >= ctx.y && my <= ctx.y + 185.0 {
                return true;
            }
        }
        false
    }

    pub fn forward(&self) -> Vec3 {
        let cp = self.cam_pitch.cos();
        Vec3::new(
            -self.cam_yaw.sin() * cp,
            self.cam_pitch.sin(),
            -self.cam_yaw.cos() * cp,
        )
        .normalize_or_zero()
    }

    pub fn right(&self) -> Vec3 {
        Vec3::new(self.cam_yaw.cos(), 0.0, -self.cam_yaw.sin()).normalize_or_zero()
    }

    pub fn update_free_cam(&mut self, dt: f32, fwd: f32, right: f32, up: f32, fast: bool) {
        if self.status_timer > 0.0 {
            self.status_timer = (self.status_timer - dt).max(0.0);
        }
        let speed = if fast { 48.0 } else { 20.0 };
        let move_vec = self.forward() * fwd + self.right() * right + Vec3::Y * up;
        if move_vec.length_squared() > 0.001 {
            self.cam_pos += move_vec.normalize() * speed * dt;
            self.cam_pos.y = self.cam_pos.y.clamp(-15.0, 180.0);
        }
    }

    pub fn rotate_free_cam(&mut self, dx: f32, dy: f32, sensitivity: f32) {
        self.cam_yaw += dx * sensitivity;
        self.cam_pitch = (self.cam_pitch - dy * sensitivity).clamp(-1.45, 1.45);
    }

    pub fn view_proj_matrix(&self, aspect: f32) -> Mat4 {
        let view = Mat4::look_at_rh(self.cam_pos, self.cam_pos + self.forward(), Vec3::Y);
        let proj = Mat4::perspective_rh(60.0_f32.to_radians(), aspect, 0.2, 600.0);
        proj * view
    }

    pub fn update_hover(
        &mut self,
        mouse_x: f32,
        mouse_y: f32,
        screen_w: f32,
        screen_h: f32,
        view_proj: Mat4,
        scene: &Scene,
    ) {
        if self.is_mouse_over_ui(mouse_x, mouse_y, screen_h) {
            self.hover_hit = None;
            return;
        }
        let ndc_x = (mouse_x / screen_w) * 2.0 - 1.0;
        let ndc_y = 1.0 - (mouse_y / screen_h) * 2.0;
        let inv_vp = view_proj.inverse();
        let near = inv_vp * Vec4::new(ndc_x, ndc_y, 0.0, 1.0);
        let far = inv_vp * Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
        let near_p = near.truncate() / near.w;
        let far_p = far.truncate() / far.w;
        let dir = (far_p - near_p).normalize_or_zero();
        self.hover_hit = scene.terrain.raycast(near_p, dir);
    }

    fn next_rand(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.rng >> 8) as f32) / ((u32::MAX >> 8) as f32)
    }

    /// Aplica ação no mundo ao clicar ou segurar botão esquerdo fora da UI
    pub fn handle_world_action(
        &mut self,
        scene: &mut Scene,
        clicked: bool,
        held: bool,
        ctrl_held: bool,
        dt: f32,
    ) {
        let Some(hit) = self.hover_hit else {
            return;
        };

        match self.tool {
            EditorTool::Terrain => {
                if held || clicked {
                    let amount = self.brush_strength * (dt * 24.0).max(0.25);
                    scene
                        .terrain
                        .apply_brush(hit.x, hit.z, self.brush_radius, amount, !ctrl_held);
                    scene.resnap_entities_to_terrain();
                }
            }
            EditorTool::Props => {
                if clicked {
                    if ctrl_held {
                        if let Some((idx, _)) = scene
                            .nature
                            .iter()
                            .enumerate()
                            .filter(|(_, o)| {
                                Vec3::new(o.position.x - hit.x, 0.0, o.position.z - hit.z)
                                    .length()
                                    <= 3.5
                            })
                            .min_by(|(_, a), (_, b)| {
                                a.position
                                    .distance_squared(hit)
                                    .partial_cmp(&b.position.distance_squared(hit))
                                    .unwrap_or(std::cmp::Ordering::Equal)
                            })
                        {
                            scene.nature.remove(idx);
                            scene.rebuild_static_cache();
                            self.set_status("Prop removido");
                        }
                    } else {
                        let yaw = self.next_rand() * std::f32::consts::TAU;
                        scene.nature.push(NatureObject::new(
                            self.selected_prop,
                            hit,
                            yaw,
                            self.prop_scale,
                        ));
                        scene.rebuild_static_cache();
                    }
                }
            }
            EditorTool::Enemies => {
                if clicked {
                    if ctrl_held {
                        if let Some((idx, _)) = scene
                            .enemies
                            .iter()
                            .enumerate()
                            .filter(|(_, e)| {
                                Vec3::new(e.spawn_pos.x - hit.x, 0.0, e.spawn_pos.z - hit.z)
                                    .length()
                                    <= 4.0
                            })
                            .min_by(|(_, a), (_, b)| {
                                a.spawn_pos
                                    .distance_squared(hit)
                                    .partial_cmp(&b.spawn_pos.distance_squared(hit))
                                    .unwrap_or(std::cmp::Ordering::Equal)
                            })
                        {
                            scene.enemies.remove(idx);
                            self.set_status("Spawn de inimigo removido");
                        }
                    } else {
                        let lvl = self.enemy_level.round().clamp(1.0, 20.0) as u32;
                        let seed = self.rng;
                        self.next_rand();
                        scene.enemies.push(EnemyObject::new(
                            self.selected_enemy,
                            lvl,
                            hit,
                            0.55,
                            seed,
                        ));
                    }
                }
            }
            EditorTool::Items => {
                if clicked {
                    if ctrl_held {
                        if let Some((idx, _)) = scene
                            .items
                            .iter()
                            .enumerate()
                            .filter(|(_, it)| {
                                Vec3::new(it.pos.x - hit.x, 0.0, it.pos.z - hit.z).length() <= 3.0
                            })
                            .min_by(|(_, a), (_, b)| {
                                a.pos
                                    .distance_squared(hit)
                                    .partial_cmp(&b.pos.distance_squared(hit))
                                    .unwrap_or(std::cmp::Ordering::Equal)
                            })
                        {
                            scene.items.remove(idx);
                            self.set_status("Item removido");
                        }
                    } else {
                        scene
                            .items
                            .push(ItemObject::new(hit, self.selected_item, scene.elapsed_time));
                    }
                }
            }
            EditorTool::Npcs => {
                if clicked {
                    if ctrl_held {
                        if let Some((idx, _)) = scene
                            .npcs
                            .iter()
                            .enumerate()
                            .filter(|(_, n)| {
                                Vec3::new(n.pos.x - hit.x, 0.0, n.pos.z - hit.z).length() <= 3.2
                            })
                            .min_by(|(_, a), (_, b)| {
                                a.pos
                                    .distance_squared(hit)
                                    .partial_cmp(&b.pos.distance_squared(hit))
                                    .unwrap_or(std::cmp::Ordering::Equal)
                            })
                        {
                            scene.npcs.remove(idx);
                            self.set_status("NPC removido");
                        }
                    } else {
                        let yaw = self.next_rand() * std::f32::consts::TAU;
                        scene.npcs.push(NPCObject::new(self.selected_npc, hit, yaw));
                    }
                }
            }
            EditorTool::Lod => {}
            EditorTool::Graphics => {}
        }
    }

    pub fn collect_world_overlays(&self, scene: &Scene, ctrl_held: bool, out: &mut Vec<InstanceRaw>) {
        if !self.active {
            return;
        }

        // Marcadores de spawn de inimigos próximos à câmera do editor
        for enemy in &scene.enemies {
            if enemy.spawn_pos.distance_squared(self.cam_pos) > 130.0 * 130.0 {
                continue;
            }
            let color = match enemy.category {
                EnemyCategory::Flying => [0.65, 0.30, 0.95, 0.0],
                EnemyCategory::Blob => [0.25, 0.95, 0.45, 0.0],
                EnemyCategory::Big => [0.95, 0.30, 0.25, 0.0],
            };
            out.push(InstanceRaw::from_matrix(
                Mat4::from_scale_rotation_translation(
                    Vec3::new(0.22, 3.2, 0.22),
                    Quat::IDENTITY,
                    enemy.spawn_pos + Vec3::new(0.0, 1.6, 0.0),
                ),
                color,
            ));
        }

        let Some(hit) = self.hover_hit else {
            return;
        };

        match self.tool {
            EditorTool::Terrain => {
                let segments = 24;
                let ring_color = if ctrl_held {
                    [0.95, 0.25, 0.25, 0.0]
                } else {
                    [0.25, 0.95, 0.45, 0.0]
                };
                for i in 0..segments {
                    let ang = (i as f32 / segments as f32) * std::f32::consts::TAU;
                    let wx = hit.x + ang.cos() * self.brush_radius;
                    let wz = hit.z + ang.sin() * self.brush_radius;
                    let wy = scene.terrain.sample_height(wx, wz) + 0.22;
                    out.push(InstanceRaw::from_matrix(
                        Mat4::from_scale_rotation_translation(
                            Vec3::new(0.45, 0.25, 0.45),
                            Quat::from_rotation_y(-ang),
                            Vec3::new(wx, wy, wz),
                        ),
                        ring_color,
                    ));
                }
            }
            EditorTool::Props => {
                let preview = NatureObject::new(self.selected_prop, hit, 0.0, self.prop_scale);
                preview.collect_preview_instances(Some([0.45, 0.95, 0.85, 0.0]), out);
            }
            EditorTool::Enemies => {
                out.push(InstanceRaw::from_matrix(
                    Mat4::from_scale_rotation_translation(
                        Vec3::new(0.8, 1.8, 0.8),
                        Quat::IDENTITY,
                        hit + Vec3::new(0.0, 0.9, 0.0),
                    ),
                    [0.95, 0.65, 0.20, 0.0],
                ));
            }
            EditorTool::Items => {
                let c = self.selected_item.color();
                out.push(InstanceRaw::from_matrix(
                    Mat4::from_scale_rotation_translation(
                        Vec3::new(0.45, 0.65, 0.45),
                        Quat::IDENTITY,
                        hit + Vec3::new(0.0, 0.4, 0.0),
                    ),
                    [c[0], c[1], c[2], 0.0],
                ));
            }
            EditorTool::Npcs => {
                let c = self.selected_npc.outfit_color();
                out.push(InstanceRaw::from_matrix(
                    Mat4::from_scale_rotation_translation(
                        Vec3::new(0.65, 1.85, 0.45),
                        Quat::IDENTITY,
                        hit + Vec3::new(0.0, 0.92, 0.0),
                    ),
                    [c[0], c[1], c[2], 0.0],
                ));
            }
            EditorTool::Lod => {}
            EditorTool::Graphics => {}
        }
    }

    pub fn draw_ui(
        &mut self,
        ui: &mut UiDrawList,
        input: &UiInput,
        screen_w: f32,
        screen_h: f32,
        scene: &mut Scene,
        post: &mut PostProcessSettings,
    ) {
        let (px, py, pw, ph) = self.panel_rect(screen_h);
        ui.panel(px, py, pw, ph);

        ui.text(px + 12.0, py + 10.0, 2.0, uistyle::ACCENT, "LEVEL EDITOR (F1)");
        ui.text(
            px + 12.0,
            py + 28.0,
            1.3,
            uistyle::MUTED_TEXT,
            "RMB+WASD: Voar | Ctrl: Remover/Baixar",
        );

        let (save_clicked, _) =
            ui.compact_button(px + 12.0, py + 44.0, 128.0, 24.0, "Salvar Level", false, input);
        if save_clicked {
            if let Err(e) = scene.save_level_binary(DEFAULT_LEVEL_PATH) {
                self.set_status(&format!("Erro: {}", e));
            } else {
                self.set_status("Salvo em EVLVL1!");
            }
        }
        let (load_clicked, _) =
            ui.compact_button(px + 148.0, py + 44.0, 128.0, 24.0, "Recarregar", false, input);
        if load_clicked {
            if let Err(e) = scene.load_level_binary(DEFAULT_LEVEL_PATH) {
                self.set_status(&format!("Sem save: {}", e));
            } else {
                self.set_status("Level recarregado!");
            }
        }

        // Abas de ferramentas
        let tabs = [
            (EditorTool::Terrain, "Terr"),
            (EditorTool::Props, "Props"),
            (EditorTool::Enemies, "Mobs"),
            (EditorTool::Items, "Itens"),
            (EditorTool::Npcs, "NPCs"),
            (EditorTool::Lod, "LOD"),
            (EditorTool::Graphics, "Graf"),
        ];
        let tab_w = (pw - 24.0 - 24.0) / 7.0;
        let tab_y = py + 74.0;
        for (i, (tool, label)) in tabs.iter().enumerate() {
            let tx = px + 12.0 + i as f32 * (tab_w + 4.0);
            let (clicked, _) =
                ui.compact_button(tx, tab_y, tab_w, 26.0, label, self.tool == *tool, input);
            if clicked {
                self.tool = *tool;
                self.context_menu = None;
                self.confirm_distribute = false;
            }
        }

        let mut cy = tab_y + 36.0;
        let cw = pw - 24.0;
        let cx = px + 12.0;

        match self.tool {
            EditorTool::Terrain => {
                ui.text(cx, cy, 1.6, uistyle::ACCENT, "BRUSH (Scroll = Raio)");
                cy += 20.0;
                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Raio: {:.1}m", self.brush_radius),
                    &mut self.brush_radius,
                    2.0,
                    40.0,
                    input,
                );
                cy += 38.0;
                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Forca: {:.2}", self.brush_strength),
                    &mut self.brush_strength,
                    0.05,
                    1.50,
                    input,
                );
                cy += 44.0;

                ui.rect(cx, cy, cw, 1.5, uistyle::BORDER);
                cy += 10.0;
                ui.text(cx, cy, 1.6, uistyle::ACCENT, "GERACAO PROCEDURAL");
                cy += 20.0;

                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Seed: {:.0}", self.proc_seed),
                    &mut self.proc_seed,
                    1.0,
                    999.0,
                    input,
                );
                cy += 36.0;
                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Amplitude: {:.1}m", self.proc_amplitude),
                    &mut self.proc_amplitude,
                    1.0,
                    24.0,
                    input,
                );
                cy += 36.0;
                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Frequencia: {:.3}", self.proc_frequency),
                    &mut self.proc_frequency,
                    0.005,
                    0.050,
                    input,
                );
                cy += 36.0;
                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Oitavas: {:.0}", self.proc_octaves),
                    &mut self.proc_octaves,
                    1.0,
                    7.0,
                    input,
                );
                cy += 36.0;
                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Erosao (Gotas): {:.0}", self.proc_erosion),
                    &mut self.proc_erosion,
                    0.0,
                    20000.0,
                    input,
                );
                cy += 40.0;

                let (gen_clicked, _) =
                    ui.compact_button(cx, cy, cw, 34.0, "GERAR TERRENO", false, input);
                if gen_clicked {
                    scene.terrain.generate_procedural(
                        self.proc_seed as u32,
                        self.proc_amplitude,
                        self.proc_frequency,
                        self.proc_octaves.round() as u32,
                        self.proc_erosion.round() as u32,
                    );
                    scene.resnap_entities_to_terrain();
                    self.set_status("Terreno gerado + erodido!");
                }
                cy += 40.0;

                let half_w = (cw - 8.0) * 0.5;
                let (erode_clicked, _) =
                    ui.compact_button(cx, cy, half_w, 26.0, "Aplicar Erosao", false, input);
                if erode_clicked {
                    scene
                        .terrain
                        .apply_erosion(self.proc_erosion.round().max(1000.0) as u32, self.proc_seed as u32);
                    scene.resnap_entities_to_terrain();
                    self.set_status("Erosao aplicada!");
                }
                let (flat_clicked, _) =
                    ui.compact_button(cx + half_w + 8.0, cy, half_w, 26.0, "Reset Plano", false, input);
                if flat_clicked {
                    scene.terrain.reset_flat();
                    scene.resnap_entities_to_terrain();
                    self.set_status("Terreno plano!");
                }
            }
            EditorTool::Props => {
                ui.text(cx, cy, 1.5, uistyle::MUTED_TEXT, "RMB na lista = Opcoes");
                cy += 18.0;
                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Escala: {:.2}x", self.prop_scale),
                    &mut self.prop_scale,
                    0.5,
                    2.4,
                    input,
                );
                cy += 38.0;

                for kind in NatureKind::ALL {
                    let tag = if kind.has_collision() { "[COL]" } else { "" };
                    let label = format!("{} {}", kind.label(), tag);
                    ui.rect(cx + 4.0, cy + 4.0, 16.0, 16.0, kind.preview_color());
                    let (lmb, rmb) = ui.compact_button(
                        cx + 24.0,
                        cy,
                        cw - 24.0,
                        24.0,
                        &label,
                        self.selected_prop == kind,
                        input,
                    );
                    if lmb {
                        self.selected_prop = kind;
                    }
                    if rmb {
                        self.selected_prop = kind;
                        self.context_menu = Some(ContextMenuState {
                            target: ContextTarget::Prop(kind),
                            x: input.mouse_x,
                            y: input.mouse_y,
                            spawn_radius: 25.0,
                            spawn_count: 15.0,
                        });
                    }
                    cy += 27.0;
                }

                cy += 6.0;
                ui.rect(cx, cy, cw, 1.5, uistyle::BORDER);
                cy += 8.0;

                let map_area = scene.terrain.world_size * scene.terrain.world_size;
                let max_trees = (map_area / 80.0).clamp(500.0, 12500.0);
                self.tree_distribute_count = self.tree_distribute_count.clamp(20.0, max_trees);
                let tree_qtd = self.tree_distribute_count.round() as u32;
                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Qtd Arvores: {} (max {:.0})", tree_qtd, max_trees),
                    &mut self.tree_distribute_count,
                    20.0,
                    max_trees,
                    input,
                );
                cy += 36.0;

                let half_w = (cw - 8.0) * 0.5;
                let (dist_trees, _) =
                    ui.compact_button(cx, cy, half_w + 30.0, 26.0, "Distribuir Arvores", false, input);
                if dist_trees {
                    let count = self.tree_distribute_count.round() as usize;
                    self.distribute_trees_across_map(scene, count);
                    self.set_status(&format!("{} arvores distribuidas!", count));
                }
                let (clear_trees, _) = ui.compact_button(
                    cx + half_w + 38.0,
                    cy,
                    half_w - 38.0,
                    26.0,
                    "Limpar",
                    false,
                    input,
                );
                if clear_trees {
                    scene.nature.retain(|o| !o.has_collision());
                    scene.rebuild_static_cache();
                    self.set_status("Arvores removidas!");
                }
            }
            EditorTool::Enemies => {
                ui.text(cx, cy, 1.5, uistyle::MUTED_TEXT, "RMB na lista = Opcoes");
                cy += 18.0;
                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Nivel Spawn: {:.0}", self.enemy_level),
                    &mut self.enemy_level,
                    1.0,
                    20.0,
                    input,
                );
                cy += 38.0;

                let cats = [
                    (EnemyCategory::Blob, "Slime Acido (Blob)", [0.25, 0.85, 0.45, 1.0]),
                    (EnemyCategory::Flying, "Morcego (Flying)", [0.65, 0.35, 0.90, 1.0]),
                    (EnemyCategory::Big, "Golem (Big)", [0.85, 0.35, 0.28, 1.0]),
                ];
                for (cat, name, col) in cats {
                    ui.rect(cx + 4.0, cy + 5.0, 16.0, 16.0, col);
                    let (lmb, rmb) = ui.compact_button(
                        cx + 24.0,
                        cy,
                        cw - 24.0,
                        26.0,
                        name,
                        self.selected_enemy == cat,
                        input,
                    );
                    if lmb {
                        self.selected_enemy = cat;
                    }
                    if rmb {
                        self.selected_enemy = cat;
                        self.context_menu = Some(ContextMenuState {
                            target: ContextTarget::Enemy(cat),
                            x: input.mouse_x,
                            y: input.mouse_y,
                            spawn_radius: 25.0,
                            spawn_count: 10.0,
                        });
                    }
                    cy += 30.0;
                }

                cy += 10.0;
                ui.rect(cx, cy, cw, 1.5, uistyle::BORDER);
                cy += 12.0;

                let (reset_clicked, _) =
                    ui.compact_button(cx, cy, cw, 28.0, "Resetar Spawns", false, input);
                if reset_clicked {
                    for e in &mut scene.enemies {
                        e.reset_to_patrol();
                    }
                    self.set_status("Todos os spawns resetados!");
                }
                cy += 34.0;

                let (clear_clicked, _) =
                    ui.compact_button(cx, cy, cw, 28.0, "Remover Todos os Mobs", false, input);
                if clear_clicked {
                    scene.enemies.clear();
                    self.set_status("Mobs removidos!");
                }
                cy += 36.0;

                let map_area = scene.terrain.world_size * scene.terrain.world_size;
                let max_mobs = (map_area / 200.0).clamp(200.0, 5000.0);
                self.mob_distribute_count = self.mob_distribute_count.clamp(50.0, max_mobs);
                let mob_qtd = self.mob_distribute_count.round() as u32;
                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Qtd Mobs: {} (max {:.0})", mob_qtd, max_mobs),
                    &mut self.mob_distribute_count,
                    50.0,
                    max_mobs,
                    input,
                );
                cy += 38.0;

                let dist_label = if self.confirm_distribute {
                    "CONFIRMAR DISTRIBUICAO? (Clique)"
                } else {
                    "Distribuir Mobs pelo Mapa"
                };
                let (dist_clicked, _) = ui.compact_button(
                    cx,
                    cy,
                    cw,
                    32.0,
                    dist_label,
                    self.confirm_distribute,
                    input,
                );
                if dist_clicked {
                    if !self.confirm_distribute {
                        self.confirm_distribute = true;
                    } else {
                        self.confirm_distribute = false;
                        let total = self.mob_distribute_count.round() as usize;
                        self.distribute_mobs_across_map(scene, total);
                        self.set_status(&format!("{} mobs em 50 areas!", total));
                    }
                }
            }
            EditorTool::Items => {
                ui.text(cx, cy, 1.5, uistyle::MUTED_TEXT, "RMB na lista = Opcoes");
                cy += 20.0;

                let items = [
                    ItemType::Sword,
                    ItemType::Axe,
                    ItemType::Potion,
                    ItemType::ArmorRanger,
                    ItemType::ArmorPeasant,
                ];
                for item_ty in items {
                    ui.rect(cx + 4.0, cy + 5.0, 16.0, 16.0, item_ty.color());
                    let (lmb, rmb) = ui.compact_button(
                        cx + 24.0,
                        cy,
                        cw - 24.0,
                        26.0,
                        item_ty.name(),
                        self.selected_item == item_ty,
                        input,
                    );
                    if lmb {
                        self.selected_item = item_ty;
                    }
                    if rmb {
                        self.selected_item = item_ty;
                        self.context_menu = Some(ContextMenuState {
                            target: ContextTarget::Item(item_ty),
                            x: input.mouse_x,
                            y: input.mouse_y,
                            spawn_radius: 20.0,
                            spawn_count: 8.0,
                        });
                    }
                    cy += 30.0;
                }
            }
            EditorTool::Npcs => {
                ui.text(cx, cy, 1.5, uistyle::MUTED_TEXT, "RMB na lista = Opcoes");
                cy += 20.0;

                for kind in NpcKind::ALL {
                    let c = kind.outfit_color();
                    ui.rect(cx + 4.0, cy + 5.0, 16.0, 16.0, [c[0], c[1], c[2], 1.0]);
                    let (lmb, rmb) = ui.compact_button(
                        cx + 24.0,
                        cy,
                        cw - 24.0,
                        26.0,
                        kind.default_name(),
                        self.selected_npc == kind,
                        input,
                    );
                    if lmb {
                        self.selected_npc = kind;
                    }
                    if rmb {
                        self.selected_npc = kind;
                        self.context_menu = Some(ContextMenuState {
                            target: ContextTarget::Npc(kind),
                            x: input.mouse_x,
                            y: input.mouse_y,
                            spawn_radius: 15.0,
                            spawn_count: 3.0,
                        });
                    }
                    cy += 30.0;
                }
            }
            EditorTool::Lod => {
                ui.text(cx, cy, 1.6, uistyle::ACCENT, "CONTROLE DE LOD E CULLING");
                cy += 22.0;

                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("LOD 0->1 (Verde): {:.0}m", scene.lod.high_dist),
                    &mut scene.lod.high_dist,
                    15.0,
                    120.0,
                    input,
                );
                cy += 40.0;

                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("LOD 1->2 (Amarelo): {:.0}m", scene.lod.medium_dist),
                    &mut scene.lod.medium_dist,
                    40.0,
                    220.0,
                    input,
                );
                cy += 40.0;

                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Culling Max (Verm): {:.0}m", scene.lod.cull_dist),
                    &mut scene.lod.cull_dist,
                    80.0,
                    350.0,
                    input,
                );
                cy += 40.0;

                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Props Pequenos: {:.0}m", scene.lod.prop_cull_dist),
                    &mut scene.lod.prop_cull_dist,
                    30.0,
                    250.0,
                    input,
                );
                cy += 42.0;

                if scene.lod.medium_dist < scene.lod.high_dist + 5.0 {
                    scene.lod.medium_dist = scene.lod.high_dist + 5.0;
                }
                if scene.lod.cull_dist < scene.lod.medium_dist + 10.0 {
                    scene.lod.cull_dist = scene.lod.medium_dist + 10.0;
                }

                let ring_label = if scene.lod.show_radii {
                    "Raios LOD na Cena: ON"
                } else {
                    "Raios LOD na Cena: OFF"
                };
                let (toggle_rings, _) = ui.compact_button(
                    cx,
                    cy,
                    cw,
                    30.0,
                    ring_label,
                    scene.lod.show_radii,
                    input,
                );
                if toggle_rings {
                    scene.lod.show_radii = !scene.lod.show_radii;
                }
                cy += 38.0;

                let (reset_lod, _) =
                    ui.compact_button(cx, cy, cw, 28.0, "Restaurar Padrao", false, input);
                if reset_lod {
                    let keep_show = scene.lod.show_radii;
                    scene.lod = LodSettings::default();
                    scene.lod.show_radii = keep_show;
                    self.set_status("LOD restaurado!");
                }
                cy += 42.0;

                ui.text(cx, cy, 1.4, [0.20, 0.95, 0.35, 1.0], "Verde: Detalhe Maximo (LOD 0)");
                cy += 18.0;
                ui.text(cx, cy, 1.4, [0.98, 0.78, 0.18, 1.0], "Amarelo: Medio - 3 cubos (LOD 1)");
                cy += 18.0;
                ui.text(cx, cy, 1.4, [0.95, 0.22, 0.22, 1.0], "Vermelho: Limite Culling (LOD 2)");
            }
            EditorTool::Graphics => {
                ui.text(cx, cy, 1.6, uistyle::ACCENT, "SKYBOX & POS-PROCESSAMENTO");
                cy += 22.0;

                let hw = (cw - 6.0) * 0.5;
                let (t_sky, _) = ui.compact_button(
                    cx,
                    cy,
                    hw,
                    24.0,
                    if post.sky_enabled { "Skybox: ON" } else { "Skybox: OFF" },
                    post.sky_enabled,
                    input,
                );
                if t_sky {
                    post.sky_enabled = !post.sky_enabled;
                }
                let (t_ssao, _) = ui.compact_button(
                    cx + hw + 6.0,
                    cy,
                    hw,
                    24.0,
                    if post.ssao_enabled { "SSAO: ON" } else { "SSAO: OFF" },
                    post.ssao_enabled,
                    input,
                );
                if t_ssao {
                    post.ssao_enabled = !post.ssao_enabled;
                }
                cy += 28.0;

                let (t_bloom, _) = ui.compact_button(
                    cx,
                    cy,
                    hw,
                    24.0,
                    if post.bloom_enabled { "Bloom: ON" } else { "Bloom: OFF" },
                    post.bloom_enabled,
                    input,
                );
                if t_bloom {
                    post.bloom_enabled = !post.bloom_enabled;
                }
                let (t_dof, _) = ui.compact_button(
                    cx + hw + 6.0,
                    cy,
                    hw,
                    24.0,
                    if post.dof_enabled { "DoF: ON" } else { "DoF: OFF" },
                    post.dof_enabled,
                    input,
                );
                if t_dof {
                    post.dof_enabled = !post.dof_enabled;
                }
                cy += 28.0;

                let (t_fog, _) = ui.compact_button(
                    cx,
                    cy,
                    hw,
                    24.0,
                    if post.fog_enabled { "Fog: ON" } else { "Fog: OFF" },
                    post.fog_enabled,
                    input,
                );
                if t_fog {
                    post.fog_enabled = !post.fog_enabled;
                }
                let (reset_gfx, _) =
                    ui.compact_button(cx + hw + 6.0, cy, hw, 24.0, "Padrao", false, input);
                if reset_gfx {
                    *post = PostProcessSettings::default();
                    self.set_status("Graficos restaurados!");
                }
                cy += 32.0;

                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Hora do Dia: {:.1}h", post.time_of_day),
                    &mut post.time_of_day,
                    0.0,
                    24.0,
                    input,
                );
                cy += 34.0;
                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Nuvens: {:.0}%", post.cloud_density * 100.0),
                    &mut post.cloud_density,
                    0.0,
                    1.0,
                    input,
                );
                cy += 34.0;
                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Fresnel: {:.2}", post.fresnel_strength),
                    &mut post.fresnel_strength,
                    0.0,
                    0.45,
                    input,
                );
                cy += 34.0;
                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("SSAO Intensidade: {:.2}", post.ssao_intensity),
                    &mut post.ssao_intensity,
                    0.0,
                    1.0,
                    input,
                );
                cy += 34.0;
                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Bloom Intensidade: {:.2}", post.bloom_intensity),
                    &mut post.bloom_intensity,
                    0.0,
                    1.0,
                    input,
                );
                cy += 34.0;
                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("DoF Foco: {:.0}m", post.dof_focus_dist),
                    &mut post.dof_focus_dist,
                    3.0,
                    60.0,
                    input,
                );
                cy += 34.0;
                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("DoF Forca: {:.2}", post.dof_strength),
                    &mut post.dof_strength,
                    0.0,
                    1.0,
                    input,
                );
                cy += 34.0;
                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Fog Densidade: {:.2}", post.fog_density),
                    &mut post.fog_density,
                    0.0,
                    1.0,
                    input,
                );
                cy += 34.0;
                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Exposicao: {:.2}", post.exposure),
                    &mut post.exposure,
                    0.5,
                    2.0,
                    input,
                );
                cy += 34.0;
                ui.slider_f32(
                    cx,
                    cy,
                    cw,
                    &format!("Saturacao: {:.2}", post.saturation),
                    &mut post.saturation,
                    0.5,
                    1.8,
                    input,
                );
            }
        }

        // Rodapé do painel: contadores + status
        let footer_y = py + ph - 42.0;
        ui.text(
            cx,
            footer_y,
            1.4,
            uistyle::MUTED_TEXT,
            &format!(
                "Props: {} | Mobs: {} | Itens: {}",
                scene.nature.len(),
                scene.enemies.len(),
                scene.items.len()
            ),
        );
        if self.status_timer > 0.0 {
            ui.text(cx, footer_y + 16.0, 1.5, uistyle::ACCENT, &self.status_msg);
        }

        // Menu de contexto (botão direito sobre lista)
        if let Some(mut ctx) = self.context_menu.take() {
            let cw_ctx = 210.0;
            let ch_ctx = 185.0;
            let mx = ctx.x.min(screen_w - cw_ctx - 10.0);
            let my = ctx.y.min(screen_h - ch_ctx - 10.0);
            ctx.x = mx;
            ctx.y = my;

            ui.panel(mx, my, cw_ctx, ch_ctx);
            ui.text(mx + 10.0, my + 8.0, 1.5, uistyle::ACCENT, "OPCOES DO ITEM");

            let (rem_clicked, _) =
                ui.compact_button(mx + 10.0, my + 28.0, cw_ctx - 20.0, 24.0, "Remover Todos", false, input);
            if rem_clicked {
                match ctx.target {
                    ContextTarget::Prop(k) => {
                        scene.nature.retain(|o| o.kind != k);
                        scene.rebuild_static_cache();
                    }
                    ContextTarget::Enemy(cat) => {
                        scene.enemies.retain(|e| e.category != cat);
                    }
                    ContextTarget::Item(ty) => {
                        scene.items.retain(|it| it.item_type != ty);
                    }
                    ContextTarget::Npc(k) => {
                        scene.npcs.retain(|n| n.kind != k);
                    }
                }
                self.set_status("Instancias removidas!");
                return;
            }

            ui.slider_f32(
                mx + 10.0,
                my + 60.0,
                cw_ctx - 20.0,
                &format!("Raio Cam: {:.0}m", ctx.spawn_radius),
                &mut ctx.spawn_radius,
                5.0,
                120.0,
                input,
            );
            let area_circle = std::f32::consts::PI * ctx.spawn_radius * ctx.spawn_radius;
            let max_in_radius = (area_circle / 18.0).clamp(10.0, 500.0);
            ctx.spawn_count = ctx.spawn_count.clamp(1.0, max_in_radius);
            ui.slider_f32(
                mx + 10.0,
                my + 98.0,
                cw_ctx - 20.0,
                &format!("Qtd: {:.0}/{:.0}", ctx.spawn_count, max_in_radius),
                &mut ctx.spawn_count,
                1.0,
                max_in_radius,
                input,
            );

            let (spawn_clicked, _) = ui.compact_button(
                mx + 10.0,
                my + 138.0,
                cw_ctx - 20.0,
                26.0,
                "Spawn Procedural",
                false,
                input,
            );
            if spawn_clicked {
                self.spawn_procedural_in_front(scene, ctx.target, ctx.spawn_radius, ctx.spawn_count.round() as usize);
                self.set_status("Spawn procedural concluido!");
                return;
            }

            // Fecha se clicar fora do popup
            let inside = input.mouse_x >= mx
                && input.mouse_x <= mx + cw_ctx
                && input.mouse_y >= my
                && input.mouse_y <= my + ch_ctx;
            if !input.clicked || inside {
                self.context_menu = Some(ctx);
            }
        }
    }

    fn spawn_procedural_in_front(
        &mut self,
        scene: &mut Scene,
        target: ContextTarget,
        radius: f32,
        count: usize,
    ) {
        let center = scene
            .terrain
            .raycast(self.cam_pos, self.forward())
            .unwrap_or_else(|| {
                let f = self.forward();
                Vec3::new(
                    self.cam_pos.x + f.x * 22.0,
                    0.0,
                    self.cam_pos.z + f.z * 22.0,
                )
            });

        let half = scene.terrain.half_size() - 3.0;
        for _ in 0..count {
            let ang = self.next_rand() * std::f32::consts::TAU;
            let dist = self.next_rand().sqrt() * radius;
            let x = (center.x + ang.cos() * dist).clamp(-half, half);
            let z = (center.z + ang.sin() * dist).clamp(-half, half);
            let y = scene.terrain.sample_height(x, z);
            let pos = Vec3::new(x, y, z);

            match target {
                ContextTarget::Prop(kind) => {
                    let yaw = self.next_rand() * std::f32::consts::TAU;
                    let scale = 0.75 + self.next_rand() * 0.65;
                    scene.nature.push(NatureObject::new(kind, pos, yaw, scale));
                }
                ContextTarget::Enemy(cat) => {
                    let lvl = self.enemy_level.round().clamp(1.0, 20.0) as u32;
                    let seed = self.rng;
                    self.next_rand();
                    scene.enemies.push(EnemyObject::new(cat, lvl, pos, 0.55, seed));
                }
                ContextTarget::Item(ty) => {
                    let phase = self.next_rand() * 6.0;
                    scene.items.push(ItemObject::new(pos, ty, phase));
                }
                ContextTarget::Npc(k) => {
                    let yaw = self.next_rand() * std::f32::consts::TAU;
                    scene.npcs.push(NPCObject::new(k, pos, yaw));
                }
            }
        }
        if matches!(target, ContextTarget::Prop(_)) {
            scene.rebuild_static_cache();
        }
    }

    /// Distribui árvores proceduralmente pelo mapa na quantidade escolhida (mantendo área livre no spawn)
    fn distribute_trees_across_map(&mut self, scene: &mut Scene, count: usize) {
        scene.nature.retain(|o| !o.has_collision());
        let tree_kinds = [
            NatureKind::PineTree,
            NatureKind::OakTree,
            NatureKind::BirchTree,
            NatureKind::DeadTree,
        ];
        let half = scene.terrain.half_size() - 5.0;

        for i in 0..count {
            let t = (i as f32 + 0.5) / count.max(1) as f32;
            let angle = (i as f32) * 2.39996 + self.next_rand() * 0.25;
            let radius = 10.0 + t.sqrt() * (half - 12.0);
            let x = (angle.cos() * radius).clamp(-half, half);
            let z = (angle.sin() * radius).clamp(-half, half);
            let y = scene.terrain.sample_height(x, z);
            let kind = tree_kinds[(self.next_rand() * tree_kinds.len() as f32) as usize % tree_kinds.len()];
            let yaw = self.next_rand() * std::f32::consts::TAU;
            let scale = (0.75 + self.next_rand() * 0.65) * self.prop_scale;
            scene
                .nature
                .push(NatureObject::new(kind, Vec3::new(x, y, z), yaw, scale));
        }
        scene.rebuild_static_cache();
    }

    /// Distribui `total_mobs` em 50 áreas pelo mapa, com nível crescente com a distância de (0,0)
    fn distribute_mobs_across_map(&mut self, scene: &mut Scene, total_mobs: usize) {
        scene.enemies.clear();
        let cats = [
            EnemyCategory::Blob,
            EnemyCategory::Flying,
            EnemyCategory::Big,
        ];
        let half = scene.terrain.half_size() - 8.0;
        let areas = 50usize;
        let base_per_area = total_mobs / areas;
        let extra = total_mobs % areas;

        for area_idx in 0..areas {
            let spawns_here = base_per_area + usize::from(area_idx < extra);
            if spawns_here == 0 {
                continue;
            }
            let t = (area_idx as f32 + 0.5) / areas as f32;
            let angle = (area_idx as f32) * 2.39996;
            let area_radius = 16.0 + t.sqrt() * (half - 18.0);
            let cx = angle.cos() * area_radius;
            let cz = angle.sin() * area_radius;
            let cat = cats[area_idx % cats.len()];
            let level = (1 + ((area_radius - 14.0) / 10.0) as u32).clamp(1, 15);

            for _ in 0..spawns_here {
                let a = self.next_rand() * std::f32::consts::TAU;
                let r = self.next_rand().sqrt() * 20.0;
                let x = (cx + a.cos() * r).clamp(-half, half);
                let z = (cz + a.sin() * r).clamp(-half, half);
                let y = scene.terrain.sample_height(x, z);
                let aggr = 0.25 + self.next_rand() * 0.65;
                let seed = self.rng;
                self.next_rand();
                scene
                    .enemies
                    .push(EnemyObject::new(cat, level, Vec3::new(x, y, z), aggr, seed));
            }
        }
    }
}
