use glam::Vec3;

use crate::game_objects::enemy_object::EnemyObject;
use crate::game_objects::item_object::ItemObject;
use crate::game_objects::nature_object::NatureObject;
use crate::game_objects::npc_object::{NPCObject, QuestData};
use crate::game_objects::terrain_object::TerrainObject;
use crate::user_interface::{uistyle, UiDrawList, UiInput};

const MAP_GRID_RES: usize = 60;

struct StaticMapDot {
    x: f32,
    z: f32,
    color: [f32; 4],
    is_tree: bool,
}

pub struct Minimap {
    pub is_open: bool,
    pub waypoint: Option<Vec3>,
    world_size: f32,
    static_cells: Vec<[f32; 4]>,
    static_dots: Vec<StaticMapDot>,
}

impl Minimap {
    pub fn new() -> Self {
        Self {
            is_open: false,
            waypoint: None,
            world_size: 300.0,
            static_cells: Vec::new(),
            static_dots: Vec::new(),
        }
    }

    /// Renderiza o snapshot top-down estático (terreno + props) uma única vez no load/edição
    pub fn bake_static_map(&mut self, terrain: &TerrainObject, nature: &[NatureObject]) {
        self.world_size = terrain.world_size;
        let half = terrain.half_size();
        self.static_cells.clear();
        self.static_cells.reserve(MAP_GRID_RES * MAP_GRID_RES);

        let step = self.world_size / MAP_GRID_RES as f32;
        for gz in 0..MAP_GRID_RES {
            let wz = -half + (gz as f32 + 0.5) * step;
            for gx in 0..MAP_GRID_RES {
                let wx = -half + (gx as f32 + 0.5) * step;
                let h = terrain.sample_height(wx, wz);
                let n = terrain.sample_normal(wx, wz);
                let shade = (0.65 + n.dot(Vec3::new(0.4, 0.85, 0.3).normalize()) * 0.35).clamp(0.4, 1.1);
                let base = if (1.0 - n.y) > 0.28 {
                    [0.36, 0.33, 0.30]
                } else if h < -1.0 {
                    [0.34, 0.37, 0.24]
                } else if h > 13.0 {
                    [0.58, 0.60, 0.64]
                } else {
                    [0.20, 0.42, 0.20]
                };
                self.static_cells.push([
                    (base[0] * shade).clamp(0.0, 1.0),
                    (base[1] * shade).clamp(0.0, 1.0),
                    (base[2] * shade).clamp(0.0, 1.0),
                    1.0,
                ]);
            }
        }

        self.static_dots.clear();
        self.static_dots.reserve(nature.len());
        for obj in nature {
            let c = obj.kind.preview_color();
            self.static_dots.push(StaticMapDot {
                x: obj.position.x,
                z: obj.position.z,
                color: [c[0] * 0.85, c[1] * 0.85, c[2] * 0.85, 0.9],
                is_tree: obj.has_collision(),
            });
        }
    }

    fn enemy_relative_color(enemy_lvl: u32, player_lvl: u32) -> [f32; 4] {
        let diff = (enemy_lvl as i32) - (player_lvl as i32);
        if diff >= 0 {
            let t = (diff as f32 / 5.0).clamp(0.0, 1.0);
            // Laranja -> Vermelho
            [0.95, 0.55 * (1.0 - t) + 0.14 * t, 0.12, 1.0]
        } else {
            let t = ((-diff) as f32 / 5.0).clamp(0.0, 1.0);
            // Laranja -> Verde
            [0.95 * (1.0 - t) + 0.20 * t, 0.55 * (1.0 - t) + 0.85 * t, 0.12 * (1.0 - t) + 0.28 * t, 1.0]
        }
    }

