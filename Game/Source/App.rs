use glam::Vec3;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

use crate::audio_system::{AudioCue, AudioSystem};
use crate::camera::ThirdPersonCamera;
use crate::character_asset::CharacterAsset;
use crate::dev_tools::DevTools;
use crate::game_objects::npc_object::QuestData;
use crate::game_settings::{GameSettings, ShadowQuality};
use crate::item::INVENTORY_SLOTS;
use crate::level_editor::{EditorTool, LevelEditor};
use crate::main_menu_scene::MainMenuScene;
use crate::menu_action::MenuAction;
use crate::minimap::Minimap;
use crate::renderer::{InstanceRaw, Renderer};
use crate::scene::Scene;
use crate::settings_menu::SettingsMenu;
use crate::user_interface::{uistyle, UiDrawList, UiInput};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveScene {
    MainMenu,
    Gameplay,
}

pub struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    settings: GameSettings,
    camera: ThirdPersonCamera,
    character_asset: CharacterAsset,
    active_scene: ActiveScene,
    main_menu: MainMenuScene,
    scene: Scene,
    settings_menu: SettingsMenu,
    paused: bool,
    inventory_open: bool,
    minimap: Minimap,
    active_npc_dialog: Option<(usize, Option<QuestData>)>,
    level_editor: LevelEditor,
    dev_tools: DevTools,
    audio: AudioSystem,
    was_ui_hovered: bool,

    keys: HashSet<KeyCode>,
    left_mouse_held: bool,
    right_mouse_held: bool,
    mouse_captured: bool,
    mouse_pos: (f32, f32),
    mouse_clicked: bool,
    right_mouse_clicked: bool,
    left_mouse_clicked_editor: bool,

    last_frame: Instant,
    last_dt: f32,
    last_update_ms: f32,
    fps_timer: f32,
    fps_frames: u32,
    frame_instances: Vec<InstanceRaw>,
    ui_draw: UiDrawList,
}

impl App {
    pub fn new() -> Self {
        let settings = GameSettings::default();
        let mut camera = ThirdPersonCamera::new(settings.width as f32 / settings.height as f32);
        camera.sensitivity = settings.mouse_sensitivity;
        let character_asset = CharacterAsset::load_or_default("Assets/character.evchskn");
        let audio = AudioSystem::new(settings.master_volume);

        Self {
            window: None,
            renderer: None,
            settings,
            camera,
            character_asset,
            active_scene: ActiveScene::MainMenu,
            main_menu: MainMenuScene::new(),
            scene: Scene::new(),
            settings_menu: SettingsMenu::new(),
            paused: false,
            inventory_open: false,
            minimap: Minimap::new(),
            active_npc_dialog: None,
            level_editor: LevelEditor::new(),
            dev_tools: DevTools::new(),
            audio,
            was_ui_hovered: false,
            keys: HashSet::new(),
            left_mouse_held: false,
            right_mouse_held: false,
            mouse_captured: false,
            mouse_pos: (0.0, 0.0),
            mouse_clicked: false,
            right_mouse_clicked: false,
            left_mouse_clicked_editor: false,
            last_frame: Instant::now(),
            last_dt: 0.016,
            last_update_ms: 0.0,
            fps_timer: 0.0,
            fps_frames: 0,
            frame_instances: Vec::with_capacity(1024),
            ui_draw: UiDrawList::new(),
        }
    }

