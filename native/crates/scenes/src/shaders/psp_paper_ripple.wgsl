// PSP Visual Player Mode 7: Parchment Flourishes (official Sony PSP 6.61 Visual Player Mode 7)
//
// Matched directly against the 30-second lossless PPSSPP software-rendered AVI (`psp_mode7_avi_sheet.png`):
// Warm rosy-tan parchment paper with delicate, open-ended curling botanical/calligraphic pen flourishes
// drifting and curling softly near the margins as music plays.

// Squared distance from point `p` to segment `a..b` (avoids per-segment sqrt on mobile/TV GPUs).
fn seg_dist_sq(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ba = b - a;
    let h = clamp(dot(p - a, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0);
    let diff = p - a - ba * h;
    return dot(diff, diff);
}

fn flourish_pt(s: f32, t: f32, seed_f: f32) -> vec2<f32> {
    let a1 = s * 4.6 + seed_f + t * 0.22;
    let a2 = s * 10.8 - seed_f * 1.7 - t * 0.34;
    let r = 0.025 + 0.17 * s * (1.0 - 0.30 * s);
    return vec2<f32>(
        r * cos(a1) + 0.042 * sin(a2),
        r * sin(a1) + 0.042 * cos(a2),
    );
}

// Draws one open-ended curling calligraphic pen flourish + a delicate side curl loop.
fn pen_flourish(p: vec2<f32>, anchor: vec2<f32>, t: f32, seed_f: f32, growth: f32) -> f32 {
    let rel = p - anchor;
    // Tight exact bounding-circle skip (`max_r ~ 0.25 -> r^2 = 0.064`) skips ~85% of parchment pixels.
    if (dot(rel, rel) > 0.064) {
        return 0.0;
    }
    var ink = 0.0;
    let steps = 13;
    var prev = flourish_pt(0.0, t, seed_f);
    for (var i = 1; i <= steps; i++) {
        let u_s = f32(i) / f32(steps);
        let s = u_s * growth;
        let cur = flourish_pt(s, t, seed_f);
        let d2 = seg_dist_sq(rel, prev, cur);
        if (d2 < 0.000012) {
            let d = sqrt(d2);
            let taper = sin(clamp(u_s, 0.0, 1.0) * 3.14159265);
            ink = max(ink, smoothstep(0.0028, 0.0007, d) * (0.35 + 0.65 * taper));
        }
        prev = cur;
    }

    // Delicate secondary offshoot curl branching off mid-stem (`psp_mode7_avi_sheet.png` 00:40-00:50).
    let branch_root = flourish_pt(0.52 * growth, t, seed_f);
    let b_rel = rel - branch_root;
    if (dot(b_rel, b_rel) < 0.0045) {
        var b_prev = branch_root;
        let b_steps = 6;
        for (var j = 1; j <= b_steps; j++) {
            let bu = f32(j) / f32(b_steps);
            let ba = seed_f * 2.3 + t * 0.30 + bu * (3.6 + 1.4 * growth);
            let br = 0.048 * bu * (1.0 - 0.35 * bu);
            let b_cur = branch_root + vec2<f32>(cos(ba), sin(ba)) * br;
            let bd2 = seg_dist_sq(rel, b_prev, b_cur);
            if (bd2 < 0.000009) {
                ink = max(ink, smoothstep(0.0024, 0.0006, sqrt(bd2)) * (1.0 - bu * 0.65) * 0.85);
            }
            b_prev = b_cur;
        }
    }
    return ink;
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let raw_uv = vec2<f32>(frag.x / u.resolution.x, 1.0 - frag.y / u.resolution.y);
    let uv = psp_uv(raw_uv);
    let aspect = u.resolution.x / u.resolution.y;
    let p = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5);

    let t = u.time;
    let react = max(0.45, u.reactivity);
    let bass = u.audio.x * react;
    let mid = u.audio.y * react;
    let high = u.audio.z * react;
    let energy = clamp(bass * 0.45 + mid * 0.50 + high * 0.35, 0.0, 1.0);

    // Exact PSP Mode 7 warm rosy-tan / terracotta parchment gradient (`psp_mode7_avi_sheet.png`) in Original mode;
    // tinted parchment paper when a fixed Theme Colour is chosen.
    let themed = has_custom_theme();
    let top_col = select(vec3<f32>(0.775, 0.625, 0.558), mix(vec3<f32>(0.78), u.palette_top.rgb, 0.52), themed);
    let bot_col = select(vec3<f32>(0.672, 0.486, 0.354), mix(vec3<f32>(0.64), u.palette_bot.rgb, 0.58), themed);
    var col = mix(bot_col, top_col, smoothstep(0.0, 1.0, uv.y));

    // Fine handmade paper / linen grain.
    let tex_uv = uv * vec2<f32>(360.0, 205.0);
    let g0 = noise2(tex_uv);
    let gx = noise2(tex_uv + vec2<f32>(0.8, 0.0)) - g0;
    let gy = noise2(tex_uv + vec2<f32>(0.0, 0.8)) - g0;
    col += vec3<f32>((gx * 0.65 + gy * 0.75) * 0.028 + (noise2(uv * vec2<f32>(90.0, 52.0)) - 0.5) * 0.012);

    // 5 curling botanical pen flourishes biased toward the right & upper parchment margins (`psp_mode7_avi_sheet.png`).
    var ink = 0.0;
    let anchors = array<vec2<f32>, 5>(
        vec2<f32>( 0.44,  0.14),
        vec2<f32>( 0.56, -0.16),
        vec2<f32>( 0.16,  0.34),
        vec2<f32>(-0.28,  0.32),
        vec2<f32>( 0.30, -0.28),
    );
    for (var k = 0; k < 5; k++) {
        let fk = f32(k);
        let drift = vec2<f32>(0.10 * sin(t * 0.13 + fk * 2.1), 0.08 * cos(t * 0.11 + fk * 1.7));
        let breath = 0.45 + 0.35 * sin(t * 0.25 + fk * 1.4) + 0.45 * energy;
        ink = max(ink, pen_flourish(p, anchors[k] + drift, t, fk * 2.35, clamp(breath, 0.25, 1.25)));
    }

    let ink_col = select(vec3<f32>(0.42, 0.26, 0.15), u.palette_bot.rgb * 0.42, themed);
    col = mix(col, ink_col, ink * 0.55);

    col *= 0.74 + u.intensity * 0.36;
    col = hue_shift(col, u.hue);
    return vec4<f32>(psp_quantize(col), 1.0);
}