    /// Bússola estilo Skyrim no topo da HUD
    pub fn draw_compass(
        &self,
        ui: &mut UiDrawList,
        screen_w: f32,
        cam_yaw: f32,
        player_pos: Vec3,
        quest: Option<&QuestData>,
        npcs: &[NPCObject],
    ) {
        let w = 420.0;
        let h = 30.0;
        let x = (screen_w - w) * 0.5;
        let y = 14.0;

        ui.rect(x, y, w, h, [0.06, 0.07, 0.10, 0.82]);
        ui.rect_outline(x, y, w, h, 1.5, uistyle::BORDER);
        ui.rect(x + w * 0.5 - 1.0, y, 2.0, h, uistyle::ACCENT);

        // Direção frontal da câmera no plano XZ: (-sin(yaw), -cos(yaw))
        let fwd_angle = (-cam_yaw.sin()).atan2(-cam_yaw.cos());
        let fov_span = 2.1; // ~120 graus visíveis na barra

        let dirs = [
            (std::f32::consts::PI, "N"),     // -Z
            (-std::f32::consts::FRAC_PI_4 * 3.0, "NO"),
            (-std::f32::consts::FRAC_PI_2, "O"), // -X
            (-std::f32::consts::FRAC_PI_4, "SO"),
            (0.0, "S"),                      // +Z
            (std::f32::consts::FRAC_PI_4, "SL"),
            (std::f32::consts::FRAC_PI_2, "L"),  // +X
            (std::f32::consts::FRAC_PI_4 * 3.0, "NL"),
        ];

        for (ang, label) in dirs {
            let delta = wrap_angle(ang - fwd_angle);
            if delta.abs() <= fov_span * 0.5 {
                let sx = x + w * 0.5 + (delta / (fov_span * 0.5)) * (w * 0.46);
                let col = if label == "N" { uistyle::ACCENT } else { uistyle::TEXT };
                ui.text_centered(sx, y + 9.0, 1.7, col, label);
            }
        }

        // Marcador de destino (Waypoint)
        if let Some(wp) = self.waypoint {
            let d = Vec3::new(wp.x - player_pos.x, 0.0, wp.z - player_pos.z);
            let dist = d.length();
            let ang = d.x.atan2(d.z);
            let delta = wrap_angle(ang - fwd_angle).clamp(-fov_span * 0.48, fov_span * 0.48);
            let sx = x + w * 0.5 + (delta / (fov_span * 0.5)) * (w * 0.46);
            ui.rect(sx - 4.0, y + 4.0, 8.0, 8.0, [0.25, 0.78, 1.0, 1.0]);
            ui.text_centered(sx, y + 16.0, 1.3, [0.55, 0.90, 1.0, 1.0], &format!("{:.0}m", dist));
        }

        // Marcador de Quest ativa
        if let Some(q) = quest {
            let target_pos = if q.is_completed() {
                npcs.get(q.npc_index).map(|n| n.pos)
            } else {
                q.target_spawn_pos
            };
            if let Some(tp) = target_pos {
                let d = Vec3::new(tp.x - player_pos.x, 0.0, tp.z - player_pos.z);
                let dist = d.length();
                let ang = d.x.atan2(d.z);
                let delta = wrap_angle(ang - fwd_angle).clamp(-fov_span * 0.48, fov_span * 0.48);
                let sx = x + w * 0.5 + (delta / (fov_span * 0.5)) * (w * 0.46);
                let col = if q.is_completed() { uistyle::ACCENT } else { uistyle::DANGER };
                ui.rect(sx - 5.0, y + 3.0, 10.0, 10.0, col);
                ui.text_centered(sx, y + 16.0, 1.3, col, &format!("{:.0}m", dist));
            }
        }
    }

    /// Minimapa radial na HUD (canto inferior esquerdo, raio 60m)
    pub fn draw_radial_hud(
        &self,
        ui: &mut UiDrawList,
        screen_h: f32,
        player_pos: Vec3,
        player_level: u32,
        enemies: &[EnemyObject],
        items: &[ItemObject],
        npcs: &[NPCObject],
    ) {
        let size = 152.0;
        let x = 18.0;
        let y = screen_h - size - 18.0;
        let cx = x + size * 0.5;
        let cy = y + size * 0.5;
        let radius_px = size * 0.46;
        let range_m = 60.0;

        ui.panel(x, y, size, size);
        ui.rect(x + 4.0, y + 4.0, size - 8.0, size - 8.0, [0.09, 0.14, 0.10, 0.92]);

        let to_px = |wx: f32, wz: f32| -> Option<(f32, f32)> {
            let dx = wx - player_pos.x;
            let dz = wz - player_pos.z;
            let d = (dx * dx + dz * dz).sqrt();
            if d > range_m {
                return None;
            }
            let scale = radius_px / range_m;
            Some((cx + dx * scale, cy + dz * scale))
        };

        for it in items {
            if let Some((px, py)) = to_px(it.pos.x, it.pos.z) {
                ui.rect(px - 2.0, py - 2.0, 4.0, 4.0, [0.28, 0.68, 1.0, 1.0]);
            }
        }

        for enemy in enemies {
            if !enemy.is_alive() {
                continue;
            }
            if let Some((px, py)) = to_px(enemy.pos.x, enemy.pos.z) {
                let col = Self::enemy_relative_color(enemy.level, player_level);
                ui.rect(px - 2.0, py - 2.0, 4.0, 4.0, col);
            }
        }

        for npc in npcs {
            if let Some((px, py)) = to_px(npc.pos.x, npc.pos.z) {
                ui.rect(px - 3.0, py - 3.0, 6.0, 6.0, uistyle::ACCENT);
            }
        }

        if let Some(wp) = self.waypoint {
            if let Some((px, py)) = to_px(wp.x, wp.z) {
                ui.rect(px - 3.0, py - 3.0, 6.0, 6.0, [0.35, 0.92, 1.0, 1.0]);
            }
        }

        // X azul do player no centro
        ui.text_centered(cx, cy - 5.0, 1.5, [0.30, 0.72, 1.0, 1.0], "X");
        ui.text_centered(cx, y + 4.0, 1.3, uistyle::ACCENT, "N");
    }

