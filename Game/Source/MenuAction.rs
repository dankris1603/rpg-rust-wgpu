#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    None,
    StartGame,
    Continue,
    OpenSettings,
    CloseSettings,
    MainMenu,
    ExitGame,
    ToggleFullscreen,
    CycleShadowQuality,
    ToggleVsync,
    SensitivityDown,
    SensitivityUp,
    VolumeDown,
    VolumeUp,
}
