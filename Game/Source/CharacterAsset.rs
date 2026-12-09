use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3};
use std::fs::File;
use std::io::Read;
use std::path::Path;

pub const MAX_BONES: usize = 64;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct SkinnedVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub joints: [u32; 4],
    pub weights: [f32; 4],
}

impl SkinnedVertex {
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<SkinnedVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 12,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 24,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 36,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Uint32x4,
                },
                wgpu::VertexAttribute {
                    offset: 52,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}

#[derive(Clone, Debug)]
pub struct Bone {
    pub parent: i32,
    pub rest_pos: Vec3,
    pub rest_rot: Quat,
    pub inverse_bind: Mat4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimState {
    Idle = 0,
    Walk = 1,
    Run = 2,
    Jump = 3,
    Attack = 4,
}

#[derive(Clone, Debug)]
pub struct Keyframe {
    pub time: f32,
    pub pos: Vec3,
    pub rot: Quat,
}

#[derive(Clone, Debug)]
pub struct AnimationClip {
    pub duration: f32,
    pub looping: bool,
    pub tracks: Vec<Vec<Keyframe>>, // um Vec<Keyframe> por bone
}

pub struct CharacterAsset {
    pub vertices: Vec<SkinnedVertex>,
    pub indices: Vec<u16>,
    pub bones: Vec<Bone>,
    pub clips: [AnimationClip; 5], // Idle, Walk, Run, Jump, Attack
}

impl CharacterAsset {
    /// Tenta carregar do formato binário próprio `EVCHSKN1`; se não existir, usa o humanoide procedural.
    pub fn load_or_default(path: impl AsRef<Path>) -> Self {
        if let Ok(asset) = Self::load_evchskn(path.as_ref()) {
            log::info!("Personagem carregado de {:?}", path.as_ref());
            return asset;
        }
        log::info!("Usando personagem humanoide articulado padrão (sem EVCHSKN1 em Assets)");
        Self::create_procedural_humanoid()
    }

    pub fn load_evchskn(path: &Path) -> Result<Self, String> {
        let mut file = File::open(path).map_err(|e| e.to_string())?;
        let mut buf = Vec::new();
        file.read_to_end(&mut buf).map_err(|e| e.to_string())?;
        if buf.len() < 20 || &buf[0..8] != b"EVCHSKN1" {
            return Err("Magic inválido".into());
        }

        let mut cursor = 8usize;
        let read_u32 = |c: &mut usize| -> Result<u32, String> {
            if *c + 4 > buf.len() {
                return Err("EOF inesperado".into());
            }
            let v = u32::from_le_bytes(buf[*c..*c + 4].try_into().unwrap());
            *c += 4;
            Ok(v)
        };
        let read_i32 = |c: &mut usize| -> Result<i32, String> {
            if *c + 4 > buf.len() {
                return Err("EOF inesperado".into());
            }
            let v = i32::from_le_bytes(buf[*c..*c + 4].try_into().unwrap());
            *c += 4;
            Ok(v)
        };
        let read_f32 = |c: &mut usize| -> Result<f32, String> {
            if *c + 4 > buf.len() {
                return Err("EOF inesperado".into());
            }
            let v = f32::from_le_bytes(buf[*c..*c + 4].try_into().unwrap());
            *c += 4;
            Ok(v)
        };

        let v_count = read_u32(&mut cursor)? as usize;
        let i_count = read_u32(&mut cursor)? as usize;
        let b_count = (read_u32(&mut cursor)? as usize).min(MAX_BONES);

        let mut vertices = Vec::with_capacity(v_count);
        for _ in 0..v_count {
            let position = [
                read_f32(&mut cursor)?,
                read_f32(&mut cursor)?,
                read_f32(&mut cursor)?,
            ];
            let normal = [
                read_f32(&mut cursor)?,
                read_f32(&mut cursor)?,
                read_f32(&mut cursor)?,
            ];
            let color = [
                read_f32(&mut cursor)?,
                read_f32(&mut cursor)?,
                read_f32(&mut cursor)?,
            ];
            let joints = [
                read_u32(&mut cursor)?,
                read_u32(&mut cursor)?,
                read_u32(&mut cursor)?,
                read_u32(&mut cursor)?,
            ];
            let weights = [
                read_f32(&mut cursor)?,
                read_f32(&mut cursor)?,
                read_f32(&mut cursor)?,
                read_f32(&mut cursor)?,
            ];
            vertices.push(SkinnedVertex {
                position,
                normal,
                color,
                joints,
                weights,
            });
        }

        let mut indices = Vec::with_capacity(i_count);
        for _ in 0..i_count {
            if cursor + 2 > buf.len() {
                return Err("EOF nos índices".into());
            }
            let idx = u16::from_le_bytes(buf[cursor..cursor + 2].try_into().unwrap());
            cursor += 2;
            indices.push(idx);
        }

        let mut bones = Vec::with_capacity(b_count);
        for _ in 0..b_count {
            let parent = read_i32(&mut cursor)?;
            let rest_pos = Vec3::new(
                read_f32(&mut cursor)?,
                read_f32(&mut cursor)?,
                read_f32(&mut cursor)?,
            );
            let rest_rot = Quat::from_xyzw(
                read_f32(&mut cursor)?,
                read_f32(&mut cursor)?,
                read_f32(&mut cursor)?,
                read_f32(&mut cursor)?,
            )
            .normalize();
            let mut inv = [0.0f32; 16];
            for slot in &mut inv {
                *slot = read_f32(&mut cursor)?;
            }
            bones.push(Bone {
                parent,
                rest_pos,
                rest_rot,
                inverse_bind: Mat4::from_cols_array(&inv),
            });
        }

        // Fallback de clipes se o arquivo contiver apenas a malha ou clipes extras
        let default_clips = Self::build_humanoid_clips(bones.len());
        Ok(Self {
            vertices,
            indices,
            bones,
            clips: default_clips,
        })
    }

