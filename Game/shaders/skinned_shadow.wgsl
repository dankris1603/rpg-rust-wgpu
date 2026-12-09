struct ShadowUniform {
    light_view_proj: mat4x4<f32>,
};

struct SkinnedUniform {
    model: mat4x4<f32>,
    tint: vec4<f32>,
    bones: array<mat4x4<f32>, 64>,
};

@group(0) @binding(0)
var<uniform> shadow: ShadowUniform;

@group(1) @binding(0)
var<uniform> skinned: SkinnedUniform;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) joints: vec4<u32>,
    @location(4) weights: vec4<f32>,
};

@vertex
fn vs_main(in: VertexInput) -> @builtin(position) vec4<f32> {
    let skin_matrix =
        skinned.bones[in.joints.x] * in.weights.x +
        skinned.bones[in.joints.y] * in.weights.y +
        skinned.bones[in.joints.z] * in.weights.z +
        skinned.bones[in.joints.w] * in.weights.w;

    let world_position = skinned.model * skin_matrix * vec4<f32>(in.position, 1.0);
    return shadow.light_view_proj * world_position;
}
