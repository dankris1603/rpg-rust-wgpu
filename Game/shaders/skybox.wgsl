struct SkyUniform {
    inv_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    sun_dir: vec4<f32>,
    params: vec4<f32>, // x = time, y = sun_size, z = cloud_density, w = enabled
};

@group(0) @binding(0)
var<uniform> sky: SkyUniform;

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VertexOutput {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    var out: VertexOutput;
    out.clip_pos = vec4<f32>(pos[vid], 1.0, 1.0);
    out.ndc = pos[vid];
    return out;
}

fn hash21(p: vec2<f32>) -> f32 {
    let p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    let p3b = p3 + dot(p3, p3.yzx + 33.33);
    return fract((p3b.x + p3b.y) * p3b.z);
}

fn noise2d(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm_clouds(p: vec2<f32>) -> f32 {
    var v = 0.0;
    var amp = 0.5;
    var freq = p;
    for (var i = 0; i < 4; i = i + 1) {
        v += amp * noise2d(freq);
        freq = freq * 2.07 + vec2<f32>(13.1, 7.7);
        amp *= 0.5;
    }
    return v;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let world_far = sky.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let ray_dir = normalize(world_far.xyz / world_far.w - sky.camera_pos.xyz);

    if (sky.params.w < 0.5) {
        return vec4<f32>(0.53, 0.72, 0.92, 1.0);
    }

    let sun_dir = normalize(sky.sun_dir.xyz);
    let sun_elev = clamp(sun_dir.y, -0.4, 1.0);
    let day_factor = smoothstep(-0.12, 0.28, sun_elev);
    let sunset_factor = smoothstep(-0.18, 0.05, sun_elev) * (1.0 - smoothstep(0.05, 0.35, sun_elev));

    // Cores dinâmicas do céu por altura do sol
    let day_zenith = vec3<f32>(0.16, 0.42, 0.85);
    let day_horizon = vec3<f32>(0.62, 0.79, 0.95);
    let night_zenith = vec3<f32>(0.02, 0.04, 0.10);
    let night_horizon = vec3<f32>(0.06, 0.09, 0.16);
    let sunset_horizon = vec3<f32>(0.96, 0.48, 0.24);

    var zenith = mix(night_zenith, day_zenith, day_factor);
    var horizon = mix(night_horizon, day_horizon, day_factor);
    horizon = mix(horizon, sunset_horizon, sunset_factor * 0.82);

    let up_t = pow(clamp(ray_dir.y, 0.0, 1.0), 0.55);
    var col = mix(horizon, zenith, up_t);

    // Solo escuro abaixo do horizonte
    if (ray_dir.y < 0.0) {
        let ground = mix(vec3<f32>(0.04, 0.05, 0.07), vec3<f32>(0.24, 0.29, 0.33), day_factor);
        col = mix(horizon, ground, clamp(-ray_dir.y * 4.0, 0.0, 1.0));
    }

    // Disco solar e halo atmosférico
    let sun_dot = max(dot(ray_dir, sun_dir), 0.0);
    let sun_size = max(sky.params.y, 0.005);
    let sun_disc = smoothstep(1.0 - sun_size * 0.025, 1.0 - sun_size * 0.008, sun_dot);
    let sun_halo = pow(sun_dot, 10.0) * (0.35 + 0.45 * sunset_factor);
    let sun_col = mix(vec3<f32>(1.0, 0.55, 0.25), vec3<f32>(1.0, 0.95, 0.84), smoothstep(0.0, 0.35, sun_elev));
    col += sun_col * (sun_halo + sun_disc * 2.4) * smoothstep(-0.15, 0.05, sun_elev);

    // Nuvens procedurais suaves acima do horizonte
    let cloud_density = sky.params.z;
    if (ray_dir.y > 0.02 && cloud_density > 0.01) {
        let cloud_uv = (ray_dir.xz / (ray_dir.y + 0.14)) * 1.4 + vec2<f32>(sky.params.x * 0.015, sky.params.x * 0.006);
        let n = fbm_clouds(cloud_uv);
        let mask = smoothstep(0.52 - cloud_density * 0.15, 0.82, n) * smoothstep(0.02, 0.22, ray_dir.y);
        let cloud_lit = mix(vec3<f32>(0.18, 0.22, 0.30), vec3<f32>(1.0, 0.97, 0.94), day_factor);
        let cloud_col = mix(cloud_lit, vec3<f32>(1.0, 0.68, 0.48), sunset_factor * 0.7);
        col = mix(col, cloud_col, mask * 0.65 * cloud_density);
    }

    return vec4<f32>(max(col, vec3<f32>(0.0)), 1.0);
}
