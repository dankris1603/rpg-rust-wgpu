use glam::Vec3;

use crate::item::ItemType;
use crate::minimap::Minimap;
use crate::scene::Scene;
use crate::user_interface::{uistyle, UiDrawList, UiInput};

#[derive(Clone, Copy, Debug, Default)]
pub struct PerfStats {
    pub fps: f32,
    pub frame_ms: f32,
    pub update_ms: f32,
    pub collect_ms: f32,
    pub ui_ms: f32,
    pub render_ms: f32,
    pub rendered_instances: usize,
    pub total_nature: usize,
    pub total_enemies: usize,
    pub shadow_cascades: [usize; 3],
    pub ui_vertices: usize,
}

pub struct DevTools {
    pub player_editor_open: bool,
    pub perf_monitor_open: bool,
    pub god_mode: bool,
    pub perf: PerfStats,
}

impl DevTools {
    pub fn new() -> Self {
        Self {
            player_editor_open: false,
            perf_monitor_open: false,
            god_mode: false,
            perf: PerfStats::default(),
        }
    }

    pub fn update_ema(&mut self, dt: f32, update_ms: f32, collect_ms: f32, ui_ms: f32, render_ms: f32) {
        let a = 0.12;
        let frame_ms = (dt * 1000.0).max(0.01);
        let inst_fps = 1000.0 / frame_ms;
        if self.perf.fps <= 0.01 {
            self.perf.fps = inst_fps;
            self.perf.frame_ms = frame_ms;
            self.perf.update_ms = update_ms;
            self.perf.collect_ms = collect_ms;
            self.perf.ui_ms = ui_ms;
            self.perf.render_ms = render_ms;
        } else {
            self.perf.fps += (inst_fps - self.perf.fps) * a;
            self.perf.frame_ms += (frame_ms - self.perf.frame_ms) * a;
            self.perf.update_ms += (update_ms - self.perf.update_ms) * a;
            self.perf.collect_ms += (collect_ms - self.perf.collect_ms) * a;
            self.perf.ui_ms += (ui_ms - self.perf.ui_ms) * a;
            self.perf.render_ms += (render_ms - self.perf.render_ms) * a;
        }
    }

