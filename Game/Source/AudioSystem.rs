#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub enum AudioCue {
    Footstep,
    Attack,
    Hit,
    LevelUp,
    UiClick,
    UiHover,
}

#[allow(dead_code)]
pub struct AudioSystem;