    pub fn create_procedural_humanoid() -> Self {
        // Esqueleto de 11 ossos (unidades em metros, pés em y = 0.0)
        // 0: Pelvis (y=0.95)
        // 1: Torso (+0.25)
        // 2: Head (+0.45)
        // 3: UpperArmL (-0.28, +0.30)
        // 4: ForearmL (0.0, -0.28)
        // 5: UpperArmR (+0.28, +0.30)
        // 6: ForearmR (0.0, -0.28)
        // 7: ThighL (-0.12, -0.05)
        // 8: ShinL (0.0, -0.45)
        // 9: ThighR (+0.12, -0.05)
        // 10: ShinR (0.0, -0.45)
        let defs: [(i32, Vec3); 11] = [
            (-1, Vec3::new(0.0, 0.95, 0.0)),   // 0: Pelvis
            (0, Vec3::new(0.0, 0.22, 0.0)),    // 1: Torso
            (1, Vec3::new(0.0, 0.42, 0.0)),    // 2: Head
            (1, Vec3::new(-0.29, 0.30, 0.0)),  // 3: UpperArmL
            (3, Vec3::new(0.0, -0.28, 0.0)),   // 4: ForearmL
            (1, Vec3::new(0.29, 0.30, 0.0)),   // 5: UpperArmR
            (5, Vec3::new(0.0, -0.28, 0.0)),   // 6: ForearmR
            (0, Vec3::new(-0.12, -0.04, 0.0)), // 7: ThighL
            (7, Vec3::new(0.0, -0.45, 0.0)),   // 8: ShinL
            (0, Vec3::new(0.12, -0.04, 0.0)),  // 9: ThighR
            (9, Vec3::new(0.0, -0.45, 0.0)),   // 10: ShinR
        ];

        let mut world_bind = vec![Mat4::IDENTITY; defs.len()];
        let mut bones = Vec::with_capacity(defs.len());
        for (i, &(parent, rest_pos)) in defs.iter().enumerate() {
            let local = Mat4::from_translation(rest_pos);
            world_bind[i] = if parent >= 0 {
                world_bind[parent as usize] * local
            } else {
                local
            };
            bones.push(Bone {
                parent,
                rest_pos,
                rest_rot: Quat::IDENTITY,
                inverse_bind: world_bind[i].inverse(),
            });
        }

        let mut vertices = Vec::new();
        let mut indices = Vec::new();

        let skin = [0.92, 0.74, 0.58];
        let tunic = [0.24, 0.44, 0.72];
        let pants = [0.22, 0.22, 0.28];
        let boots = [0.32, 0.20, 0.12];
        let hair = [0.20, 0.14, 0.10];

        // Pelvis / Cinto (bone 0)
        push_box(&mut vertices, &mut indices, Vec3::new(0.0, 0.95, 0.0), Vec3::new(0.36, 0.18, 0.22), [0.35, 0.22, 0.12], 0);
        // Torso (bone 1)
        push_box(&mut vertices, &mut indices, Vec3::new(0.0, 1.28, 0.0), Vec3::new(0.42, 0.46, 0.24), tunic, 1);
        // Cabeça + Cabelo (bone 2)
        push_box(&mut vertices, &mut indices, Vec3::new(0.0, 1.72, 0.0), Vec3::new(0.28, 0.28, 0.28), skin, 2);
        push_box(&mut vertices, &mut indices, Vec3::new(0.0, 1.84, -0.02), Vec3::new(0.30, 0.10, 0.30), hair, 2);

        // Braço Esquerdo (3, 4)
        push_box(&mut vertices, &mut indices, Vec3::new(-0.29, 1.33, 0.0), Vec3::new(0.14, 0.28, 0.14), tunic, 3);
        push_box(&mut vertices, &mut indices, Vec3::new(-0.29, 1.05, 0.0), Vec3::new(0.12, 0.28, 0.12), skin, 4);

        // Braço Direito (5, 6)
        push_box(&mut vertices, &mut indices, Vec3::new(0.29, 1.33, 0.0), Vec3::new(0.14, 0.28, 0.14), tunic, 5);
        push_box(&mut vertices, &mut indices, Vec3::new(0.29, 1.05, 0.0), Vec3::new(0.12, 0.28, 0.12), skin, 6);

        // Perna Esquerda (7, 8)
        push_box(&mut vertices, &mut indices, Vec3::new(-0.12, 0.68, 0.0), Vec3::new(0.16, 0.44, 0.16), pants, 7);
        push_box(&mut vertices, &mut indices, Vec3::new(-0.12, 0.23, 0.0), Vec3::new(0.14, 0.46, 0.16), boots, 8);

        // Perna Direita (9, 10)
        push_box(&mut vertices, &mut indices, Vec3::new(0.12, 0.68, 0.0), Vec3::new(0.16, 0.44, 0.16), pants, 9);
        push_box(&mut vertices, &mut indices, Vec3::new(0.12, 0.23, 0.0), Vec3::new(0.14, 0.46, 0.16), boots, 10);

        let clips = Self::build_humanoid_clips(bones.len());

        Self {
            vertices,
            indices,
            bones,
            clips,
        }
    }