    /// Painel do Editor do Player (F2)
    pub fn draw_player_editor(
        &mut self,
        ui: &mut UiDrawList,
        input: &UiInput,
        screen_w: f32,
        screen_h: f32,
        scene: &mut Scene,
        minimap: &Minimap,
    ) -> bool {
        ui.rect(0.0, 0.0, screen_w, screen_h, uistyle::OVERLAY_DIM);

        let pw = 450.0;
        let ph = 520.0;
        let px = (screen_w - pw) * 0.5;
        let py = (screen_h - ph) * 0.5;
        ui.panel(px, py, pw, ph);

        ui.text_centered(
            screen_w * 0.5,
            py + 14.0,
            2.3,
            uistyle::ACCENT,
            "DEV: EDITOR DO PLAYER (F2)",
        );

        let cx = px + 18.0;
        let cw = pw - 36.0;
        let mut cy = py + 48.0;

        // Nível
        ui.text(
            cx,
            cy,
            1.7,
            uistyle::TEXT,
            &format!(
                "Nivel: {}  |  ATQ: {:.0}  |  DEF: {:.0}",
                scene.player.level,
                scene.player.attack_power(),
                scene.player.defense()
            ),
        );
        cy += 22.0;
        let bw = (cw - 18.0) / 4.0;
        let (lvl_m1, _) = ui.compact_button(cx, cy, bw, 26.0, "-1 Lv", false, input);
        let (lvl_p1, _) = ui.compact_button(cx + bw + 6.0, cy, bw, 26.0, "+1 Lv", false, input);
        let (lvl_p5, _) = ui.compact_button(cx + (bw + 6.0) * 2.0, cy, bw, 26.0, "+5 Lv", false, input);
        let (lvl_r1, _) = ui.compact_button(cx + (bw + 6.0) * 3.0, cy, bw, 26.0, "Lv 1", false, input);
        if lvl_m1 && scene.player.level > 1 {
            scene.player.level -= 1;
            scene.player.max_hp = (scene.player.max_hp - 20.0).max(100.0);
            scene.player.hp = scene.player.hp.min(scene.player.max_hp);
            scene.player.xp_to_next = (scene.player.xp_to_next / 1.35).max(100.0);
        }
        if lvl_p1 {
            let need = (scene.player.xp_to_next - scene.player.xp).max(1.0);
            scene.player.add_xp(need);
        }
        if lvl_p5 {
            for _ in 0..5 {
                let need = (scene.player.xp_to_next - scene.player.xp).max(1.0);
                scene.player.add_xp(need);
            }
        }
        if lvl_r1 {
            scene.player.level = 1;
            scene.player.max_hp = 100.0;
            scene.player.hp = 100.0;
            scene.player.xp = 0.0;
            scene.player.xp_to_next = 100.0;
        }
        cy += 34.0;

        // Vida (HP) + God Mode
        let max_hp = scene.player.max_hp;
        ui.slider_f32(
            cx,
            cy,
            cw,
            &format!("Vida (HP): {:.0} / {:.0}", scene.player.hp, max_hp),
            &mut scene.player.hp,
            1.0,
            max_hp,
            input,
        );
        cy += 36.0;

        let bw3 = (cw - 12.0) / 3.0;
        let (heal_full, _) = ui.compact_button(cx, cy, bw3, 26.0, "Curar 100%", false, input);
        let (hp_one, _) = ui.compact_button(cx + bw3 + 6.0, cy, bw3, 26.0, "1 HP", false, input);
        let (god_btn, _) = ui.compact_button(
            cx + (bw3 + 6.0) * 2.0,
            cy,
            bw3,
            26.0,
            if self.god_mode { "God: ON" } else { "God: OFF" },
            self.god_mode,
            input,
        );
        if heal_full {
            scene.player.hp = scene.player.max_hp;
        }
        if hp_one {
            scene.player.hp = 1.0;
        }
        if god_btn {
            self.god_mode = !self.god_mode;
        }
        cy += 36.0;

        // XP e Ouro
        ui.text(
            cx,
            cy,
            1.6,
            uistyle::TEXT,
            &format!(
                "XP: {:.0}/{:.0}  |  Ouro: {}",
                scene.player.xp, scene.player.xp_to_next, scene.player.gold
            ),
        );
        cy += 20.0;
        let (xp_p, _) = ui.compact_button(cx, cy, bw, 26.0, "+100 XP", false, input);
        let (xp_p5, _) = ui.compact_button(cx + bw + 6.0, cy, bw, 26.0, "+500 XP", false, input);
        let (gold_p, _) = ui.compact_button(cx + (bw + 6.0) * 2.0, cy, bw, 26.0, "+500 Ouro", false, input);
        let (gold_z, _) = ui.compact_button(cx + (bw + 6.0) * 3.0, cy, bw, 26.0, "0 Ouro", false, input);
        if xp_p {
            scene.player.add_xp(100.0);
        }
        if xp_p5 {
            scene.player.add_xp(500.0);
        }
        if gold_p {
            scene.player.gold = scene.player.gold.saturating_add(500);
        }
        if gold_z {
            scene.player.gold = 0;
        }
        cy += 36.0;

        // Kit rápido de itens
        let (kit_btn, _) = ui.compact_button(
            cx,
            cy,
            cw,
            26.0,
            "Dar Kit Completo (Espada, Machado, Pocoes, Armaduras)",
            false,
            input,
        );
        if kit_btn {
            for item in [
                ItemType::Sword,
                ItemType::Axe,
                ItemType::Potion,
                ItemType::Potion,
                ItemType::ArmorRanger,
                ItemType::ArmorPeasant,
            ] {
                scene.player.inventory.add_item(item);
            }
        }
        cy += 36.0;

        // Posição e Teleporte
        ui.rect(cx, cy, cw, 1.5, uistyle::BORDER);
        cy += 10.0;
        ui.text(
            cx,
            cy,
            1.6,
            uistyle::ACCENT,
            &format!(
                "TELEPORTE  (Pos: X={:.1}, Y={:.1}, Z={:.1})",
                scene.player.pos.x, scene.player.pos.y, scene.player.pos.z
            ),
        );
        cy += 22.0;

        let half_w = (cw - 8.0) * 0.5;
        let (tp_spawn, _) = ui.compact_button(cx, cy, half_w, 26.0, "Ir para Spawn (0, 0)", false, input);
        let (tp_north, _) = ui.compact_button(cx + half_w + 8.0, cy, half_w, 26.0, "Ir 250m Norte (-Z)", false, input);
        if tp_spawn {
            let y = scene.terrain.sample_height(0.0, 0.0);
            scene.player.pos = Vec3::new(0.0, y, 0.0);
            scene.player.vel_y = 0.0;
        }
        if tp_north {
            let z = (scene.player.pos.z - 250.0).max(-scene.terrain.half_size() + 10.0);
            let y = scene.terrain.sample_height(scene.player.pos.x, z);
            scene.player.pos = Vec3::new(scene.player.pos.x, y, z);
            scene.player.vel_y = 0.0;
        }
        cy += 32.0;

        let (tp_wp, _) = ui.compact_button(cx, cy, half_w, 26.0, "Ir para Marcador (M)", false, input);
        let (tp_q, _) = ui.compact_button(cx + half_w + 8.0, cy, half_w, 26.0, "Ir para Quest Ativa", false, input);
        if tp_wp {
            if let Some(wp) = minimap.waypoint {
                let y = scene.terrain.sample_height(wp.x, wp.z);
                scene.player.pos = Vec3::new(wp.x, y, wp.z);
                scene.player.vel_y = 0.0;
            }
        }
        if tp_q {
            if let Some(q) = &scene.active_quest {
                let target = if q.is_completed() {
                    scene.npcs.get(q.npc_index).map(|n| n.pos)
                } else {
                    q.target_spawn_pos
                };
                if let Some(tp) = target {
                    let y = scene.terrain.sample_height(tp.x, tp.z);
                    scene.player.pos = Vec3::new(tp.x, y, tp.z);
                    scene.player.vel_y = 0.0;
                }
            }
        }
        cy += 38.0;

        // Botão toggle do Monitor de Performance + Fechar
        let (perf_btn, _) = ui.compact_button(
            cx,
            cy,
            half_w,
            30.0,
            if self.perf_monitor_open {
                "Monitor Perf (F3): ON"
            } else {
                "Monitor Perf (F3): OFF"
            },
            self.perf_monitor_open,
            input,
        );
        if perf_btn {
            self.perf_monitor_open = !self.perf_monitor_open;
        }
        let (close_btn, _) = ui.compact_button(cx + half_w + 8.0, cy, half_w, 30.0, "Fechar (F2 / ESC)", false, input);
        close_btn
    }

