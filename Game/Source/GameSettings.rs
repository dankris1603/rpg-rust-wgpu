#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub enum ShadowQuality {
    Low,
    Medium,
    High,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct GameSettings {
    pub fullscreen: bool,
    pub width: u32,
    pub height: u32,
    pub shadow_quality: ShadowQuality,
    pub grass_distance: f32,
    pub mouse_sensitivity: f32,
    pub master_volume: f32,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            fullscreen: false,
            width: 1280,
            height: 720,
            shadow_quality: ShadowQuality::Medium,
            grass_distance: 80.0,
            mouse_sensitivity: 0.0025,
            master_volume: 0.8,
        }
    }
}