    /// Mapa completo (tecla M) com cache estático, tooltips e marcador clicável
    pub fn draw_full_map(
        &mut self,
        ui: &mut UiDrawList,
        input: &UiInput,
        screen_w: f32,
        screen_h: f32,
        player_pos: Vec3,
        player_level: u32,
        enemies: &[EnemyObject],
        items: &[ItemObject],
        npcs: &[NPCObject],
    ) {
        ui.rect(0.0, 0.0, screen_w, screen_h, uistyle::OVERLAY_DIM);

        let map_size = (screen_h - 110.0).min(screen_w - 120.0).clamp(320.0, 620.0);
        let pad = 28.0;
        let panel_w = map_size + pad * 2.0;
        let panel_h = map_size + 78.0;
        let px = (screen_w - panel_w) * 0.5;
        let py = (screen_h - panel_h) * 0.5;

        ui.panel(px, py, panel_w, panel_h);
        ui.text_centered(
            screen_w * 0.5,
            py + 12.0,
            2.4,
            uistyle::ACCENT,
            "MAPA DO MUNDO (M)",
        );

        let mx = px + pad;
        let my = py + 44.0;
        let half = self.world_size * 0.5;

        // Terreno pré-renderizado (células estáticas)
        if self.static_cells.len() == MAP_GRID_RES * MAP_GRID_RES {
            let cell_px = map_size / MAP_GRID_RES as f32;
            for gz in 0..MAP_GRID_RES {
                for gx in 0..MAP_GRID_RES {
                    let col = self.static_cells[gz * MAP_GRID_RES + gx];
                    ui.rect(
                        mx + gx as f32 * cell_px,
                        my + gz as f32 * cell_px,
                        cell_px + 0.5,
                        cell_px + 0.5,
                        col,
                    );
                }
            }
        } else {
            ui.rect(mx, my, map_size, map_size, [0.16, 0.30, 0.16, 1.0]);
        }

        let world_to_map = |wx: f32, wz: f32| -> (f32, f32) {
            let nx = ((wx + half) / self.world_size).clamp(0.0, 1.0);
            let nz = ((wz + half) / self.world_size).clamp(0.0, 1.0);
            (mx + nx * map_size, my + nz * map_size)
        };

        // Props estáticos
        for dot in &self.static_dots {
            let (dx, dy) = world_to_map(dot.x, dot.z);
            let sz = if dot.is_tree { 3.0 } else { 2.0 };
            ui.rect(dx - sz * 0.5, dy - sz * 0.5, sz, sz, dot.color);
        }

        ui.rect_outline(mx, my, map_size, map_size, 2.0, uistyle::BORDER);

        // Indicadores cardeais
        ui.text_centered(mx + map_size * 0.5, my + 6.0, 1.8, uistyle::ACCENT, "NORTE");
        ui.text_centered(mx + map_size * 0.5, my + map_size - 18.0, 1.8, uistyle::TEXT, "SUL");
        ui.text(mx + 8.0, my + map_size * 0.5 - 6.0, 1.8, uistyle::TEXT, "OESTE");
        ui.text(mx + map_size - 62.0, my + map_size * 0.5 - 6.0, 1.8, uistyle::TEXT, "LESTE");

        let mut tooltip: Option<String> = None;
        let hover_r = 7.0;

        // Itens (pontos azuis)
        for it in items {
            let (ix, iy) = world_to_map(it.pos.x, it.pos.z);
            ui.rect(ix - 3.0, iy - 3.0, 6.0, 6.0, [0.25, 0.65, 1.0, 1.0]);
            if (input.mouse_x - ix).abs() <= hover_r && (input.mouse_y - iy).abs() <= hover_r {
                tooltip = Some("Item ?".to_string());
            }
        }

        // Inimigos (cor relativa ao nível)
        for enemy in enemies {
            if !enemy.is_alive() {
                continue;
            }
            let (ex, ey) = world_to_map(enemy.pos.x, enemy.pos.z);
            let col = Self::enemy_relative_color(enemy.level, player_level);
            ui.rect(ex - 2.5, ey - 2.5, 5.0, 5.0, col);
            if (input.mouse_x - ex).abs() <= hover_r && (input.mouse_y - ey).abs() <= hover_r {
                tooltip = Some(format!("{} Lv.{}", enemy.name, enemy.level));
            }
        }

        // NPCs (pontos dourados)
        for npc in npcs {
            let (nx, ny) = world_to_map(npc.pos.x, npc.pos.z);
            ui.rect(nx - 4.0, ny - 4.0, 8.0, 8.0, uistyle::ACCENT);
            ui.rect_outline(nx - 4.0, ny - 4.0, 8.0, 8.0, 1.0, [0.1, 0.1, 0.1, 1.0]);
            if (input.mouse_x - nx).abs() <= hover_r + 2.0 && (input.mouse_y - ny).abs() <= hover_r + 2.0 {
                tooltip = Some(format!("NPC: {}", npc.name));
            }
        }

        // Marcador de destino
        if let Some(wp) = self.waypoint {
            let (wx, wy) = world_to_map(wp.x, wp.z);
            ui.rect(wx - 5.0, wy - 5.0, 10.0, 10.0, [0.30, 0.92, 1.0, 1.0]);
            ui.rect_outline(wx - 5.0, wy - 5.0, 10.0, 10.0, 1.5, uistyle::TEXT);
        }

        // Player (X azul)
        let (plx, ply) = world_to_map(player_pos.x, player_pos.z);
        ui.text_centered(plx, ply - 6.0, 2.0, [0.25, 0.72, 1.0, 1.0], "X");
        if (input.mouse_x - plx).abs() <= 9.0 && (input.mouse_y - ply).abs() <= 9.0 {
            tooltip = Some("Player".to_string());
        }

        // Clique esquerdo para criar/remover marcador
        let inside_map = input.mouse_x >= mx
            && input.mouse_x <= mx + map_size
            && input.mouse_y >= my
            && input.mouse_y <= my + map_size;
        if inside_map && input.clicked {
            let click_wx = ((input.mouse_x - mx) / map_size) * self.world_size - half;
            let click_wz = ((input.mouse_y - my) / map_size) * self.world_size - half;
            if let Some(wp) = self.waypoint {
                let (wpx, wpy) = world_to_map(wp.x, wp.z);
                if (input.mouse_x - wpx).abs() <= 12.0 && (input.mouse_y - wpy).abs() <= 12.0 {
                    self.waypoint = None;
                } else {
                    self.waypoint = Some(Vec3::new(click_wx, 0.0, click_wz));
                }
            } else {
                self.waypoint = Some(Vec3::new(click_wx, 0.0, click_wz));
            }
        }

        // Tooltip
        if let Some(tip) = tooltip {
            let tw = (tip.len() as f32 * 9.5 + 18.0).max(90.0);
            let tx = (input.mouse_x + 14.0).min(screen_w - tw - 10.0);
            let ty = (input.mouse_y - 26.0).max(10.0);
            ui.rect(tx, ty, tw, 24.0, [0.06, 0.07, 0.10, 0.96]);
            ui.rect_outline(tx, ty, tw, 24.0, 1.5, uistyle::ACCENT);
            ui.text(tx + 8.0, ty + 6.0, 1.6, uistyle::TEXT, &tip);
        }

        ui.text_centered(
            screen_w * 0.5,
            my + map_size + 10.0,
            1.6,
            uistyle::MUTED_TEXT,
            "Clique no mapa para marcar/remover destino  |  Passe o mouse nos pontos",
        );
    }
}

fn wrap_angle(mut a: f32) -> f32 {
    while a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    while a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}
