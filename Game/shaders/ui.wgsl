struct UiUniform {
    screen_size: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0)
var<uniform> ui: UiUniform;

@group(0) @binding(1)
var font_tex: texture_2d<f32>;

@group(0) @binding(2)
var font_sampler: sampler;

struct UiVertexInput {
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) mode: f32, // 0.0 = sólido, 1.0 = glifo da fonte
};

struct UiVertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) mode: f32,
};

@vertex
fn vs_main(in: UiVertexInput) -> UiVertexOutput {
    var out: UiVertexOutput;
    let ndc_x = (in.pos.x / ui.screen_size.x) * 2.0 - 1.0;
    let ndc_y = 1.0 - (in.pos.y / ui.screen_size.y) * 2.0;
    out.clip_pos = vec4<f32>(ndc_x, ndc_y, 0.0, 1.0);
    out.uv = in.uv;
    out.color = in.color;
    out.mode = in.mode;
    return out;
}

@fragment
fn fs_main(in: UiVertexOutput) -> @location(0) vec4<f32> {
    if (in.mode > 0.5) {
        let alpha = textureSample(font_tex, font_sampler, in.uv).r;
        if (alpha < 0.1) {
            discard;
        }
        return vec4<f32>(in.color.rgb, in.color.a * alpha);
    }
    return in.color;
}
