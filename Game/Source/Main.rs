#[path = "App.rs"]
mod app;
#[path = "AudioSystem.rs"]
mod audio_system;
#[path = "Camera.rs"]
mod camera;
#[path = "CharacterAsset.rs"]
mod character_asset;
#[path = "DevTools.rs"]
mod dev_tools;
#[path = "GameObjects/mod.rs"]
mod game_objects;
#[path = "GameSettings.rs"]
mod game_settings;
#[path = "Item.rs"]
mod item;
#[path = "LevelEditor.rs"]
mod level_editor;
#[path = "MainMenuScene.rs"]
mod main_menu_scene;
#[path = "MenuAction.rs"]
mod menu_action;
#[path = "Minimap.rs"]
mod minimap;
#[path = "PhysicsLayers.rs"]
mod physics_layers;
#[path = "RenderCulling.rs"]
mod render_culling;
#[path = "Renderer.rs"]
mod renderer;
#[path = "Scene.rs"]
mod scene;
#[path = "SettingsMenu.rs"]
mod settings_menu;
#[path = "StaticModelAsset.rs"]
mod static_model_asset;
#[path = "SystemInfo.rs"]
mod system_info;
#[path = "TextureAsset.rs"]
mod texture_asset;
#[path = "UserInterface.rs"]
mod user_interface;

use app::App;
use winit::event_loop::{ControlFlow, EventLoop};

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let event_loop = EventLoop::new().expect("Falha ao criar EventLoop");
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app = App::new();
    event_loop
        .run_app(&mut app)
        .expect("Erro durante a execução do loop principal");
}