    /// Monitor de Performance em tempo real (F3)
    pub fn draw_perf_monitor(&self, ui: &mut UiDrawList, screen_w: f32, screen_h: f32) {
        if !self.perf_monitor_open {
            return;
        }

        let pw = 295.0;
        let ph = 248.0;
        let px = screen_w - pw - 18.0;
        let py = screen_h - ph - 18.0;

        ui.panel(px, py, pw, ph);
        let cx = px + 12.0;
        let cw = pw - 24.0;
        let mut cy = py + 10.0;

        let fps_col = if self.perf.fps >= 55.0 {
            [0.35, 0.92, 0.45, 1.0]
        } else if self.perf.fps >= 30.0 {
            uistyle::ACCENT
        } else {
            uistyle::DANGER
        };

        ui.text(
            cx,
            cy,
            1.8,
            fps_col,
            &format!("PERF (F3)  {:.0} FPS ({:.2} ms)", self.perf.fps, self.perf.frame_ms),
        );
        cy += 24.0;

        let total_cpu = (self.perf.update_ms + self.perf.collect_ms + self.perf.ui_ms + self.perf.render_ms).max(0.01);
        let mut draw_bar = |label: &str, ms: f32, col: [f32; 4]| {
            let pct = ((ms / total_cpu) * 100.0).clamp(0.0, 100.0);
            ui.text(
                cx,
                cy,
                1.45,
                uistyle::TEXT,
                &format!("{:<11} {:>5.2}ms ({:>2.0}%)", label, ms, pct),
            );
            cy += 15.0;
            ui.rect(cx, cy, cw, 6.0, [0.12, 0.13, 0.18, 1.0]);
            ui.rect(cx, cy, cw * (pct / 100.0), 6.0, col);
            cy += 11.0;
        };

        draw_bar("Update/IA", self.perf.update_ms, [0.35, 0.80, 0.98, 1.0]);
        draw_bar("Cull/LOD", self.perf.collect_ms, [0.40, 0.92, 0.48, 1.0]);
        draw_bar("UI Build", self.perf.ui_ms, [0.95, 0.72, 0.22, 1.0]);
        draw_bar("GPU Submit", self.perf.render_ms, [0.92, 0.36, 0.36, 1.0]);

        cy += 4.0;
        ui.rect(cx, cy, cw, 1.0, uistyle::BORDER);
        cy += 8.0;

        ui.text(
            cx,
            cy,
            1.4,
            uistyle::MUTED_TEXT,
            &format!(
                "Instancias: {} (Nat:{} Mob:{})",
                self.perf.rendered_instances, self.perf.total_nature, self.perf.total_enemies
            ),
        );
        cy += 16.0;
        ui.text(
            cx,
            cy,
            1.4,
            uistyle::MUTED_TEXT,
            &format!(
                "Sombras C0/1/2: {}/{}/{}",
                self.perf.shadow_cascades[0],
                self.perf.shadow_cascades[1],
                self.perf.shadow_cascades[2]
            ),
        );
        cy += 16.0;
        ui.text(
            cx,
            cy,
            1.4,
            uistyle::MUTED_TEXT,
            &format!("UI Vertices: {}", self.perf.ui_vertices),
        );
    }
}
