struct CameraUniform {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    sun_dir: vec4<f32>,
    cascade_splits: vec4<f32>, // xyz = distâncias máximas dos cascades 0, 1, 2
    light_view_proj: array<mat4x4<f32>, 3>,
};

@group(0) @binding(0)
var<uniform> camera: CameraUniform;

@group(0) @binding(1)
var shadow_map: texture_depth_2d_array;

@group(0) @binding(2)
var shadow_sampler: sampler_comparison;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
};

struct InstanceInput {
    @location(3) model_col0: vec4<f32>,
    @location(4) model_col1: vec4<f32>,
    @location(5) model_col2: vec4<f32>,
    @location(6) model_col3: vec4<f32>,
    @location(7) tint: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) is_terrain: f32,
};

@vertex
fn vs_main(model: VertexInput, instance: InstanceInput) -> VertexOutput {
    let model_matrix = mat4x4<f32>(
        instance.model_col0,
        instance.model_col1,
        instance.model_col2,
        instance.model_col3,
    );

    let world_position = model_matrix * vec4<f32>(model.position, 1.0);
    let world_normal = normalize((model_matrix * vec4<f32>(model.normal, 0.0)).xyz);

    var out: VertexOutput;
    out.clip_position = camera.view_proj * world_position;
    out.world_pos = world_position.xyz;
    out.world_normal = world_normal;
    out.color = model.color * instance.tint.rgb;
    out.is_terrain = instance.tint.a;
    return out;
}

fn sample_cascade_pcf(cascade_idx: i32, world_pos: vec3<f32>, normal: vec3<f32>, sun_dir: vec3<f32>) -> f32 {
    let bias_scale = select(select(0.06, 0.025, cascade_idx == 1), 0.012, cascade_idx == 0);
    let biased_pos = world_pos + normal * bias_scale;

    let light_clip = camera.light_view_proj[cascade_idx] * vec4<f32>(biased_pos, 1.0);
    let ndc = light_clip.xyz / light_clip.w;

    // Converte NDC (-1..1) para UV (0..1, invertendo Y)
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    let depth = ndc.z;

    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || depth < 0.0 || depth > 1.0) {
        return 1.0;
    }

    let texel_size = camera.cascade_splits.w;
    var sum = 0.0;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let offset = vec2<f32>(f32(x), f32(y)) * texel_size;
            sum += textureSampleCompareLevel(
                shadow_map,
                shadow_sampler,
                uv + offset,
                cascade_idx,
                depth - 0.0004
            );
        }
    }
    return sum / 9.0;
}

fn compute_shadow(world_pos: vec3<f32>, normal: vec3<f32>, sun_dir: vec3<f32>) -> f32 {
    let dist = length(camera.camera_pos.xyz - world_pos);
    let s0 = camera.cascade_splits.x;
    let s1 = camera.cascade_splits.y;
    let s2 = camera.cascade_splits.z;

    if (dist < s0) {
        let c0 = sample_cascade_pcf(0, world_pos, normal, sun_dir);
        let blend_start = s0 * 0.80;
        if (dist > blend_start) {
            let c1 = sample_cascade_pcf(1, world_pos, normal, sun_dir);
            let t = (dist - blend_start) / (s0 - blend_start);
            return mix(c0, c1, t);
        }
        return c0;
    } else if (dist < s1) {
        let c1 = sample_cascade_pcf(1, world_pos, normal, sun_dir);
        let blend_start = s1 * 0.80;
        if (dist > blend_start) {
            let c2 = sample_cascade_pcf(2, world_pos, normal, sun_dir);
            let t = (dist - blend_start) / (s1 - blend_start);
            return mix(c1, c2, t);
        }
        return c1;
    } else if (dist < s2) {
        let c2 = sample_cascade_pcf(2, world_pos, normal, sun_dir);
        let fade_start = s2 * 0.85;
        if (dist > fade_start) {
            let t = (dist - fade_start) / (s2 - fade_start);
            return mix(c2, 1.0, t);
        }
        return c2;
    }
    return 1.0;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let normal = normalize(in.world_normal);
    let sun_dir = normalize(camera.sun_dir.xyz);
    let view_dir = normalize(camera.camera_pos.xyz - in.world_pos);

    var base_color = in.color;

    // Grid sutil no terreno
    if (in.is_terrain > 0.5) {
        let cell = floor(in.world_pos.xz * 0.5);
        let checker = ((i32(cell.x) + i32(cell.y)) & 1);
        if (checker == 0) {
            base_color *= 0.92;
        }
    }

    let ndotl = max(dot(normal, sun_dir), 0.0);
    let shadow = compute_shadow(in.world_pos, normal, sun_dir);

    let ambient = vec3<f32>(0.24, 0.28, 0.35);
    let sun_color = vec3<f32>(1.0, 0.95, 0.86) * 0.98 * shadow;

    // Fresnel sutil aplicado apenas fora das áreas de sombra (conforme CLAUDE.md 6.4)
    let fresnel_base = pow(1.0 - max(dot(normal, view_dir), 0.0), 3.0);
    let fresnel = fresnel_base * 0.14 * ndotl * shadow;

    let lit = base_color * (ambient + sun_color * ndotl) + vec3<f32>(fresnel);

    // Fog de distância
    let dist = length(camera.camera_pos.xyz - in.world_pos);
    let fog_factor = clamp((dist - 55.0) / 160.0, 0.0, 1.0);
    let sky_color = vec3<f32>(0.53, 0.72, 0.92);

    let final_color = mix(lit, sky_color, fog_factor);
    return vec4<f32>(final_color, 1.0);
}
