use glam::{Mat4, Vec3};

pub struct ThirdPersonCamera {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub sensitivity: f32,
    pub aspect: f32,
    pub fov_y_radians: f32,
    pub z_near: f32,
    pub z_far: f32,
}

impl ThirdPersonCamera {
    pub fn new(aspect: f32) -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.35,
            distance: 7.5,
            sensitivity: 0.0025,
            aspect,
            fov_y_radians: 60.0_f32.to_radians(),
            z_near: 0.1,
            z_far: 500.0,
        }
    }

    pub fn rotate(&mut self, delta_x: f32, delta_y: f32) {
        self.yaw += delta_x * self.sensitivity;
        self.pitch = (self.pitch + delta_y * self.sensitivity).clamp(-0.35, 1.35);
    }

    pub fn zoom(&mut self, delta: f32) {
        self.distance = (self.distance - delta * 0.8).clamp(2.5, 22.0);
    }

    /// Direção frontal projetada no plano XZ (para mover o player relativo à câmera)
    pub fn forward_xz(&self) -> Vec3 {
        Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos()).normalize_or_zero()
    }

    /// Direção lateral direita no plano XZ
    pub fn right_xz(&self) -> Vec3 {
        Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin()).normalize_or_zero()
    }

    /// Calcula posição da câmera em 3ª pessoa com colisão simples contra o terreno
    pub fn eye_position(&self, target: Vec3, ground_at_eye: f32) -> Vec3 {
        let cos_pitch = self.pitch.cos();
        let offset = Vec3::new(
            self.yaw.sin() * cos_pitch,
            self.pitch.sin(),
            self.yaw.cos() * cos_pitch,
        ) * self.distance;

        let mut eye = target + offset;
        let min_y = ground_at_eye + 0.35;
        if eye.y < min_y {
            eye.y = min_y;
        }
        eye
    }

    pub fn view_proj_matrix(&self, target: Vec3, ground_sample: impl Fn(f32, f32) -> f32) -> (Mat4, Vec3) {
        let approx_eye = self.eye_position(target, 0.0);
        let ground_y = ground_sample(approx_eye.x, approx_eye.z);
        let eye = self.eye_position(target, ground_y);
        let view = Mat4::look_at_rh(eye, target, Vec3::Y);
        let proj = Mat4::perspective_rh(self.fov_y_radians, self.aspect, self.z_near, self.z_far);
        (proj * view, eye)
    }

    /// Projeta uma posição 3D para coordenadas de tela. Retorna None se estiver atrás da câmera.
    pub fn project_to_screen(
        view_proj: Mat4,
        world_pos: Vec3,
        screen_w: f32,
        screen_h: f32,
    ) -> Option<(f32, f32)> {
        let clip = view_proj * world_pos.extend(1.0);
        if clip.w <= 0.001 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        if ndc.z < 0.0 || ndc.z > 1.0 || ndc.x < -1.15 || ndc.x > 1.15 || ndc.y < -1.15 || ndc.y > 1.15 {
            return None;
        }
        let sx = (ndc.x * 0.5 + 0.5) * screen_w;
        let sy = (1.0 - (ndc.y * 0.5 + 0.5)) * screen_h;
        Some((sx, sy))
    }
}
