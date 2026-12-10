use glam::Vec3;

use crate::renderer::{InstanceRaw, Vertex};
use super::game_object::{Aabb, GameObject};

pub const TERRAIN_GRID_SIZE: usize = 257;
pub const TERRAIN_WORLD_SIZE: f32 = 1000.0;

pub struct TerrainObject {
    pub grid_size: usize,
    pub world_size: f32,
    pub heights: Vec<f32>,
    pub dirty: bool,
    pub version: u64,
}

impl TerrainObject {
    pub fn new() -> Self {
        let count = TERRAIN_GRID_SIZE * TERRAIN_GRID_SIZE;
        Self {
            grid_size: TERRAIN_GRID_SIZE,
            world_size: TERRAIN_WORLD_SIZE,
            heights: vec![0.0; count],
            dirty: true,
            version: 1,
        }
    }

    #[inline]
    pub fn half_size(&self) -> f32 {
        self.world_size * 0.5
    }

    #[inline]
    pub fn cell_size(&self) -> f32 {
        self.world_size / (self.grid_size - 1) as f32
    }

    #[inline]
    pub fn idx(&self, gx: usize, gz: usize) -> usize {
        gz * self.grid_size + gx
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
        self.version = self.version.wrapping_add(1);
    }

    pub fn reset_flat(&mut self) {
        self.heights.fill(0.0);
        self.mark_dirty();
    }

    /// Amostragem bilinear da altura do terreno em coordenadas de mundo (x, z)
    pub fn sample_height(&self, x: f32, z: f32) -> f32 {
        let half = self.half_size();
        let cell = self.cell_size();
        let fx = ((x + half) / cell).clamp(0.0, (self.grid_size - 1) as f32);
        let fz = ((z + half) / cell).clamp(0.0, (self.grid_size - 1) as f32);

        let x0 = (fx.floor() as usize).min(self.grid_size - 2);
        let z0 = (fz.floor() as usize).min(self.grid_size - 2);
        let tx = fx - x0 as f32;
        let tz = fz - z0 as f32;

        let h00 = self.heights[self.idx(x0, z0)];
        let h10 = self.heights[self.idx(x0 + 1, z0)];
        let h01 = self.heights[self.idx(x0, z0 + 1)];
        let h11 = self.heights[self.idx(x0 + 1, z0 + 1)];

        let hx0 = h00 + (h10 - h00) * tx;
        let hx1 = h01 + (h11 - h01) * tx;
        hx0 + (hx1 - hx0) * tz
    }

    #[allow(dead_code)]
    pub fn sample_normal(&self, x: f32, z: f32) -> Vec3 {
        let eps = self.cell_size() * 0.5;
        let hl = self.sample_height(x - eps, z);
        let hr = self.sample_height(x + eps, z);
        let hd = self.sample_height(x, z - eps);
        let hu = self.sample_height(x, z + eps);
        Vec3::new(hl - hr, 2.0 * eps, hd - hu).normalize_or_zero()
    }

    /// Brush de terraformagem (raise = true sobe, false abaixa)
    pub fn apply_brush(&mut self, cx: f32, cz: f32, radius: f32, strength: f32, raise: bool) {
        let half = self.half_size();
        let cell = self.cell_size();
        let r = radius.max(0.5);
        let dir = if raise { 1.0 } else { -1.0 };

        let min_gx = (((cx - r + half) / cell).floor() as isize).max(0) as usize;
        let max_gx = (((cx + r + half) / cell).ceil() as isize).min((self.grid_size - 1) as isize) as usize;
        let min_gz = (((cz - r + half) / cell).floor() as isize).max(0) as usize;
        let max_gz = (((cz + r + half) / cell).ceil() as isize).min((self.grid_size - 1) as isize) as usize;

        let mut modified = false;
        for gz in min_gz..=max_gz {
            let wz = -half + gz as f32 * cell;
            for gx in min_gx..=max_gx {
                let wx = -half + gx as f32 * cell;
                let dist = ((wx - cx).powi(2) + (wz - cz).powi(2)).sqrt();
                if dist <= r {
                    let t = dist / r;
                    let falloff = 0.5 * (1.0 + (std::f32::consts::PI * t).cos());
                    let i = self.idx(gx, gz);
                    self.heights[i] = (self.heights[i] + dir * strength * falloff).clamp(-20.0, 60.0);
                    modified = true;
                }
            }
        }

        if modified {
            self.mark_dirty();
        }
    }