    fn build_humanoid_clips(bone_count: usize) -> [AnimationClip; 5] {
        // Helper para criar keyframes de rotação X/Y/Z
        let kf = |time: f32, pos_offset: Vec3, rx: f32, ry: f32, rz: f32| Keyframe {
            time,
            pos: pos_offset,
            rot: Quat::from_euler(glam::EulerRot::XYZ, rx, ry, rz),
        };

        // 0: IDLE (respiração suave)
        let mut idle_tracks = vec![vec![kf(0.0, Vec3::ZERO, 0.0, 0.0, 0.0)]; bone_count];
        if bone_count >= 11 {
            idle_tracks[0] = vec![
                kf(0.0, Vec3::new(0.0, 0.0, 0.0), 0.0, 0.0, 0.0),
                kf(1.0, Vec3::new(0.0, -0.02, 0.0), 0.02, 0.0, 0.0),
                kf(2.0, Vec3::new(0.0, 0.0, 0.0), 0.0, 0.0, 0.0),
            ];
            idle_tracks[3] = vec![
                kf(0.0, Vec3::ZERO, 0.0, 0.0, 0.08),
                kf(1.0, Vec3::ZERO, 0.04, 0.0, 0.12),
                kf(2.0, Vec3::ZERO, 0.0, 0.0, 0.08),
            ];
            idle_tracks[5] = vec![
                kf(0.0, Vec3::ZERO, 0.0, 0.0, -0.08),
                kf(1.0, Vec3::ZERO, 0.04, 0.0, -0.12),
                kf(2.0, Vec3::ZERO, 0.0, 0.0, -0.08),
            ];
        }
        let idle = AnimationClip {
            duration: 2.0,
            looping: true,
            tracks: idle_tracks,
        };

        // 1: WALK (ciclo de 0.8s)
        let walk = Self::build_locomotion_clip(bone_count, 0.8, 0.55, 0.45, 0.03);

        // 2: RUN (ciclo de 0.5s, inclinado para frente, maior amplitude)
        let run = Self::build_locomotion_clip(bone_count, 0.5, 0.95, 0.85, 0.07);

        // 3: JUMP (pose aérea com joelhos e braços elevados)
        let mut jump_tracks = vec![vec![kf(0.0, Vec3::ZERO, 0.0, 0.0, 0.0)]; bone_count];
        if bone_count >= 11 {
            jump_tracks[1] = vec![kf(0.0, Vec3::ZERO, 0.12, 0.0, 0.0)];
            jump_tracks[3] = vec![kf(0.0, Vec3::ZERO, -0.5, 0.0, 0.45)];
            jump_tracks[4] = vec![kf(0.0, Vec3::ZERO, -0.5, 0.0, 0.0)];
            jump_tracks[5] = vec![kf(0.0, Vec3::ZERO, -0.5, 0.0, -0.45)];
            jump_tracks[6] = vec![kf(0.0, Vec3::ZERO, -0.5, 0.0, 0.0)];
            jump_tracks[7] = vec![kf(0.0, Vec3::ZERO, -0.65, 0.0, 0.0)];
            jump_tracks[8] = vec![kf(0.0, Vec3::ZERO, 0.85, 0.0, 0.0)];
            jump_tracks[9] = vec![kf(0.0, Vec3::ZERO, -0.25, 0.0, 0.0)];
            jump_tracks[10] = vec![kf(0.0, Vec3::ZERO, 0.45, 0.0, 0.0)];
        }
        let jump = AnimationClip {
            duration: 0.4,
            looping: false,
            tracks: jump_tracks,
        };

        // 4: ATTACK (golpe rápido com braço direito e torção de tronco)
        let mut attack_tracks = vec![vec![kf(0.0, Vec3::ZERO, 0.0, 0.0, 0.0)]; bone_count];
        if bone_count >= 11 {
            attack_tracks[1] = vec![
                kf(0.0, Vec3::ZERO, 0.0, -0.35, 0.0),
                kf(0.14, Vec3::ZERO, 0.20, 0.45, 0.0),
                kf(0.32, Vec3::ZERO, 0.0, 0.0, 0.0),
            ];
            attack_tracks[5] = vec![
                kf(0.0, Vec3::ZERO, -1.9, 0.0, -0.3),
                kf(0.14, Vec3::ZERO, 0.6, 0.25, -0.15),
                kf(0.32, Vec3::ZERO, 0.0, 0.0, -0.08),
            ];
            attack_tracks[6] = vec![
                kf(0.0, Vec3::ZERO, -0.8, 0.0, 0.0),
                kf(0.14, Vec3::ZERO, -0.2, 0.0, 0.0),
                kf(0.32, Vec3::ZERO, -0.1, 0.0, 0.0),
            ];
            attack_tracks[3] = vec![
                kf(0.0, Vec3::ZERO, 0.3, 0.0, 0.25),
                kf(0.14, Vec3::ZERO, -0.4, 0.0, 0.2),
                kf(0.32, Vec3::ZERO, 0.0, 0.0, 0.08),
            ];
        }
        let attack = AnimationClip {
            duration: 0.32,
            looping: false,
            tracks: attack_tracks,
        };

        [idle, walk, run, jump, attack]
    }

