struct BloomUniform {
    texel_dir: vec4<f32>, // xy = direção * texel_size, z = threshold, w = soft_knee
};

@group(0) @binding(0)
var<uniform> bloom: BloomUniform;

@group(0) @binding(1)
var src_tex: texture_2d<f32>;

@group(0) @binding(2)
var src_samp: sampler;

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VertexOutput {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    var out: VertexOutput;
    out.clip_pos = vec4<f32>(pos[vid], 0.0, 1.0);
    out.uv = vec2<f32>(pos[vid].x * 0.5 + 0.5, -pos[vid].y * 0.5 + 0.5);
    return out;
}

// Sanitização contra NaN/Inf/negativos para evitar artefatos de caixa preta no Bloom
fn sanitize_rgb(c: vec3<f32>) -> vec3<f32> {
    let clamped = clamp(c, vec3<f32>(0.0), vec3<f32>(32.0));
    return select(clamped, vec3<f32>(0.0), clamped != clamped);
}

@fragment
fn fs_prefilter(in: VertexOutput) -> @location(0) vec4<f32> {
    let c = sanitize_rgb(textureSampleLevel(src_tex, src_samp, in.uv, 0.0).rgb);
    let brightness = max(c.r, max(c.g, c.b));
    let threshold = bloom.texel_dir.z;
    let knee = max(bloom.texel_dir.w, 0.05);
    let soft = clamp(brightness - threshold + knee, 0.0, 2.0 * knee);
    let soft_contrib = (soft * soft) / (4.0 * knee);
    let contrib = max(soft_contrib, brightness - threshold) / max(brightness, 0.0001);
    let out_rgb = sanitize_rgb(c * max(contrib, 0.0));
    return vec4<f32>(out_rgb, 1.0);
}

@fragment
fn fs_blur(in: VertexOutput) -> @location(0) vec4<f32> {
    let weights = array<f32, 5>(0.227027, 0.1945946, 0.1216216, 0.054054, 0.016216);
    let step_uv = bloom.texel_dir.xy;

    var acc = sanitize_rgb(textureSampleLevel(src_tex, src_samp, in.uv, 0.0).rgb) * weights[0];
    for (var i = 1; i < 5; i = i + 1) {
        let off = step_uv * f32(i);
        let s1 = sanitize_rgb(textureSampleLevel(src_tex, src_samp, clamp(in.uv + off, vec2<f32>(0.001), vec2<f32>(0.999)), 0.0).rgb);
        let s2 = sanitize_rgb(textureSampleLevel(src_tex, src_samp, clamp(in.uv - off, vec2<f32>(0.001), vec2<f32>(0.999)), 0.0).rgb);
        acc += (s1 + s2) * weights[i];
    }
    return vec4<f32>(sanitize_rgb(acc), 1.0);
}
