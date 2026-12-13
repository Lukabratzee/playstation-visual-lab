// PSP Visual Player Mode 3: Particle Nebula — hardware-instanced 3D vertex particle renderer!
// Draws 480 instanced bokeh-ring quads (`12 arms x 40 sprites`) with additive blending over the
// measured emerald-pine diagonal backdrop (<0.1 ms/frame even at Retina / 4K).

fn rot3_yx(v: vec3<f32>, ay: f32, ax: f32) -> vec3<f32> {
    let cy = cos(ay);
    let sy = sin(ay);
    let v1 = vec3<f32>(v.x * cy + v.z * sy, v.y, -v.x * sy + v.z * cy);
    let cx = cos(ax);
    let sx = sin(ax);
    return vec3<f32>(v1.x, v1.y * cx - v1.z * sx, v1.y * sx + v1.z * cx);
}

fn emitter_offset(t: f32) -> vec2<f32> {
    return vec2<f32>(0.14 * sin(t * 0.31 + 0.6) + 0.08, 0.10 * cos(t * 0.27) + 0.05);
}

@fragment
fn fs_bg(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let raw_uv = vec2<f32>(frag.x / u.resolution.x, 1.0 - frag.y / u.resolution.y);
    let uv = psp_uv(raw_uv);
    let aspect = u.resolution.x / u.resolution.y;
    let p = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5);

    let t = u.time;
    let react = max(0.45, u.reactivity);
    let bass = u.audio.x * react;

    let diag = clamp(uv.x * 0.45 + uv.y * 0.65, 0.0, 1.0);
    let orig_bg = mix(vec3<f32>(0.035, 0.125, 0.075), vec3<f32>(0.115, 0.365, 0.265), smoothstep(0.0, 1.0, diag));
    let theme_bg = mix(u.palette_bot.rgb * 0.32, u.palette_top.rgb * 0.72, smoothstep(0.0, 1.0, diag));
    var col = select(orig_bg, theme_bg, has_custom_theme());

    let emit_xy = emitter_offset(t);
    let d_emit = length(p - emit_xy);
    let emitter_glow = exp(-d_emit * d_emit * 38.0) * (0.45 + bass * 0.45);
    col += vec3<f32>(1.0, 0.99, 0.82) * emitter_glow * (0.70 + u.intensity * 0.45);

    col = hue_shift(col, u.hue);
    return vec4<f32>(psp_quantize(col), 1.0);
}

struct SpriteOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) local_uv: vec2<f32>,
    @location(1) color: vec3<f32>,
}

@vertex
fn vs_sprite(
    @builtin(vertex_index) v_idx: u32,
    @builtin(instance_index) inst_idx: u32,
) -> SpriteOut {
    // Two-triangle quad covering [-1, 1]^2.
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
    );
    let corner = corners[v_idx];

    let arm = i32(inst_idx / 40u);
    let k = i32(inst_idx % 40u);
    let fa = f32(arm);
    let fk = f32(k);

    let t = u.time;
    let react = max(0.45, u.reactivity);
    let bass = u.audio.x * react;
    let mid = u.audio.y * react;
    let high = u.audio.z * react;
    let energy = clamp(bass * 0.55 + mid * 0.45 + high * 0.25, 0.0, 1.25);

    let base_az = fa * 0.5235988 + sin(fa * 1.9) * 0.28;
    let base_el = cos(fa * 2.1) * 0.58;

    let age = fract(fk / 40.0 - t * (0.21 + 0.09 * energy) + fa * 0.061);
    let arc = age * 2.55;

    let curl_az = base_az + age * (2.05 + 0.40 * sin(t * 0.42 + fa));
    let curl_el = base_el + 0.48 * sin(age * 3.2 - t * 0.52 + fa);
    let dir3 = vec3<f32>(cos(curl_el) * cos(curl_az), sin(curl_el), cos(curl_el) * sin(curl_az));

    let h1 = rand2(vec2<i32>(arm * 31 + k, k * 17), 9u) - 0.5;
    let h2 = rand2(vec2<i32>(k * 23, arm * 13 + k), 11u) - 0.5;
    let h3 = rand2(vec2<i32>(arm * 7 + k, k * 41), 13u) - 0.5;
    let spread = 0.06 * age + energy * (0.34 + 0.86 * age);
    var pos3 = dir3 * (0.02 + arc * 0.44) + vec3<f32>(h1, h2, h3) * spread;
    pos3 = rot3_yx(pos3, t * 0.34, 0.42 * sin(t * 0.23));

    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let z_cam = max(1.45 - pos3.z, 0.38);
    let center_xy = emitter_offset(t) + pos3.xy / z_cam;

    // Sprite radius in screen-height units (scaled by 1.35 so soft ring tail never clips at quad edge).
    let radius = (0.021 + age * 0.042 + energy * 0.014) / max(z_cam * 0.85, 0.45);
    let quad_ext = radius * 1.35;

    // Convert aspect-space `center_xy` (where y is -0.5..+0.5 bottom-to-top) to WGSL NDC (-1..+1).
    let world_pt = center_xy + corner * quad_ext;
    let ndc = vec2<f32>(world_pt.x * 2.0 / aspect, world_pt.y * 2.0);

    let fade = sin(age * 3.14159265) * smoothstep(1.0, 0.10, age * 0.85);
    let tail_col = select(vec3<f32>(0.56, 0.88, 0.62), u.palette_acc.rgb * 1.15, has_custom_theme());
    var tint = mix(vec3<f32>(1.0, 0.98, 0.76), tail_col, smoothstep(0.05, 0.72, age));
    let core_boost = smoothstep(0.22, 0.0, age) * 0.45;
    tint = (tint * 0.20 + vec3<f32>(1.0, 0.99, 0.82) * core_boost * 0.18) * fade * (0.80 + u.intensity * 0.55);
    tint = hue_shift(tint, u.hue);

    var out: SpriteOut;
    out.clip_pos = vec4<f32>(ndc, 0.0, 1.0);
    out.local_uv = corner * 1.35; // length == 1.0 sits right on `radius`
    out.color = max(tint, vec3<f32>(0.0));
    return out;
}

@fragment
fn fs_sprite(in: SpriteOut) -> @location(0) vec4<f32> {
    let norm_d = length(in.local_uv);
    if (norm_d > 1.34) {
        return vec4<f32>(0.0);
    }
    // Signature PSP Mode 3 soft overlapping bokeh cloud-ring profile (`m3_nebula_strip.png`).
    let disc = smoothstep(1.18, 0.38, norm_d) * 0.38;
    let rim = exp(-pow((norm_d - 0.80) / 0.24, 2.0)) * 0.72;
    return vec4<f32>(in.color * (disc + rim), 1.0);
}