    fn build_locomotion_clip(
        bone_count: usize,
        duration: f32,
        leg_amp: f32,
        arm_amp: f32,
        bob: f32,
    ) -> AnimationClip {
        let kf = |time: f32, pos_offset: Vec3, rx: f32, ry: f32, rz: f32| Keyframe {
            time,
            pos: pos_offset,
            rot: Quat::from_euler(glam::EulerRot::XYZ, rx, ry, rz),
        };
        let mut tracks = vec![vec![kf(0.0, Vec3::ZERO, 0.0, 0.0, 0.0)]; bone_count];
        if bone_count >= 11 {
            let t1 = duration * 0.25;
            let t2 = duration * 0.50;
            let t3 = duration * 0.75;
            let t4 = duration;

            tracks[0] = vec![
                kf(0.0, Vec3::new(0.0, 0.0, 0.0), 0.0, 0.0, 0.0),
                kf(t1, Vec3::new(0.0, bob, 0.0), 0.0, 0.06, 0.0),
                kf(t2, Vec3::new(0.0, 0.0, 0.0), 0.0, 0.0, 0.0),
                kf(t3, Vec3::new(0.0, bob, 0.0), 0.0, -0.06, 0.0),
                kf(t4, Vec3::new(0.0, 0.0, 0.0), 0.0, 0.0, 0.0),
            ];
            tracks[1] = vec![kf(0.0, Vec3::ZERO, leg_amp * 0.18, 0.0, 0.0)];

            // Braços opostos às pernas
            tracks[3] = vec![
                kf(0.0, Vec3::ZERO, 0.0, 0.0, 0.08),
                kf(t1, Vec3::ZERO, -arm_amp, 0.0, 0.08),
                kf(t2, Vec3::ZERO, 0.0, 0.0, 0.08),
                kf(t3, Vec3::ZERO, arm_amp, 0.0, 0.08),
                kf(t4, Vec3::ZERO, 0.0, 0.0, 0.08),
            ];
            tracks[4] = vec![kf(0.0, Vec3::ZERO, -arm_amp * 0.5, 0.0, 0.0)];

            tracks[5] = vec![
                kf(0.0, Vec3::ZERO, 0.0, 0.0, -0.08),
                kf(t1, Vec3::ZERO, arm_amp, 0.0, -0.08),
                kf(t2, Vec3::ZERO, 0.0, 0.0, -0.08),
                kf(t3, Vec3::ZERO, -arm_amp, 0.0, -0.08),
                kf(t4, Vec3::ZERO, 0.0, 0.0, -0.08),
            ];
            tracks[6] = vec![kf(0.0, Vec3::ZERO, -arm_amp * 0.5, 0.0, 0.0)];

            // Pernas
            tracks[7] = vec![
                kf(0.0, Vec3::ZERO, 0.0, 0.0, 0.0),
                kf(t1, Vec3::ZERO, leg_amp, 0.0, 0.0),
                kf(t2, Vec3::ZERO, 0.0, 0.0, 0.0),
                kf(t3, Vec3::ZERO, -leg_amp, 0.0, 0.0),
                kf(t4, Vec3::ZERO, 0.0, 0.0, 0.0),
            ];
            tracks[8] = vec![
                kf(0.0, Vec3::ZERO, 0.15, 0.0, 0.0),
                kf(t1, Vec3::ZERO, 0.05, 0.0, 0.0),
                kf(t2, Vec3::ZERO, 0.45, 0.0, 0.0),
                kf(t3, Vec3::ZERO, 0.55, 0.0, 0.0),
                kf(t4, Vec3::ZERO, 0.15, 0.0, 0.0),
            ];

            tracks[9] = vec![
                kf(0.0, Vec3::ZERO, 0.0, 0.0, 0.0),
                kf(t1, Vec3::ZERO, -leg_amp, 0.0, 0.0),
                kf(t2, Vec3::ZERO, 0.0, 0.0, 0.0),
                kf(t3, Vec3::ZERO, leg_amp, 0.0, 0.0),
                kf(t4, Vec3::ZERO, 0.0, 0.0, 0.0),
            ];
            tracks[10] = vec![
                kf(0.0, Vec3::ZERO, 0.15, 0.0, 0.0),
                kf(t1, Vec3::ZERO, 0.55, 0.0, 0.0),
                kf(t2, Vec3::ZERO, 0.45, 0.0, 0.0),
                kf(t3, Vec3::ZERO, 0.05, 0.0, 0.0),
                kf(t4, Vec3::ZERO, 0.15, 0.0, 0.0),
            ];
        }
        AnimationClip {
            duration,
            looping: true,
            tracks,
        }
    }

