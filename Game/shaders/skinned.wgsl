struct CameraUniform {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    sun_dir: vec4<f32>,
    cascade_splits: vec4<f32>,
    light_view_proj: array<mat4x4<f32>, 3>,
};

struct SkinnedUniform {
    model: mat4x4<f32>,
    tint: vec4<f32>,
    bones: array<mat4x4<f32>, 64>,
};

@group(0) @binding(0)
var<uniform> camera: CameraUniform;

@group(0) @binding(1)
var shadow_map: texture_depth_2d_array;

@group(0) @binding(2)
var shadow_sampler: sampler_comparison;

@group(1) @binding(0)
var<uniform> skinned: SkinnedUniform;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) joints: vec4<u32>,
    @location(4) weights: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) color: vec3<f32>,
};

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    let skin_matrix =
        skinned.bones[in.joints.x] * in.weights.x +
        skinned.bones[in.joints.y] * in.weights.y +
        skinned.bones[in.joints.z] * in.weights.z +
        skinned.bones[in.joints.w] * in.weights.w;

    let world_matrix = skinned.model * skin_matrix;
    let world_position = world_matrix * vec4<f32>(in.position, 1.0);
    let world_normal = normalize((world_matrix * vec4<f32>(in.normal, 0.0)).xyz);

    var out: VertexOutput;
    out.clip_position = camera.view_proj * world_position;
    out.world_pos = world_position.xyz;
    out.world_normal = world_normal;
    out.color = in.color * skinned.tint.rgb;
    return out;
}

fn sample_cascade_pcf(cascade_idx: i32, world_pos: vec3<f32>, normal: vec3<f32>) -> f32 {
    let bias_scale = select(select(0.06, 0.025, cascade_idx == 1), 0.012, cascade_idx == 0);
    let biased_pos = world_pos + normal * bias_scale;

    let light_clip = camera.light_view_proj[cascade_idx] * vec4<f32>(biased_pos, 1.0);
    let ndc = light_clip.xyz / light_clip.w;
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

fn compute_shadow(world_pos: vec3<f32>, normal: vec3<f32>) -> f32 {
    let dist = length(camera.camera_pos.xyz - world_pos);
    let s0 = camera.cascade_splits.x;
    let s1 = camera.cascade_splits.y;
    if (dist < s0) {
        return sample_cascade_pcf(0, world_pos, normal);
    } else if (dist < s1) {
        return sample_cascade_pcf(1, world_pos, normal);
    }
    return 1.0;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let normal = normalize(in.world_normal);
    let sun_dir = normalize(camera.sun_dir.xyz);
    let view_dir = normalize(camera.camera_pos.xyz - in.world_pos);

    let ndotl = max(dot(normal, sun_dir), 0.0);
    let shadow = compute_shadow(in.world_pos, normal);

    let ambient = vec3<f32>(0.26, 0.30, 0.36);
    let sun_color = vec3<f32>(1.0, 0.95, 0.86) * 0.98 * shadow;
    let fresnel = pow(1.0 - max(dot(normal, view_dir), 0.0), 3.0) * camera.sun_dir.w * ndotl * shadow;

    let lit = in.color * (ambient + sun_color * ndotl) + vec3<f32>(fresnel);
    return vec4<f32>(lit, 1.0);
}
