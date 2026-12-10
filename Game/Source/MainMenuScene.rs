use glam::{Mat4, Quat, Vec3};

use crate::character_asset::{AnimState, CharacterAnimator, CharacterAsset};
use crate::game_objects::game_object::GameObject;
use crate::game_objects::terrain_object::TerrainObject;
use crate::menu_action::MenuAction;
use crate::renderer::{InstanceRaw, SkinnedDrawCall};
use crate::user_interface::{uistyle, UiDrawList, UiInput};

pub struct MainMenuScene {
    pub camera_angle: f32,
    pub terrain: TerrainObject,
    animator: CharacterAnimator,
}

impl MainMenuScene {
    pub fn new() -> Self {
        Self {
            camera_angle: 0.0,
            terrain: TerrainObject::new(),
            animator: CharacterAnimator::new(),
        }
    }

    pub fn update(&mut self, dt: f32, character: &CharacterAsset) {
        self.camera_angle += dt * 0.35;
        self.animator.update(character, AnimState::Idle, dt);
    }

    pub fn collect_instances(&self, out: &mut Vec<InstanceRaw>) {
        out.clear();
        self.terrain.collect_instances(out);
    }

    pub fn skinned_draw(&self) -> SkinnedDrawCall {
        SkinnedDrawCall {
            model: Mat4::from_rotation_translation(
                Quat::from_rotation_y(self.camera_angle * 0.4),
                Vec3::ZERO,
            ),
            tint: [1.0, 1.0, 1.0, 1.0],
            bones: self.animator.as_cols_array(),
        }
    }

    pub fn camera_matrices(&self, aspect: f32) -> (Mat4, Vec3) {
        let radius = 6.5;
        let eye = Vec3::new(
            self.camera_angle.cos() * radius,
            2.4,
            self.camera_angle.sin() * radius,
        );
        let target = Vec3::new(0.0, 1.1, 0.0);
        let view = Mat4::look_at_rh(eye, target, Vec3::Y);
        let proj = Mat4::perspective_rh(60.0_f32.to_radians(), aspect, 0.1, 400.0);
        (proj * view, eye)
    }

    pub fn draw_ui(
        &self,
        ui: &mut UiDrawList,
        input: &UiInput,
        screen_w: f32,
        screen_h: f32,
    ) -> MenuAction {
        let mut action = MenuAction::None;

        ui.text_centered(
            screen_w * 0.5,
            screen_h * 0.14,
            4.5,
            uistyle::ACCENT,
            "RPG MUNDO ABERTO",
        );
        ui.text_centered(
            screen_w * 0.5,
            screen_h * 0.14 + 44.0,
            2.0,
            uistyle::TEXT,
            "Rust + wgpu Edition",
        );

        let btn_w = 280.0;
        let btn_h = 50.0;
        let bx = (screen_w - btn_w) * 0.5;
        let mut by = screen_h * 0.44;

        if ui.button(bx, by, btn_w, btn_h, "Jogar", input) {
            action = MenuAction::StartGame;
        }
        by += 66.0;

        if ui.button(bx, by, btn_w, btn_h, "Configuracoes", input) {
            action = MenuAction::OpenSettings;
        }
        by += 66.0;

        if ui.button(bx, by, btn_w, btn_h, "Sair", input) {
            action = MenuAction::ExitGame;
        }

        ui.text(
            20.0,
            screen_h - 32.0,
            2.0,
            uistyle::MUTED_TEXT,
            "Uniday Studio | Build 0.1.0",
        );

        action
    }
}