    pub fn evaluate_pose(&self, state: AnimState, time: f32, out: &mut [Mat4; MAX_BONES]) -> Mat4 {
        let clip = &self.clips[state as usize];
        let t = if clip.looping && clip.duration > 0.0 {
            time % clip.duration
        } else {
            time.min(clip.duration)
        };

        let mut world_mats = [Mat4::IDENTITY; MAX_BONES];
        for (i, bone) in self.bones.iter().enumerate() {
            let (pos_off, rot_off) = sample_track(&clip.tracks[i], t);
            let local = Mat4::from_rotation_translation(
                bone.rest_rot * rot_off,
                bone.rest_pos + pos_off,
            );
            let world = if bone.parent >= 0 {
                world_mats[bone.parent as usize] * local
            } else {
                local
            };
            world_mats[i] = world;
            out[i] = world * bone.inverse_bind;
        }
        if self.bones.len() > 6 {
            world_mats[6] * Mat4::from_translation(Vec3::new(0.0, -0.16, 0.08))
        } else {
            Mat4::IDENTITY
        }
    }
}

pub struct CharacterAnimator {
    pub state: AnimState,
    pub time: f32,
    pub bone_matrices: [Mat4; MAX_BONES],
    pub hand_r_local: Mat4,
}

impl CharacterAnimator {
    pub fn new() -> Self {
        Self {
            state: AnimState::Idle,
            time: 0.0,
            bone_matrices: [Mat4::IDENTITY; MAX_BONES],
            hand_r_local: Mat4::IDENTITY,
        }
    }

