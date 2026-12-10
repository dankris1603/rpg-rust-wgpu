struct SsaoUniform {
    inv_proj: mat4x4<f32>,
    proj: mat4x4<f32>,
    screen_size: vec4<f32>, // xy = full res, zw = 1/full res
    params: vec4<f32>,      // x = radius, y = bias, z = intensity, w = enabled
};

@group(0) @binding(0)
var<uniform> u: SsaoUniform;

@group(0) @binding(1)
var depth_tex: texture_depth_2d;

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

fn load_depth(uv: vec2<f32>) -> f32 {
    let dims = vec2<i32>(u.screen_size.xy);
    let px = clamp(vec2<i32>(uv * u.screen_size.xy), vec2<i32>(0), dims - vec2<i32>(1));
    return textureLoad(depth_tex, px, 0);
}

fn view_pos_from_depth(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, (1.0 - uv.y) * 2.0 - 1.0, depth, 1.0);
    let v = u.inv_proj * ndc;
    return v.xyz / v.w;
}

fn interleaved_gradient_noise(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    if (u.params.w < 0.5) {
        return vec4<f32>(1.0, 1.0, 1.0, 1.0);
    }

    let depth = load_depth(in.uv);
    if (depth >= 0.9999) {
        return vec4<f32>(1.0, 1.0, 1.0, 1.0);
    }

    let pos = view_pos_from_depth(in.uv, depth);

    // Reconstrução de normal em view-space usando diferenças vizinhas (estável nas bordas)
    let texel = u.screen_size.zw;
    let d_r = load_depth(in.uv + vec2<f32>(texel.x, 0.0));
    let d_u = load_depth(in.uv - vec2<f32>(0.0, texel.y));
    let p_r = view_pos_from_depth(in.uv + vec2<f32>(texel.x, 0.0), d_r);
    let p_u = view_pos_from_depth(in.uv - vec2<f32>(0.0, texel.y), d_u);
    let normal = normalize(cross(p_r - pos, p_u - pos));

    let radius = max(u.params.x, 0.1);
    let bias = u.params.y;
    let intensity = u.params.z;

    let angle = interleaved_gradient_noise(in.clip_pos.xy) * 6.2831853;
    let ca = cos(angle);
    let sa = sin(angle);

    // Kernel compacto de 12 direções distribuídas em espiral
    var occ = 0.0;
    let samples = 12;
    for (var i = 0; i < samples; i = i + 1) {
        let fi = (f32(i) + 0.5) / f32(samples);
        let theta = fi * 15.0;
        let dir2 = vec2<f32>(cos(theta), sin(theta));
        let rot_dir = vec2<f32>(dir2.x * ca - dir2.y * sa, dir2.x * sa + dir2.y * ca);

        var offset_v = vec3<f32>(rot_dir * (0.25 + 0.75 * fi), 0.15 + 0.55 * (1.0 - fi));
        if (dot(offset_v, normal) < 0.0) {
            offset_v = -offset_v;
        }
        let sample_pos = pos + offset_v * radius * (0.3 + 0.7 * fi);

        let proj_p = u.proj * vec4<f32>(sample_pos, 1.0);
        let s_ndc = proj_p.xyz / proj_p.w;
        let s_uv = vec2<f32>(s_ndc.x * 0.5 + 0.5, -s_ndc.y * 0.5 + 0.5);

        if (s_uv.x >= 0.0 && s_uv.x <= 1.0 && s_uv.y >= 0.0 && s_uv.y <= 1.0) {
            let s_depth = load_depth(s_uv);
            let s_view = view_pos_from_depth(s_uv, s_depth);
            let range_check = smoothstep(0.0, 1.0, radius / max(abs(pos.z - s_view.z), 0.001));
            if (s_view.z >= sample_pos.z + bias) {
                occ += range_check;
            }
        }
    }

    let ao = clamp(1.0 - (occ / f32(samples)) * intensity, 0.15, 1.0);
    return vec4<f32>(ao, ao, ao, 1.0);
}