    fn set_cursor_captured(&mut self, captured: bool) {
        self.mouse_captured = captured;
        if let Some(window) = &self.window {
            if captured {
                let _ = window
                    .set_cursor_grab(CursorGrabMode::Locked)
                    .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined));
                window.set_cursor_visible(false);
            } else {
                let _ = window.set_cursor_grab(CursorGrabMode::None);
                window.set_cursor_visible(true);
            }
        }
    }

    fn apply_menu_action(&mut self, action: MenuAction, event_loop: &ActiveEventLoop) {
        match action {
            MenuAction::None => {}
            MenuAction::StartGame => {
                self.scene = Scene::new();
                self.active_scene = ActiveScene::Gameplay;
                self.paused = false;
                self.inventory_open = false;
                self.settings_menu.open = false;
                self.set_cursor_captured(true);
            }
            MenuAction::Continue => {
                self.paused = false;
                self.settings_menu.open = false;
                self.set_cursor_captured(!self.inventory_open);
            }
            MenuAction::OpenSettings => {
                self.settings_menu.open = true;
            }
            MenuAction::CloseSettings => {
                self.settings_menu.open = false;
            }
            MenuAction::MainMenu => {
                self.active_scene = ActiveScene::MainMenu;
                self.paused = false;
                self.inventory_open = false;
                self.settings_menu.open = false;
                self.set_cursor_captured(false);
            }
            MenuAction::ExitGame => {
                event_loop.exit();
            }
            MenuAction::ToggleFullscreen => {
                self.settings.fullscreen = !self.settings.fullscreen;
                if let Some(window) = &self.window {
                    let fs = if self.settings.fullscreen {
                        Some(Fullscreen::Borderless(None))
                    } else {
                        None
                    };
                    window.set_fullscreen(fs);
                }
            }
            MenuAction::CycleShadowQuality => {
                self.settings.shadow_quality = match self.settings.shadow_quality {
                    ShadowQuality::Low => ShadowQuality::Medium,
                    ShadowQuality::Medium => ShadowQuality::High,
                    ShadowQuality::High => ShadowQuality::Low,
                };
                if let Some(renderer) = &mut self.renderer {
                    renderer.set_shadow_quality(self.settings.shadow_quality);
                }
            }
            MenuAction::ToggleVsync => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.toggle_vsync();
                }
            }
            MenuAction::SensitivityDown => {
                self.settings.mouse_sensitivity =
                    (self.settings.mouse_sensitivity - 0.0005).max(0.0005);
                self.camera.sensitivity = self.settings.mouse_sensitivity;
            }
            MenuAction::SensitivityUp => {
                self.settings.mouse_sensitivity =
                    (self.settings.mouse_sensitivity + 0.0005).min(0.01);
                self.camera.sensitivity = self.settings.mouse_sensitivity;
            }
            MenuAction::VolumeDown => {
                self.settings.master_volume = (self.settings.master_volume - 0.1).max(0.0);
                self.audio.set_volume(self.settings.master_volume);
            }
            MenuAction::VolumeUp => {
                self.settings.master_volume = (self.settings.master_volume + 0.1).min(1.0);
                self.audio.set_volume(self.settings.master_volume);
            }
        }
    }

    fn draw_pause_menu(
        ui: &mut UiDrawList,
        input: &UiInput,
        screen_w: f32,
        screen_h: f32,
    ) -> MenuAction {
        let mut action = MenuAction::None;

        let panel_w = 380.0;
        let panel_h = 360.0;
        let px = (screen_w - panel_w) * 0.5;
        let py = (screen_h - panel_h) * 0.5;

        ui.panel(px, py, panel_w, panel_h);
        ui.text_centered(screen_w * 0.5, py + 24.0, 3.0, uistyle::ACCENT, "PAUSA");

        let btn_w = 310.0;
        let btn_h = 46.0;
        let bx = (screen_w - btn_w) * 0.5;
        let mut by = py + 84.0;
        let step = 62.0;

        if ui.button(bx, by, btn_w, btn_h, "Continuar", input) {
            action = MenuAction::Continue;
        }
        by += step;

        if ui.button(bx, by, btn_w, btn_h, "Configuracoes", input) {
            action = MenuAction::OpenSettings;
        }
        by += step;

        if ui.button(bx, by, btn_w, btn_h, "Voltar ao menu principal", input) {
            action = MenuAction::MainMenu;
        }
        by += step;

        if ui.button(bx, by, btn_w, btn_h, "Sair do jogo", input) {
            action = MenuAction::ExitGame;
        }

        action
    }

    fn draw_enemy_nameplates(
        &mut self,
        view_proj: glam::Mat4,
        screen_w: f32,
        screen_h: f32,
    ) {
        let p_pos = self.scene.player.pos;
        let p_lvl = self.scene.player.level;

        for enemy in &self.scene.enemies {
            if !enemy.is_alive() {
                continue;
            }
            let dist = enemy.pos.distance(p_pos);
            let damaged = enemy.hp < enemy.max_hp;
            if dist > 16.0 && !damaged {
                continue;
            }
            if dist > 35.0 {
                continue;
            }

            let Some((sx, sy)) = ThirdPersonCamera::project_to_screen(
                view_proj,
                enemy.head_world_pos(),
                screen_w,
                screen_h,
            ) else {
                continue;
            };

            let bar_w = 110.0;
            let bar_h = 10.0;
            let bx = sx - bar_w * 0.5;
            let by = sy - 16.0;

            let name_color = if p_lvl >= enemy.level + 5 {
                [0.45, 0.88, 0.45, 1.0]
            } else if enemy.level > p_lvl + 1 {
                uistyle::DANGER
            } else {
                uistyle::TEXT
            };

            let label = format!("{} Lv.{}", enemy.name, enemy.level);
            self.ui_draw
                .text_centered(sx, by - 18.0, 1.5, name_color, &label);

            let hp_ratio = (enemy.hp / enemy.max_hp).clamp(0.0, 1.0);
            self.ui_draw
                .rect(bx, by, bar_w, bar_h, [0.12, 0.08, 0.08, 0.90]);
            self.ui_draw
                .rect(bx, by, bar_w * hp_ratio, bar_h, uistyle::DANGER);
            self.ui_draw
                .rect_outline(bx, by, bar_w, bar_h, 1.0, uistyle::BORDER);
        }
    }

    fn draw_hud(&mut self, screen_w: f32, screen_h: f32) {
        let p = &self.scene.player;

        // Painel de Vida, XP, Nível e Moedas (canto superior esquerdo)
        self.ui_draw.panel(18.0, 18.0, 310.0, 128.0);
        self.ui_draw.text(
            32.0,
            28.0,
            2.1,
            uistyle::ACCENT,
            &format!("Nivel {}  |  Ouro: {}", p.level, p.gold),
        );

        // Barra de Vida
        let hp_ratio = (p.hp / p.max_hp).clamp(0.0, 1.0);
        self.ui_draw
            .rect(32.0, 56.0, 280.0, 20.0, [0.16, 0.08, 0.08, 1.0]);
        self.ui_draw
            .rect(32.0, 56.0, 280.0 * hp_ratio, 20.0, uistyle::DANGER);
        self.ui_draw.rect_outline(32.0, 56.0, 280.0, 20.0, 1.5, uistyle::BORDER);
        self.ui_draw.text(
            40.0,
            59.0,
            1.8,
            uistyle::TEXT,
            &format!("HP {:.0}/{:.0}", p.hp, p.max_hp),
        );

        // Barra de XP
        let xp_ratio = (p.xp / p.xp_to_next).clamp(0.0, 1.0);
        self.ui_draw
            .rect(32.0, 84.0, 280.0, 16.0, [0.14, 0.14, 0.10, 1.0]);
        self.ui_draw
            .rect(32.0, 84.0, 280.0 * xp_ratio, 16.0, uistyle::ACCENT);
        self.ui_draw.rect_outline(32.0, 84.0, 280.0, 16.0, 1.5, uistyle::BORDER);
        self.ui_draw.text(
            40.0,
            86.0,
            1.6,
            [0.08, 0.08, 0.08, 1.0],
            &format!("XP {:.0}/{:.0}", p.xp, p.xp_to_next),
        );

        let weapon_name = p
            .inventory
            .equipped_weapon
            .map(|w| w.short_label())
            .unwrap_or("Nenhuma");
        let armor_name = p
            .inventory
            .equipped_armor
            .map(|a| a.short_label())
            .unwrap_or("Nenhuma");
        self.ui_draw.text(
            32.0,
            112.0,
            1.7,
            uistyle::MUTED_TEXT,
            &format!("Arma: {} | Armad: {}", weapon_name, armor_name),
        );

        // Lista de controles (canto superior direito)
        self.ui_draw.panel(screen_w - 246.0, 18.0, 228.0, 146.0);
        self.ui_draw
            .text(screen_w - 232.0, 28.0, 1.8, uistyle::ACCENT, "CONTROLES");
        self.ui_draw
            .text(screen_w - 232.0, 50.0, 1.7, uistyle::TEXT, "WASD / Shift: Mover");
        self.ui_draw
            .text(screen_w - 232.0, 70.0, 1.7, uistyle::TEXT, "Clique Esq: Atacar");
        self.ui_draw
            .text(screen_w - 232.0, 90.0, 1.7, uistyle::TEXT, "E: Coletar / Falar");
        self.ui_draw
            .text(screen_w - 232.0, 110.0, 1.7, uistyle::TEXT, "Tab: Mochila | M: Mapa");
        self.ui_draw
            .text(screen_w - 232.0, 130.0, 1.7, uistyle::TEXT, "V: VSync | ESC: Pausa");

        // Bússola no topo e Minimapa radial no canto inferior esquerdo
        self.minimap.draw_compass(
            &mut self.ui_draw,
            screen_w,
            self.camera.yaw,
            self.scene.player.pos,
            self.scene.active_quest.as_ref(),
            &self.scene.npcs,
        );
        self.minimap.draw_radial_hud(
            &mut self.ui_draw,
            screen_h,
            self.scene.player.pos,
            self.scene.player.level,
            &self.scene.enemies,
            &self.scene.items,
            &self.scene.npcs,
        );

        // Painel da Quest Ativa na lateral esquerda
        if let Some(q) = &self.scene.active_quest {
            self.ui_draw.panel(18.0, 160.0, 310.0, 96.0);
            self.ui_draw
                .text(32.0, 170.0, 1.8, uistyle::ACCENT, "QUEST ATIVA");
            let status_txt = if q.is_completed() {
                format!("Concluida! Volte a {}", q.npc_name)
            } else {
                format!(
                    "Derrotar {}: {}/{}",
                    q.enemy_label(),
                    q.current_kills,
                    q.required_kills
                )
            };
            let col = if q.is_completed() {
                [0.45, 0.92, 0.45, 1.0]
            } else {
                uistyle::TEXT
            };
            self.ui_draw.text(32.0, 194.0, 1.6, col, &status_txt);
            self.ui_draw.text(
                32.0,
                218.0,
                1.5,
                uistyle::MUTED_TEXT,
                &format!("Recompensa: {:.0} XP | {} Ouro", q.reward_xp, q.reward_gold),
            );
        }

        // Prompt de coleta / NPC [E]
        if !self.inventory_open && !self.paused && !self.minimap.is_open && self.active_npc_dialog.is_none() {
            if let Some((_, item_type)) = self.scene.nearest_item() {
                let prompt = format!("[E] Coletar {}", item_type.name());
                let pw = 340.0;
                let px = (screen_w - pw) * 0.5;
                let py = screen_h - 90.0;
                self.ui_draw.panel(px, py, pw, 42.0);
                self.ui_draw
                    .text_centered(screen_w * 0.5, py + 13.0, 2.1, uistyle::ACCENT, &prompt);
            } else if let Some(npc_idx) = self.scene.nearest_npc() {
                let prompt = format!("[E] Falar com {}", self.scene.npcs[npc_idx].name);
                let pw = 380.0;
                let px = (screen_w - pw) * 0.5;
                let py = screen_h - 90.0;
                self.ui_draw.panel(px, py, pw, 42.0);
                self.ui_draw
                    .text_centered(screen_w * 0.5, py + 13.0, 2.0, uistyle::ACCENT, &prompt);
            }
        }
    }

    fn draw_npc_nameplates(
        &mut self,
        view_proj: glam::Mat4,
        screen_w: f32,
        screen_h: f32,
    ) {
        let p_pos = self.scene.player.pos;
        for npc in &self.scene.npcs {
            if npc.pos.distance(p_pos) > 22.0 {
                continue;
            }
            if let Some((sx, sy)) = ThirdPersonCamera::project_to_screen(
                view_proj,
                npc.head_world_pos(),
                screen_w,
                screen_h,
            ) {
                self.ui_draw
                    .text_centered(sx, sy - 10.0, 1.6, uistyle::ACCENT, &npc.name);
            }
        }
    }

    fn draw_npc_dialog(&mut self, input: &UiInput, screen_w: f32, screen_h: f32) {
        let Some((npc_idx, offered)) = self.active_npc_dialog.clone() else {
            return;
        };
        let npc_name = self
            .scene
            .npcs
            .get(npc_idx)
            .map(|n| n.name.clone())
            .unwrap_or_else(|| "NPC".to_string());

        self.ui_draw
            .rect(0.0, 0.0, screen_w, screen_h, uistyle::OVERLAY_DIM);

        let pw = 480.0;
        let ph = 290.0;
        let px = (screen_w - pw) * 0.5;
        let py = (screen_h - ph) * 0.5;
        self.ui_draw.panel(px, py, pw, ph);
        self.ui_draw
            .text_centered(screen_w * 0.5, py + 20.0, 2.5, uistyle::ACCENT, &npc_name);

        let mut close_dialog = false;

        if let Some(active) = &self.scene.active_quest {
            if active.npc_index == npc_idx && active.is_completed() {
                self.ui_draw.text_centered(
                    screen_w * 0.5,
                    py + 76.0,
                    1.9,
                    [0.45, 0.92, 0.45, 1.0],
                    "Missao concluida! Aqui esta sua recompensa:",
                );
                self.ui_draw.text_centered(
                    screen_w * 0.5,
                    py + 108.0,
                    1.8,
                    uistyle::TEXT,
                    &format!("+{:.0} XP  |  +{} Ouro", active.reward_xp, active.reward_gold),
                );
                if self
                    .ui_draw
                    .button(px + 60.0, py + 170.0, pw - 120.0, 44.0, "Entregar Quest", input)
                {
                    self.scene.complete_active_quest();
                    close_dialog = true;
                }
            } else {
                self.ui_draw.text_centered(
                    screen_w * 0.5,
                    py + 82.0,
                    1.8,
                    uistyle::TEXT,
                    &format!(
                        "Quest em andamento ({}/{} {})",
                        active.current_kills,
                        active.required_kills,
                        active.enemy_label()
                    ),
                );
                self.ui_draw.text_centered(
                    screen_w * 0.5,
                    py + 114.0,
                    1.6,
                    uistyle::MUTED_TEXT,
                    "Siga o marcador vermelho na bussola!",
                );
            }
        } else if let Some(q) = &offered {
            self.ui_draw.text_centered(
                screen_w * 0.5,
                py + 76.0,
                1.8,
                uistyle::TEXT,
                &format!("Derrote {}x {}", q.required_kills, q.enemy_label()),
            );
            self.ui_draw.text_centered(
                screen_w * 0.5,
                py + 108.0,
                1.7,
                uistyle::MUTED_TEXT,
                &format!("Recompensa: {:.0} XP e {} Ouro", q.reward_xp, q.reward_gold),
            );
            if self
                .ui_draw
                .button(px + 60.0, py + 165.0, pw - 120.0, 44.0, "Aceitar Quest", input)
            {
                self.scene.accept_quest(q.clone());
                close_dialog = true;
            }
        }

        if self
            .ui_draw
            .button(px + 120.0, py + 224.0, pw - 240.0, 38.0, "Fechar", input)
            || close_dialog
        {
            self.active_npc_dialog = None;
            self.set_cursor_captured(true);
        }
    }

    fn draw_inventory(&mut self, input: &UiInput, screen_w: f32, screen_h: f32) {
        self.ui_draw
            .rect(0.0, 0.0, screen_w, screen_h, uistyle::OVERLAY_DIM);

        let panel_w = 560.0;
        let panel_h = 548.0;
        let px = (screen_w - panel_w) * 0.5;
        let py = (screen_h - panel_h) * 0.5;
        self.ui_draw.panel(px, py, panel_w, panel_h);

        self.ui_draw.text_centered(
            screen_w * 0.5,
            py + 18.0,
            2.8,
            uistyle::ACCENT,
            "INVENTARIO (TAB)",
        );

        let atq = self.scene.player.attack_power();
        let def = self.scene.player.defense();
        self.ui_draw.text_centered(
            screen_w * 0.5,
            py + 48.0,
            1.8,
            uistyle::MUTED_TEXT,
            &format!("Ataque: {:.0}   |   Defesa: {:.0}", atq, def),
        );

        // Slots visuais de Equipamento Atual (clique para desequipar)
        let eq_y = py + 76.0;
        let eq_w = 240.0;
        let eq_h = 36.0;
        let weapon_txt = self
            .scene
            .player
            .inventory
            .equipped_weapon
            .map(|w| format!("Arma: {}", w.short_label()))
            .unwrap_or_else(|| "Arma: Nenhuma".to_string());
        if self
            .ui_draw
            .button(px + 32.0, eq_y, eq_w, eq_h, &weapon_txt, input)
        {
            self.scene.player.unequip_weapon();
        }

        let armor_txt = self
            .scene
            .player
            .inventory
            .equipped_armor
            .map(|a| format!("Armad: {}", a.short_label()))
            .unwrap_or_else(|| "Armad: Nenhuma".to_string());
        if self
            .ui_draw
            .button(px + panel_w - eq_w - 32.0, eq_y, eq_w, eq_h, &armor_txt, input)
        {
            self.scene.player.unequip_armor();
        }

        // Grade 4x4 de slots
        let cols = 4;
        let slot_w = 114.0;
        let slot_h = 72.0;
        let gap = 14.0;
        let grid_w = (cols as f32) * slot_w + ((cols - 1) as f32) * gap;
        let start_x = px + (panel_w - grid_w) * 0.5;
        let start_y = py + 128.0;

        let mut clicked_slot: Option<usize> = None;

        for idx in 0..INVENTORY_SLOTS {
            let col = idx % cols;
            let row = idx / cols;
            let sx = start_x + (col as f32) * (slot_w + gap);
            let sy = start_y + (row as f32) * (slot_h + gap);

            let hovered = input.mouse_x >= sx
                && input.mouse_x <= sx + slot_w
                && input.mouse_y >= sy
                && input.mouse_y <= sy + slot_h;
            let is_selected = self.scene.player.inventory.selected == Some(idx);

            let bg = if hovered {
                uistyle::BUTTON_HOVER
            } else {
                uistyle::BUTTON_BG
            };
            let border = if is_selected {
                uistyle::ACCENT
            } else if hovered {
                uistyle::TEXT
            } else {
                uistyle::BORDER
            };

            self.ui_draw.rect(sx, sy, slot_w, slot_h, bg);
            self.ui_draw.rect_outline(sx, sy, slot_w, slot_h, 2.0, border);

            let slot = self.scene.player.inventory.slots[idx];
            if let Some(item) = slot.item_type {
                self.ui_draw
                    .rect(sx + 8.0, sy + 8.0, slot_w - 16.0, 10.0, item.color());
                self.ui_draw.text_centered(
                    sx + slot_w * 0.5,
                    sy + 28.0,
                    1.7,
                    uistyle::TEXT,
                    item.short_label(),
                );
                if slot.quantity > 1 {
                    self.ui_draw.text(
                        sx + slot_w - 28.0,
                        sy + slot_h - 20.0,
                        1.7,
                        uistyle::ACCENT,
                        &format!("x{}", slot.quantity),
                    );
                }
            } else {
                self.ui_draw.text_centered(
                    sx + slot_w * 0.5,
                    sy + 30.0,
                    1.6,
                    uistyle::MUTED_TEXT,
                    "Vazio",
                );
            }

            if hovered && input.clicked {
                clicked_slot = Some(idx);
            }
        }

        if let Some(idx) = clicked_slot {
            let prev = self.scene.player.inventory.selected;
            let target_empty = self.scene.player.inventory.slots[idx].item_type.is_none();
            match prev {
                Some(from) if from == idx => {
                    self.scene.player.inventory.selected = None;
                }
                Some(from) if target_empty => {
                    self.scene.player.inventory.move_or_swap(from, idx);
                    self.scene.player.inventory.selected = Some(idx);
                }
                _ => {
                    self.scene.player.inventory.selected = Some(idx);
                }
            }
        }

        // Botões de ação do slot selecionado
        let btn_y = py + panel_h - 68.0;
        if let Some(sel) = self.scene.player.inventory.selected {
            if let Some(item) = self.scene.player.inventory.slots[sel].item_type {
                let action_label = if item == crate::item::ItemType::Potion {
                    "Usar Pocao"
                } else {
                    "Equipar"
                };
                if self.ui_draw
                    .button(px + 42.0, btn_y, 220.0, 44.0, action_label, input)
                {
                    self.scene.player.use_or_equip_slot(sel);
                }
                if self.ui_draw
                    .button(px + panel_w - 262.0, btn_y, 220.0, 44.0, "Dropar", input)
                {
                    if let Some(dropped) = self.scene.player.inventory.take_one(sel) {
                        self.scene.drop_item(dropped);
                    }
                }
            }
        } else {
            self.ui_draw.text_centered(
                screen_w * 0.5,
                btn_y + 14.0,
                1.8,
                uistyle::MUTED_TEXT,
                "Clique em um slot para selecionar ou mover itens",
            );
        }
    }

    fn update(&mut self, dt: f32) {
        self.last_dt = dt;
        let t_upd = Instant::now();
        match self.active_scene {
            ActiveScene::MainMenu => {
                self.main_menu.update(dt, &self.character_asset);
            }
            ActiveScene::Gameplay => {
                if self.level_editor.active {
                    let mut fwd = 0.0;
                    let mut right = 0.0;
                    let mut up = 0.0;
                    if self.keys.contains(&KeyCode::KeyW) {
                        fwd += 1.0;
                    }
                    if self.keys.contains(&KeyCode::KeyS) {
                        fwd -= 1.0;
                    }
                    if self.keys.contains(&KeyCode::KeyD) {
                        right += 1.0;
                    }
                    if self.keys.contains(&KeyCode::KeyA) {
                        right -= 1.0;
                    }
                    if self.keys.contains(&KeyCode::KeyE) || self.keys.contains(&KeyCode::Space) {
                        up += 1.0;
                    }
                    if self.keys.contains(&KeyCode::KeyQ) {
                        up -= 1.0;
                    }
                    let fast = self.keys.contains(&KeyCode::ShiftLeft);
                    self.level_editor.update_free_cam(dt, fwd, right, up, fast);

                    if let Some(renderer) = &self.renderer {
                        let sw = renderer.size.width.max(1) as f32;
                        let sh = renderer.size.height.max(1) as f32;
                        let vp = self.level_editor.view_proj_matrix(sw / sh);
                        self.level_editor.update_hover(
                            self.mouse_pos.0,
                            self.mouse_pos.1,
                            sw,
                            sh,
                            vp,
                            &self.scene,
                        );
                        let over_ui = self.level_editor.is_mouse_over_ui(
                            self.mouse_pos.0,
                            self.mouse_pos.1,
                            sh,
                        );
                        if !over_ui
                            && !self.right_mouse_held
                            && (self.left_mouse_held || self.left_mouse_clicked_editor)
                        {
                            let ctrl = self.keys.contains(&KeyCode::ControlLeft)
                                || self.keys.contains(&KeyCode::ControlRight);
                            self.level_editor.handle_world_action(
                                &mut self.scene,
                                self.left_mouse_clicked_editor,
                                self.left_mouse_held,
                                ctrl,
                                dt,
                            );
                        }
                    }
                    self.left_mouse_clicked_editor = false;
                } else if !self.paused
                    && !self.minimap.is_open
                    && self.active_npc_dialog.is_none()
                    && !self.dev_tools.player_editor_open
                {
                    let mut forward_input = 0.0;
                    let mut right_input = 0.0;

                    if !self.inventory_open {
                        if self.keys.contains(&KeyCode::KeyW) {
                            forward_input += 1.0;
                        }
                        if self.keys.contains(&KeyCode::KeyS) {
                            forward_input -= 1.0;
                        }
                        if self.keys.contains(&KeyCode::KeyD) {
                            right_input += 1.0;
                        }
                        if self.keys.contains(&KeyCode::KeyA) {
                            right_input -= 1.0;
                        }
                        if self.left_mouse_held && self.mouse_captured {
                            if self.scene.player.start_attack() {
                                self.audio.play(AudioCue::Attack);
                            }
                        }
                    }

                    let sprint = self.keys.contains(&KeyCode::ShiftLeft);
                    let jump = !self.inventory_open && self.keys.contains(&KeyCode::Space);

                    self.scene.update(
                        dt,
                        &self.camera,
                        forward_input,
                        right_input,
                        sprint,
                        jump,
                        &self.character_asset,
                    );
                    if self.dev_tools.god_mode {
                        self.scene.player.hp = self.scene.player.max_hp;
                    }
                    for cue in self.scene.pending_audio.drain(..) {
                        self.audio.play(cue);
                    }
                }
            }
        }
        self.last_update_ms = t_upd.elapsed().as_secs_f32() * 1000.0;

        self.fps_timer += dt;
        self.fps_frames += 1;
        if self.fps_timer >= 0.5 {
            let fps = (self.fps_frames as f32) / self.fps_timer;
            if let (Some(window), Some(renderer)) = (&self.window, &self.renderer) {
                let vsync_label = if renderer.vsync_enabled { "ON" } else { "OFF" };
                window.set_title(&format!(
                    "RPG Mundo Aberto (Rust + wgpu {}) | {} | {:.0} FPS | VSync: {} | V: VSync | ESC: Pausa",
                    renderer.gpu_info.backend, renderer.gpu_info.name, fps, vsync_label
                ));
            }
            self.fps_timer = 0.0;
            self.fps_frames = 0;
        }
    }

    fn render_frame(&mut self, event_loop: &ActiveEventLoop) {
        if self.ui_draw.any_hovered && !self.was_ui_hovered {
            self.audio.play(AudioCue::UiHover);
        }
        self.was_ui_hovered = self.ui_draw.any_hovered;
        if self.ui_draw.any_clicked {
            self.audio.play(AudioCue::UiClick);
        }

        let Some(renderer) = &mut self.renderer else {
            return;
        };

        let screen_w = renderer.size.width.max(1) as f32;
        let screen_h = renderer.size.height.max(1) as f32;
        let aspect = screen_w / screen_h;
        let vsync_enabled = renderer.vsync_enabled;

        let ui_input = UiInput {
            mouse_x: self.mouse_pos.0,
            mouse_y: self.mouse_pos.1,
            clicked: self.mouse_clicked,
            right_clicked: self.right_mouse_clicked,
            left_held: self.left_mouse_held,
            right_held: self.right_mouse_held,
        };
        self.mouse_clicked = false;
        self.right_mouse_clicked = false;
        self.ui_draw.clear();

        let mut pending_action = MenuAction::None;
        let mut collect_ms = 0.0_f32;
        let ui_ms;

        let (view_proj, eye, focus_pos, skinned_draw) = match self.active_scene {
            ActiveScene::MainMenu => {
                renderer.sync_terrain(&mut self.main_menu.terrain);
                self.main_menu.collect_instances(&mut self.frame_instances);
                let (vp, e) = self.main_menu.camera_matrices(aspect);
                let sk = self.main_menu.skinned_draw();

                let t_ui = Instant::now();
                if self.settings_menu.open {
                    self.ui_draw
                        .rect(0.0, 0.0, screen_w, screen_h, uistyle::OVERLAY_DIM);
                    pending_action = self.settings_menu.draw(
                        &mut self.ui_draw,
                        &ui_input,
                        screen_w,
                        screen_h,
                        &self.settings,
                        vsync_enabled,
                    );
                } else {
                    pending_action =
                        self.main_menu
                            .draw_ui(&mut self.ui_draw, &ui_input, screen_w, screen_h);
                }
                ui_ms = t_ui.elapsed().as_secs_f32() * 1000.0;
                (vp, e, Vec3::ZERO, sk)
            }
            ActiveScene::Gameplay => {
                renderer.sync_terrain(&mut self.scene.terrain);
                if self.scene.minimap_dirty {
                    self.minimap
                        .bake_static_map(&self.scene.terrain, &self.scene.nature);
                    self.scene.minimap_dirty = false;
                }
                let sk = self.scene.skinned_draw();

                if self.level_editor.active {
                    let vp = self.level_editor.view_proj_matrix(aspect);
                    let e = self.level_editor.cam_pos;
                    let t_col = Instant::now();
                    self.scene
                        .collect_instances(vp, e, &mut self.frame_instances);
                    let ctrl = self.keys.contains(&KeyCode::ControlLeft)
                        || self.keys.contains(&KeyCode::ControlRight);
                    self.level_editor.collect_world_overlays(
                        &self.scene,
                        ctrl,
                        &mut self.frame_instances,
                    );
                    collect_ms = t_col.elapsed().as_secs_f32() * 1000.0;

                    let t_ui = Instant::now();
                    self.level_editor.draw_ui(
                        &mut self.ui_draw,
                        &ui_input,
                        screen_w,
                        screen_h,
                        &mut self.scene,
                        &mut renderer.post_settings,
                    );
                    self.dev_tools
                        .draw_perf_monitor(&mut self.ui_draw, screen_w, screen_h);
                    ui_ms = t_ui.elapsed().as_secs_f32() * 1000.0;
                    (vp, e, e + self.level_editor.forward() * 12.0, sk)
                } else {
                    let target = self.scene.camera_target();
                    let (vp, e) = self
                        .camera
                        .view_proj_matrix(target, |x, z| self.scene.terrain.sample_height(x, z));
                    let t_col = Instant::now();
                    self.scene
                        .collect_instances(vp, e, &mut self.frame_instances);
                    collect_ms = t_col.elapsed().as_secs_f32() * 1000.0;

                    let t_ui = Instant::now();
                    self.draw_enemy_nameplates(vp, screen_w, screen_h);
                    self.draw_npc_nameplates(vp, screen_w, screen_h);
                    self.draw_hud(screen_w, screen_h);

                    if self.paused {
                        self.ui_draw
                            .rect(0.0, 0.0, screen_w, screen_h, uistyle::OVERLAY_DIM);
                        if self.settings_menu.open {
                            pending_action = self.settings_menu.draw(
                                &mut self.ui_draw,
                                &ui_input,
                                screen_w,
                                screen_h,
                                &self.settings,
                                vsync_enabled,
                            );
                        } else {
                            pending_action = Self::draw_pause_menu(
                                &mut self.ui_draw,
                                &ui_input,
                                screen_w,
                                screen_h,
                            );
                        }
                    } else if self.inventory_open {
                        self.draw_inventory(&ui_input, screen_w, screen_h);
                    } else if self.minimap.is_open {
                        self.minimap.draw_full_map(
                            &mut self.ui_draw,
                            &ui_input,
                            screen_w,
                            screen_h,
                            self.scene.player.pos,
                            self.scene.player.level,
                            &self.scene.enemies,
                            &self.scene.items,
                            &self.scene.npcs,
                        );
                    } else if self.active_npc_dialog.is_some() {
                        self.draw_npc_dialog(&ui_input, screen_w, screen_h);
                    } else if self.dev_tools.player_editor_open {
                        if self.dev_tools.draw_player_editor(
                            &mut self.ui_draw,
                            &ui_input,
                            screen_w,
                            screen_h,
                            &mut self.scene,
                            &self.minimap,
                        ) {
                            self.dev_tools.player_editor_open = false;
                            self.set_cursor_captured(true);
                        }
                    }
                    self.dev_tools
                        .draw_perf_monitor(&mut self.ui_draw, screen_w, screen_h);
                    ui_ms = t_ui.elapsed().as_secs_f32() * 1000.0;
                    (vp, e, self.scene.player.pos, sk)
                }
            }
        };

        if self.ui_draw.any_hovered && !self.was_ui_hovered {
            self.audio.play(AudioCue::UiHover);
        }
        self.was_ui_hovered = self.ui_draw.any_hovered;
        if self.ui_draw.any_clicked {
            self.audio.play(AudioCue::UiClick);
        }

        let Some(renderer) = &mut self.renderer else {
            return;
        };

        let t_render = Instant::now();
        match renderer.render(
            view_proj,
            eye,
            focus_pos,
            &self.frame_instances,
            Some(&skinned_draw),
            &self.ui_draw,
        ) {
            Ok(_) => {}
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                renderer.resize(renderer.size);
            }
            Err(wgpu::SurfaceError::OutOfMemory) => {
                log::error!("Sem memória de vídeo (OutOfMemory)!");
            }
            Err(e) => {
                log::warn!("Erro ao renderizar frame: {:?}", e);
            }
        }
        let render_ms = t_render.elapsed().as_secs_f32() * 1000.0;
        self.dev_tools.perf.rendered_instances = self.frame_instances.len();
        self.dev_tools.perf.total_nature = self.scene.nature.len();
        self.dev_tools.perf.total_enemies = self.scene.enemies.len();
        self.dev_tools.perf.shadow_cascades = renderer.last_cascade_counts;
        self.dev_tools.perf.ui_vertices = self.ui_draw.vertices.len();
        self.dev_tools
            .update_ema(self.last_dt, self.last_update_ms, collect_ms, ui_ms, render_ms);

        if pending_action != MenuAction::None {
            self.apply_menu_action(pending_action, event_loop);
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let attrs = Window::default_attributes()
            .with_title("RPG Mundo Aberto — Rust + wgpu")
            .with_inner_size(PhysicalSize::new(self.settings.width, self.settings.height));

        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("Falha ao criar janela"),
        );

        let renderer = pollster::block_on(Renderer::new(Arc::clone(&window), &self.character_asset));
        let size = renderer.size;
        self.camera.aspect = size.width.max(1) as f32 / size.height.max(1) as f32;

        self.window = Some(window);
        self.renderer = Some(renderer);
        self.last_frame = Instant::now();
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(new_size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(new_size);
                    self.camera.aspect =
                        new_size.width.max(1) as f32 / new_size.height.max(1) as f32;
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse_pos = (position.x as f32, position.y as f32);
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                self.left_mouse_held = state == ElementState::Pressed;
                if state == ElementState::Pressed {
                    if self.active_scene == ActiveScene::Gameplay && self.level_editor.active {
                        let sh = self
                            .renderer
                            .as_ref()
                            .map(|r| r.size.height.max(1) as f32)
                            .unwrap_or(720.0);
                        if self
                            .level_editor
                            .is_mouse_over_ui(self.mouse_pos.0, self.mouse_pos.1, sh)
                        {
                            self.mouse_clicked = true;
                        } else {
                            self.left_mouse_clicked_editor = true;
                        }
                    } else if self.active_scene == ActiveScene::Gameplay
                        && !self.paused
                        && !self.inventory_open
                        && !self.minimap.is_open
                        && self.active_npc_dialog.is_none()
                        && !self.dev_tools.player_editor_open
                    {
                        if !self.mouse_captured {
                            self.set_cursor_captured(true);
                        } else if self.scene.player.start_attack() {
                            self.audio.play(AudioCue::Attack);
                        }
                    } else {
                        self.mouse_clicked = true;
                    }
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Right,
                ..
            } => {
                let pressed = state == ElementState::Pressed;
                self.right_mouse_held = pressed;
                if self.active_scene == ActiveScene::Gameplay && self.level_editor.active {
                    let sh = self
                        .renderer
                        .as_ref()
                        .map(|r| r.size.height.max(1) as f32)
                        .unwrap_or(720.0);
                    let over_ui = self
                        .level_editor
                        .is_mouse_over_ui(self.mouse_pos.0, self.mouse_pos.1, sh);
                    if pressed {
                        if over_ui {
                            self.right_mouse_clicked = true;
                        } else {
                            self.set_cursor_captured(true);
                        }
                    } else {
                        self.set_cursor_captured(false);
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if self.active_scene == ActiveScene::Gameplay && !self.paused && !self.inventory_open
                {
                    let scroll = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y,
                        MouseScrollDelta::PixelDelta(pos) => (pos.y as f32) * 0.05,
                    };
                    if self.minimap.is_open {
                        self.minimap.handle_zoom(scroll);
                    } else if self.level_editor.active {
                        if self.level_editor.tool == EditorTool::Terrain {
                            self.level_editor.brush_radius =
                                (self.level_editor.brush_radius + scroll * 1.5).clamp(2.0, 40.0);
                        }
                    } else {
                        self.camera.zoom(scroll);
                    }
                }
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state,
                        repeat,
                        ..
                    },
                ..
            } => match state {
                ElementState::Pressed => {
                    if code == KeyCode::Escape && !repeat {
                        match self.active_scene {
                            ActiveScene::MainMenu => {
                                if self.settings_menu.open {
                                    self.settings_menu.open = false;
                                } else {
                                    event_loop.exit();
                                }
                            }
                            ActiveScene::Gameplay => {
                                if self.settings_menu.open {
                                    self.settings_menu.open = false;
                                } else if self.inventory_open {
                                    self.inventory_open = false;
                                    self.set_cursor_captured(true);
                                } else if self.minimap.is_open {
                                    self.minimap.is_open = false;
                                    self.set_cursor_captured(true);
                                } else if self.active_npc_dialog.is_some() {
                                    self.active_npc_dialog = None;
                                    self.set_cursor_captured(true);
                                } else if self.dev_tools.player_editor_open {
                                    self.dev_tools.player_editor_open = false;
                                    self.set_cursor_captured(true);
                                } else {
                                    self.paused = !self.paused;
                                    self.set_cursor_captured(!self.paused);
                                    self.keys.clear();
                                    self.left_mouse_held = false;
                                }
                            }
                        }
                    } else if code == KeyCode::F1 && !repeat {
                        #[cfg(any(debug_assertions, feature = "dev-tools"))]
                        if self.active_scene == ActiveScene::Gameplay && !self.paused {
                            self.inventory_open = false;
                            self.minimap.is_open = false;
                            self.active_npc_dialog = None;
                            self.dev_tools.player_editor_open = false;
                            let p_pos = self.scene.player.pos;
                            self.level_editor.toggle(&mut self.scene, p_pos);
                            self.set_cursor_captured(!self.level_editor.active);
                            self.keys.clear();
                            self.left_mouse_held = false;
                            self.right_mouse_held = false;
                        }
                    } else if code == KeyCode::F2 && !repeat {
                        #[cfg(any(debug_assertions, feature = "dev-tools"))]
                        if self.active_scene == ActiveScene::Gameplay && !self.paused {
                            if self.level_editor.active {
                                let p_pos = self.scene.player.pos;
                                self.level_editor.toggle(&mut self.scene, p_pos);
                            }
                            self.inventory_open = false;
                            self.minimap.is_open = false;
                            self.active_npc_dialog = None;
                            self.dev_tools.player_editor_open = !self.dev_tools.player_editor_open;
                            self.set_cursor_captured(!self.dev_tools.player_editor_open);
                            self.keys.clear();
                        }
                    } else if code == KeyCode::F3 && !repeat {
                        #[cfg(any(debug_assertions, feature = "dev-tools"))]
                        if self.active_scene == ActiveScene::Gameplay {
                            self.dev_tools.perf_monitor_open = !self.dev_tools.perf_monitor_open;
                        }
                    } else if code == KeyCode::KeyM && !repeat {
                        if self.active_scene == ActiveScene::Gameplay
                            && !self.paused
                            && !self.level_editor.active
                            && self.active_npc_dialog.is_none()
                        {
                            self.inventory_open = false;
                            self.minimap.is_open = !self.minimap.is_open;
                            self.set_cursor_captured(!self.minimap.is_open);
                            self.keys.clear();
                            self.audio.play(AudioCue::MinimapToggle);
                        }
                    } else if code == KeyCode::Tab && !repeat {
                        if self.active_scene == ActiveScene::Gameplay
                            && !self.paused
                            && !self.level_editor.active
                            && self.active_npc_dialog.is_none()
                        {
                            self.minimap.is_open = false;
                            self.inventory_open = !self.inventory_open;
                            self.set_cursor_captured(!self.inventory_open);
                            self.keys.clear();
                            self.audio.play(AudioCue::InventoryToggle);
                        }
                    } else if code == KeyCode::KeyE && !repeat {
                        if self.active_scene == ActiveScene::Gameplay
                            && !self.paused
                            && !self.inventory_open
                            && !self.minimap.is_open
                            && self.active_npc_dialog.is_none()
                            && !self.level_editor.active
                        {
                            if !self.scene.try_pickup_nearest() {
                                if let Some(npc_idx) = self.scene.nearest_npc() {
                                    let offered = if self.scene.active_quest.is_none() {
                                        Some(self.scene.generate_quest_for_npc(npc_idx))
                                    } else {
                                        None
                                    };
                                    self.active_npc_dialog = Some((npc_idx, offered));
                                    self.set_cursor_captured(false);
                                    self.keys.clear();
                                }
                            }
                        } else {
                            self.keys.insert(code);
                        }
                    } else if code == KeyCode::KeyV && !repeat {
                        if let Some(renderer) = &mut self.renderer {
                            renderer.toggle_vsync();
                        }
                    } else {
                        self.keys.insert(code);
                    }
                }
                ElementState::Released => {
                    self.keys.remove(&code);
                }
            },
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = (now - self.last_frame).as_secs_f32().min(0.05);
                self.last_frame = now;

                self.update(dt);
                self.render_frame(event_loop);

                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: DeviceEvent,
    ) {
        if self.active_scene == ActiveScene::Gameplay
            && !self.paused
            && !self.inventory_open
            && !self.minimap.is_open
            && self.active_npc_dialog.is_none()
            && !self.dev_tools.player_editor_open
        {
            if self.level_editor.active {
                if self.right_mouse_held {
                    if let DeviceEvent::MouseMotion { delta } = event {
                        self.level_editor.rotate_free_cam(
                            -delta.0 as f32,
                            delta.1 as f32,
                            self.settings.mouse_sensitivity,
                        );
                    }
                }
            } else if self.mouse_captured {
                if let DeviceEvent::MouseMotion { delta } = event {
                    self.camera.rotate(-delta.0 as f32, delta.1 as f32);
                }
            }
        }
    }
}