    /// Raycast preciso contra o heightmap via ray-marching + busca binária
    pub fn raycast(&self, origin: Vec3, dir: Vec3) -> Option<Vec3> {
        let dir = dir.normalize_or_zero();
        if dir.length_squared() < 0.001 {
            return None;
        }

        let max_dist = 900.0;
        let step = 1.25;
        let mut prev_t = 0.0;
        let mut prev_diff = origin.y - self.sample_height(origin.x, origin.z);

        let mut t = step;
        while t <= max_dist {
            let p = origin + dir * t;
            let h = self.sample_height(p.x, p.z);
            let diff = p.y - h;
            if diff <= 0.0 && prev_diff >= 0.0 {
                // Refinamento por busca binária
                let mut lo = prev_t;
                let mut hi = t;
                for _ in 0..8 {
                    let mid = 0.5 * (lo + hi);
                    let mp = origin + dir * mid;
                    if mp.y - self.sample_height(mp.x, mp.z) > 0.0 {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let hit = origin + dir * (0.5 * (lo + hi));
                let half = self.half_size();
                if hit.x.abs() <= half && hit.z.abs() <= half {
                    return Some(Vec3::new(hit.x, self.sample_height(hit.x, hit.z), hit.z));
                }
                return None;
            }
            prev_t = t;
            prev_diff = diff;
            t += step;
        }
        None
    }

    /// Geração procedural fBm + platô suave no spawn + erosão hidráulica/térmica
    pub fn generate_procedural(
        &mut self,
        seed: u32,
        amplitude: f32,
        frequency: f32,
        octaves: u32,
        erosion_iterations: u32,
    ) {
        let half = self.half_size();
        let cell = self.cell_size();
        let octs = octaves.clamp(1, 8);

        for gz in 0..self.grid_size {
            let wz = -half + gz as f32 * cell;
            for gx in 0..self.grid_size {
                let wx = -half + gx as f32 * cell;

                let mut amp = 1.0;
                let mut freq = frequency;
                let mut sum = 0.0;
                let mut norm = 0.0;

                for oct in 0..octs {
                    let n = value_noise_2d(
                        wx * freq + (oct as f32) * 37.3,
                        wz * freq - (oct as f32) * 53.7,
                        seed.wrapping_add(oct.wrapping_mul(1013)),
                    );
                    sum += n * amp;
                    norm += amp;
                    amp *= 0.5;
                    freq *= 2.03;
                }

                let mut h = ((sum / norm) * 2.0 - 1.0) * amplitude;

                // Mantém o centro (spawn do player) relativamente suave
                let dist_center = (wx * wx + wz * wz).sqrt();
                let center_blend = ((dist_center - 8.0) / 22.0).clamp(0.0, 1.0);
                let smooth_blend = center_blend * center_blend * (3.0 - 2.0 * center_blend);
                h *= smooth_blend;

                let idx = self.idx(gx, gz);
                self.heights[idx] = h;
            }
        }

        if erosion_iterations > 0 {
            self.apply_erosion(erosion_iterations, seed.wrapping_add(99991));
        } else {
            self.mark_dirty();
        }
    }

    /// Erosão hidráulica por gotas + erosão térmica de talude
    pub fn apply_erosion(&mut self, droplets: u32, seed: u32) {
        let n = self.grid_size;
        let max_coord = (n - 2) as f32;
        let mut rng = seed.max(1);

        let mut next_rand = || -> f32 {
            rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
            ((rng >> 8) as f32) / ((u32::MAX >> 8) as f32)
        };

        let inertia = 0.15;
        let sediment_capacity_factor = 4.0;
        let min_sediment_capacity = 0.01;
        let erode_speed = 0.30;
        let deposit_speed = 0.30;
        let evaporate_speed = 0.02;
        let gravity = 4.0;
        let max_steps = 36;

        for _ in 0..droplets {
            let mut px = 1.0 + next_rand() * (max_coord - 1.0);
            let mut pz = 1.0 + next_rand() * (max_coord - 1.0);
            let mut dir_x = 0.0_f32;
            let mut dir_z = 0.0_f32;
            let mut speed = 1.0_f32;
            let mut water = 1.0_f32;
            let mut sediment = 0.0_f32;

            for _ in 0..max_steps {
                let gx = (px as usize).min(n - 2);
                let gz = (pz as usize).min(n - 2);
                let u = px - gx as f32;
                let v = pz - gz as f32;

                let i00 = self.idx(gx, gz);
                let i10 = self.idx(gx + 1, gz);
                let i01 = self.idx(gx, gz + 1);
                let i11 = self.idx(gx + 1, gz + 1);

                let h00 = self.heights[i00];
                let h10 = self.heights[i10];
                let h01 = self.heights[i01];
                let h11 = self.heights[i11];

                let grad_x = (h10 - h00) * (1.0 - v) + (h11 - h01) * v;
                let grad_z = (h01 - h00) * (1.0 - u) + (h11 - h10) * u;
                let height = h00 * (1.0 - u) * (1.0 - v)
                    + h10 * u * (1.0 - v)
                    + h01 * (1.0 - u) * v
                    + h11 * u * v;

                dir_x = dir_x * inertia - grad_x * (1.0 - inertia);
                dir_z = dir_z * inertia - grad_z * (1.0 - inertia);
                let len = (dir_x * dir_x + dir_z * dir_z).sqrt();
                if len > 1e-5 {
                    dir_x /= len;
                    dir_z /= len;
                } else {
                    let ang = next_rand() * std::f32::consts::TAU;
                    dir_x = ang.cos();
                    dir_z = ang.sin();
                }

                let new_px = px + dir_x;
                let new_pz = pz + dir_z;
                if new_px < 1.0 || new_px >= max_coord || new_pz < 1.0 || new_pz >= max_coord {
                    break;
                }

                let ngx = new_px as usize;
                let ngz = new_pz as usize;
                let nu = new_px - ngx as f32;
                let nv = new_pz - ngz as f32;
                let new_height = self.heights[self.idx(ngx, ngz)] * (1.0 - nu) * (1.0 - nv)
                    + self.heights[self.idx(ngx + 1, ngz)] * nu * (1.0 - nv)
                    + self.heights[self.idx(ngx, ngz + 1)] * (1.0 - nu) * nv
                    + self.heights[self.idx(ngx + 1, ngz + 1)] * nu * nv;

                let delta_h = new_height - height;
                let capacity = (-delta_h * speed * water * sediment_capacity_factor)
                    .max(min_sediment_capacity);

                if sediment > capacity || delta_h > 0.0 {
                    let amount = if delta_h > 0.0 {
                        delta_h.min(sediment)
                    } else {
                        (sediment - capacity) * deposit_speed
                    };
                    sediment -= amount;
                    self.heights[i00] += amount * (1.0 - u) * (1.0 - v);
                    self.heights[i10] += amount * u * (1.0 - v);
                    self.heights[i01] += amount * (1.0 - u) * v;
                    self.heights[i11] += amount * u * v;
                } else {
                    let amount = ((capacity - sediment) * erode_speed).min(-delta_h.min(0.0) + 0.08);
                    sediment += amount;
                    self.heights[i00] -= amount * (1.0 - u) * (1.0 - v);
                    self.heights[i10] -= amount * u * (1.0 - v);
                    self.heights[i01] -= amount * (1.0 - u) * v;
                    self.heights[i11] -= amount * u * v;
                }

                speed = (speed * speed + (-delta_h) * gravity).max(0.05).sqrt();
                water *= 1.0 - evaporate_speed;
                px = new_px;
                pz = new_pz;
            }
        }

        // Passo leve de erosão térmica para suavizar picos agudos
        let talus = self.cell_size() * 0.85;
        let mut temp = self.heights.clone();
        for _ in 0..2 {
            for gz in 1..(n - 1) {
                for gx in 1..(n - 1) {
                    let c = self.heights[self.idx(gx, gz)];
                    let neighbors = [
                        self.idx(gx - 1, gz),
                        self.idx(gx + 1, gz),
                        self.idx(gx, gz - 1),
                        self.idx(gx, gz + 1),
                    ];
                    let mut max_diff = 0.0_f32;
                    let mut target = 0usize;
                    for &ni in &neighbors {
                        let d = c - self.heights[ni];
                        if d > max_diff {
                            max_diff = d;
                            target = ni;
                        }
                    }
                    if max_diff > talus {
                        let transfer = (max_diff - talus) * 0.25;
                        temp[self.idx(gx, gz)] -= transfer;
                        temp[target] += transfer;
                    }
                }
            }
            self.heights.copy_from_slice(&temp);
        }

        self.mark_dirty();
    }

    pub fn build_mesh(&self) -> (Vec<Vertex>, Vec<u32>) {
        let n = self.grid_size;
        let half = self.half_size();
        let cell = self.cell_size();

        let mut vertices = Vec::with_capacity(n * n);
        for gz in 0..n {
            let wz = -half + gz as f32 * cell;
            for gx in 0..n {
                let wx = -half + gx as f32 * cell;
                let h = self.heights[self.idx(gx, gz)];

                let hl = self.heights[self.idx(gx.saturating_sub(1), gz)];
                let hr = self.heights[self.idx((gx + 1).min(n - 1), gz)];
                let hd = self.heights[self.idx(gx, gz.saturating_sub(1))];
                let hu = self.heights[self.idx(gx, (gz + 1).min(n - 1))];
                let normal = Vec3::new(hl - hr, 2.0 * cell, hd - hu).normalize_or_zero();

                let slope = 1.0 - normal.y;
                let color = if slope > 0.28 {
                    // Encosta rochosa
                    [0.44, 0.41, 0.37]
                } else if h < -1.2 {
                    // Vale arenoso/úmido
                    [0.42, 0.45, 0.30]
                } else if h > 14.0 {
                    // Picos claros
                    [0.72, 0.75, 0.78]
                } else if h > 7.0 {
                    // Grama alpina
                    [0.32, 0.50, 0.26]
                } else {
                    // Grama padrão
                    [0.28, 0.56, 0.28]
                };

                vertices.push(Vertex {
                    position: [wx, h, wz],
                    normal: [normal.x, normal.y, normal.z],
                    color,
                });
            }
        }

        let mut indices = Vec::with_capacity((n - 1) * (n - 1) * 6);
        for gz in 0..(n - 1) {
            for gx in 0..(n - 1) {
                let tl = (gz * n + gx) as u32;
                let tr = tl + 1;
                let bl = ((gz + 1) * n + gx) as u32;
                let br = bl + 1;
                // Winding CCW visto de cima (+Y)
                indices.extend_from_slice(&[tl, bl, tr, tr, bl, br]);
            }
        }

        (vertices, indices)
    }
}

impl GameObject for TerrainObject {
    fn collect_instances(&self, _out: &mut Vec<InstanceRaw>) {
        // O terreno usa seu próprio mesh dinâmico (terrain_vb/terrain_ib) no Renderer
    }

    fn get_world_bounds(&self) -> Aabb {
        Aabb::from_center_size(
            Vec3::new(0.0, 10.0, 0.0),
            Vec3::new(self.world_size, 80.0, self.world_size),
        )
    }
}

fn hash_2d(ix: i32, iz: i32, seed: u32) -> f32 {
    let mut h = (ix as u32).wrapping_mul(374761393)
        ^ (iz as u32).wrapping_mul(668265263)
        ^ seed.wrapping_mul(1442695041);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0x00FF_FFFF) as f32 / 16777215.0
}

fn value_noise_2d(x: f32, z: f32, seed: u32) -> f32 {
    let ix = x.floor() as i32;
    let iz = z.floor() as i32;
    let fx = x - ix as f32;
    let fz = z - iz as f32;

    let ux = fx * fx * fx * (fx * (fx * 6.0 - 15.0) + 10.0);
    let uz = fz * fz * fz * (fz * (fz * 6.0 - 15.0) + 10.0);

    let a = hash_2d(ix, iz, seed);
    let b = hash_2d(ix + 1, iz, seed);
    let c = hash_2d(ix, iz + 1, seed);
    let d = hash_2d(ix + 1, iz + 1, seed);

    let ab = a + (b - a) * ux;
    let cd = c + (d - c) * ux;
    ab + (cd - ab) * uz
}