    pub fn update(&mut self, asset: &CharacterAsset, new_state: AnimState, dt: f32) {
        if self.state != new_state {
            self.state = new_state;
            self.time = 0.0;
        } else {
            self.time += dt;
        }
        self.hand_r_local = asset.evaluate_pose(self.state, self.time, &mut self.bone_matrices);
    }

    pub fn as_cols_array(&self) -> [[[f32; 4]; 4]; MAX_BONES] {
        let mut arr = [Mat4::IDENTITY.to_cols_array_2d(); MAX_BONES];
        for (i, m) in self.bone_matrices.iter().enumerate() {
            arr[i] = m.to_cols_array_2d();
        }
        arr
    }
}

fn sample_track(track: &[Keyframe], t: f32) -> (Vec3, Quat) {
    if track.is_empty() {
        return (Vec3::ZERO, Quat::IDENTITY);
    }
    if track.len() == 1 || t <= track[0].time {
        return (track[0].pos, track[0].rot);
    }
    for w in track.windows(2) {
        if t <= w[1].time {
            let span = (w[1].time - w[0].time).max(0.0001);
            let alpha = ((t - w[0].time) / span).clamp(0.0, 1.0);
            return (
                w[0].pos.lerp(w[1].pos, alpha),
                w[0].rot.slerp(w[1].rot, alpha),
            );
        }
    }
    let last = track.last().unwrap();
    (last.pos, last.rot)
}

fn push_box(
    vertices: &mut Vec<SkinnedVertex>,
    indices: &mut Vec<u16>,
    center: Vec3,
    size: Vec3,
    color: [f32; 3],
    bone: u32,
) {
    let h = size * 0.5;
    let base = vertices.len() as u16;
    let joints = [bone, 0, 0, 0];
    let weights = [1.0, 0.0, 0.0, 0.0];

    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        ([0.0, 0.0, 1.0], [[-h.x, -h.y, h.z], [h.x, -h.y, h.z], [h.x, h.y, h.z], [-h.x, h.y, h.z]]),
        ([0.0, 0.0, -1.0], [[h.x, -h.y, -h.z], [-h.x, -h.y, -h.z], [-h.x, h.y, -h.z], [h.x, h.y, -h.z]]),
        ([1.0, 0.0, 0.0], [[h.x, -h.y, h.z], [h.x, -h.y, -h.z], [h.x, h.y, -h.z], [h.x, h.y, h.z]]),
        ([-1.0, 0.0, 0.0], [[-h.x, -h.y, -h.z], [-h.x, -h.y, h.z], [-h.x, h.y, h.z], [-h.x, h.y, -h.z]]),
        ([0.0, 1.0, 0.0], [[-h.x, h.y, h.z], [h.x, h.y, h.z], [h.x, h.y, -h.z], [-h.x, h.y, -h.z]]),
        ([0.0, -1.0, 0.0], [[-h.x, -h.y, -h.z], [h.x, -h.y, -h.z], [h.x, -h.y, h.z], [-h.x, -h.y, h.z]]),
    ];

    for (fi, (normal, corners)) in faces.iter().enumerate() {
        for p in corners {
            vertices.push(SkinnedVertex {
                position: [center.x + p[0], center.y + p[1], center.z + p[2]],
                normal: *normal,
                color,
                joints,
                weights,
            });
        }
        let fb = base + (fi as u16) * 4;
        indices.extend_from_slice(&[fb, fb + 1, fb + 2, fb, fb + 2, fb + 3]);
    }
}
