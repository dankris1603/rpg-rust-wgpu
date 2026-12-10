struct PostUniform {
    inv_proj: mat4x4<f32>,
    sun_dir: vec4<f32>,      // xyz = sun dir
    screen_size: vec4<f32>,  // xy = res, zw = 1/res
    fog_params: vec4<f32>,   // x = enabled, y = start, z = end, w = density
    dof_params: vec4<f32>,   // x = enabled, y = focus_dist, z = focus_range, w = strength
    color_params: vec4<f32>, // x = exposure, y = contrast, z = saturation, w = vignette
    fx_params: vec4<f32>,    // x = ssao_enabled, y = ssao_strength, z = bloom_enabled, w = bloom_intensity
};

@group(0) @binding(0)
var<uniform> post: PostUniform;

@group(0) @binding(1)
var scene_tex: texture_2d<f32>;

@group(0) @binding(2)
var ssao_tex: texture_2d<f32>;

@group(0) @binding(3)
var bloom_tex: texture_2d<f32>;

@group(0) @binding(4)
var depth_tex: texture_depth_2d;

@group(0) @binding(5)
var lin_samp: sampler;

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

fn sanitize_rgb(c: vec3<f32>) -> vec3<f32> {
    let clamped = clamp(c, vec3<f32>(0.0), vec3<f32>(32.0));
    return select(clamped, vec3<f32>(0.0), clamped != clamped);
}

fn linear_depth_from_ndc(uv: vec2<f32>, depth: f32) -> f32 {
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, (1.0 - uv.y) * 2.0 - 1.0, depth, 1.0);
    let v = post.inv_proj * ndc;
    return length(v.xyz / v.w);
}

fn aces_tonemap(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let dims = vec2<i32>(post.screen_size.xy);
    let px = clamp(vec2<i32>(in.uv * post.screen_size.xy), vec2<i32>(0), dims - vec2<i32>(1));
    let depth = textureLoad(depth_tex, px, 0);
    let is_sky = depth >= 0.9999;

    var color = sanitize_rgb(textureSampleLevel(scene_tex, lin_samp, in.uv, 0.0).rgb);

    // 1. Depth of Field (DoF) baseado na distância da câmera
    if (post.dof_params.x > 0.5 && !is_sky && post.dof_params.w > 0.001) {
        let dist = linear_depth_from_ndc(in.uv, depth);
        let coc = clamp(abs(dist - post.dof_params.y) / max(post.dof_params.z, 1.0), 0.0, 1.0) * post.dof_params.w;
        if (coc > 0.02) {
            let blur_radius = post.screen_size.zw * (coc * 5.0);
            let taps = array<vec2<f32>, 8>(
                vec2<f32>(1.0, 0.0), vec2<f32>(-1.0, 0.0),
                vec2<f32>(0.0, 1.0), vec2<f32>(0.0, -1.0),
                vec2<f32>(0.707, 0.707), vec2<f32>(-0.707, 0.707),
                vec2<f32>(0.707, -0.707), vec2<f32>(-0.707, -0.707),
            );
            var blurred = color;
            for (var i = 0; i < 8; i = i + 1) {
                let suv = clamp(in.uv + taps[i] * blur_radius, vec2<f32>(0.001), vec2<f32>(0.999));
                blurred += sanitize_rgb(textureSampleLevel(scene_tex, lin_samp, suv, 0.0).rgb);
            }
            blurred /= 9.0;
            color = mix(color, blurred, clamp(coc, 0.0, 0.85));
        }
    }

    // 2. SSAO (aplicado apenas à geometria, preservando áreas iluminadas)
    if (post.fx_params.x > 0.5 && !is_sky) {
        let ao = textureSampleLevel(ssao_tex, lin_samp, in.uv, 0.0).r;
        let ao_factor = mix(1.0, ao, clamp(post.fx_params.y, 0.0, 1.0));
        color *= ao_factor;
    }

    // 3. Fog atmosférico sincronizado com o Skybox dinâmico
    if (post.fog_params.x > 0.5 && !is_sky) {
        let dist = linear_depth_from_ndc(in.uv, depth);
        let fog_t = clamp((dist - post.fog_params.y) / max(post.fog_params.z - post.fog_params.y, 1.0), 0.0, 1.0);
        let fog_amount = clamp(fog_t * post.fog_params.w, 0.0, 0.95);

        let sun_elev = clamp(post.sun_dir.y, -0.4, 1.0);
        let day_factor = smoothstep(-0.12, 0.28, sun_elev);
        let sunset_factor = smoothstep(-0.18, 0.05, sun_elev) * (1.0 - smoothstep(0.05, 0.35, sun_elev));
        var fog_col = mix(vec3<f32>(0.06, 0.09, 0.16), vec3<f32>(0.62, 0.79, 0.95), day_factor);
        fog_col = mix(fog_col, vec3<f32>(0.96, 0.48, 0.24), sunset_factor * 0.72);
        color = mix(color, fog_col, fog_amount);
    }

    // 4. Bloom
    if (post.fx_params.z > 0.5 && post.fx_params.w > 0.001) {
        let bloom_col = sanitize_rgb(textureSampleLevel(bloom_tex, lin_samp, in.uv, 0.0).rgb);
        color += bloom_col * post.fx_params.w;
    }

    // 5. Correção de cores (exposição, ACES tone map, contraste, saturação, vinheta)
    color *= max(post.color_params.x, 0.1);
    color = aces_tonemap(color);

    // Contraste em torno de 0.5
    color = clamp((color - 0.5) * post.color_params.y + 0.5, vec3<f32>(0.0), vec3<f32>(1.0));

    // Saturação
    let luma = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
    color = mix(vec3<f32>(luma), color, post.color_params.z);

    // Vinheta sutil
    let centered = in.uv - vec2<f32>(0.5);
    let vig = 1.0 - dot(centered, centered) * post.color_params.w;
    color *= clamp(vig, 0.2, 1.0);

    return vec4<f32>(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
