use crate::game_settings::{GameSettings, ShadowQuality};
use crate::menu_action::MenuAction;
use crate::user_interface::{uistyle, UiDrawList, UiInput};

pub struct SettingsMenu {
    pub open: bool,
}

impl SettingsMenu {
    pub fn new() -> Self {
        Self { open: false }
    }

    pub fn draw(
        &self,
        ui: &mut UiDrawList,
        input: &UiInput,
        screen_w: f32,
        screen_h: f32,
        settings: &GameSettings,
        vsync_enabled: bool,
    ) -> MenuAction {
        let mut action = MenuAction::None;

        let panel_w = 520.0;
        let panel_h = 460.0;
        let px = (screen_w - panel_w) * 0.5;
        let py = (screen_h - panel_h) * 0.5;

        ui.panel(px, py, panel_w, panel_h);
        ui.text_centered(
            screen_w * 0.5,
            py + 22.0,
            3.0,
            uistyle::ACCENT,
            "CONFIGURACOES",
        );

        let row_x = px + 32.0;
        let mut y = py + 80.0;
        let btn_w = 180.0;
        let btn_h = 40.0;
        let step = 56.0;

        // 1. Fullscreen
        ui.text(row_x, y + 10.0, 2.2, uistyle::TEXT, "Fullscreen:");
        let fs_label = if settings.fullscreen { "SIM" } else { "NAO" };
        if ui.button(px + panel_w - btn_w - 32.0, y, btn_w, btn_h, fs_label, input) {
            action = MenuAction::ToggleFullscreen;
        }
        y += step;

        // 2. Qualidade das sombras
        ui.text(row_x, y + 10.0, 2.2, uistyle::TEXT, "Sombras:");
        let shadow_label = match settings.shadow_quality {
            ShadowQuality::Low => "BAIXA",
            ShadowQuality::Medium => "MEDIA",
            ShadowQuality::High => "ALTA",
        };
        if ui.button(px + panel_w - btn_w - 32.0, y, btn_w, btn_h, shadow_label, input) {
            action = MenuAction::CycleShadowQuality;
        }
        y += step;

        // 3. VSync
        ui.text(row_x, y + 10.0, 2.2, uistyle::TEXT, "VSync:");
        let vsync_label = if vsync_enabled { "LIGADO" } else { "DESLIG." };
        if ui.button(px + panel_w - btn_w - 32.0, y, btn_w, btn_h, vsync_label, input) {
            action = MenuAction::ToggleVsync;
        }
        y += step;

        // 4. Sensibilidade do mouse
        let sens_pct = (settings.mouse_sensitivity / 0.0025 * 100.0).round() as i32;
        ui.text(
            row_x,
            y + 10.0,
            2.2,
            uistyle::TEXT,
            &format!("Mouse: {}%", sens_pct),
        );
        let right_x = px + panel_w - btn_w - 32.0;
        if ui.button(right_x, y, 84.0, btn_h, "-", input) {
            action = MenuAction::SensitivityDown;
        }
        if ui.button(right_x + 96.0, y, 84.0, btn_h, "+", input) {
            action = MenuAction::SensitivityUp;
        }
        y += step;

        // 5. Volume
        let vol_pct = (settings.master_volume * 100.0).round() as i32;
        ui.text(
            row_x,
            y + 10.0,
            2.2,
            uistyle::TEXT,
            &format!("Volume: {}%", vol_pct),
        );
        if ui.button(right_x, y, 84.0, btn_h, "-", input) {
            action = MenuAction::VolumeDown;
        }
        if ui.button(right_x + 96.0, y, 84.0, btn_h, "+", input) {
            action = MenuAction::VolumeUp;
        }

        // Voltar
        if ui.button(
            (screen_w - 220.0) * 0.5,
            py + panel_h - 66.0,
            220.0,
            44.0,
            "Voltar",
            input,
        ) {
            action = MenuAction::CloseSettings;
        }

        action
    }
}
