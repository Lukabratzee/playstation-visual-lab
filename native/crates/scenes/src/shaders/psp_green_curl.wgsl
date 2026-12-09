// PSP Visual Player Mode 6: Green Curl — matched directly to the 16-frame lossless AVI capture
// (`psp_mode6_avi_sheet.png`): warm deep olive-green backdrop (`rgb(136,152,2)`) with a big,
// acrobatic figure-8 / hairpin double-strand of discrete glowing beads cycling smoothly through
// lemon-yellow, coral-tangerine, hot magenta-pink, and electric sky-cyan!

fn curl_path(ts: f32, bass: f32, mid: f32) -> vec3<f32> {
    let scale = 0.31 + 0.11 * bass;
    let x = scale * (sin(ts * 1.25) + 0.64 * cos(ts * 2.55 + 0.45));
    let y = scale * 0.76 * (cos(ts * 1.65) + 0.56 * sin(ts * 2.95 - 0.65));
    let z = 0.24 * sin(ts * 2.05 + mid * 1.1);
    return vec3<f32>(x, y, z);
}

// Cycles smoothly across the 4 ribbon colour themes observed in `psp_mode6_avi_sheet.png`.
fn mode6_palette(cycle_t: f32, head: f32) -> vec3<f32> {
    let seg = fract(cycle_t) * 4.0;
    let idx = i32(floor(seg));
    let f = smoothstep(0.0, 1.0, fract(seg));

    // 0: Lemon-gold & lime-white (`02:49-02:52`)
    let c0 = mix(vec3<f32>(0.88, 0.96, 0.22), vec3<f32>(1.0, 1.0, 0.76), head);
    // 1: Coral-tangerine & hot-pink tip (`02:53-02:57`)
    let c1 = mix(vec3<f32>(1.0, 0.44, 0.14), vec3<f32>(1.0, 0.72, 0.88), head);
    // 2: Electric sky-cyan & mint-white (`02:58-02:59`)
    let c2 = mix(vec3<f32>(0.34, 0.92, 0.85), vec3<f32>(0.88, 0.98, 1.0), head);
    // 3: Hot magenta-violet & tangerine (`03:01-03:02`)
    let c3 = mix(vec3<f32>(0.96, 0.34, 0.72), vec3<f32>(1.0, 0.66, 0.96), head);

    if (idx == 0) { return mix(c0, c1, f); }
    if (idx == 1) { return mix(c1, c2, f); }
    if (idx == 2) { return mix(c2, c3, f); }
    return mix(c3, c0, f);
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

    // Exact software-accurate PPSSPP Mode 6 olive-green (`rgb(136, 152, 2)`) in Original mode;
    // switches cleanly to the chosen Theme Colour backdrop when a fixed colour is selected.
    let orig_bg = mix(vec3<f32>(0.515, 0.580, 0.006), vec3<f32>(0.550, 0.612, 0.012), uv.y * 0.5);
    let theme_bg = mix(u.palette_bot.rgb * 0.82, u.palette_top.rgb * 0.95, uv.y * 0.5);
    var col = select(orig_bg, theme_bg, has_custom_theme());

    let anchor = vec2<f32>(0.18 * sin(t * 0.37), 0.03 + 0.12 * cos(t * 0.29));
    let pal_phase = t * 0.075;

    // 44 discrete glowing beads spanning a full figure-8 / hairpin loop (`psp_mode6_avi_sheet.png`).
    for (var i = 43; i >= 0; i--) {
        let fi = f32(i) / 43.0;
        let ts = t * (1.55 + bass * 0.30) - fi * (3.85 + mid * 0.75);
        let spine = curl_path(ts, bass, mid);
        let delta = curl_path(ts + 0.04, bass, mid) - spine;
        let perp = vec2<f32>(-delta.y, delta.x);
        let perp_len = length(perp);
        let normal2 = select(vec2<f32>(0.0, 1.0), perp / max(perp_len, 1e-5), perp_len > 1e-5);

        let twist = sin(fi * 7.5 - t * 3.4);
        let sep = (0.018 + 0.038 * sin(fi * 3.14159)) * twist * (1.0 + high * 0.4);
        let z_scale = 1.0 / (1.28 - spine.z);

        let pt_a = anchor + spine.xy * z_scale + normal2 * sep;
        let pt_b = anchor + spine.xy * z_scale - normal2 * sep;

        let head = max(1.0 - fi, 0.0);
        let fade = head * sqrt(head);
        let r_a = (0.0068 + 0.0080 * head) * z_scale;
        let r_b = (0.0056 + 0.0068 * head) * z_scale;

        let d_a = length(p - pt_a);
        let d_b = length(p - pt_b);

        if (d_a < r_a * 3.0) {
            let core_a = exp(-pow(d_a / r_a, 2.1));
            let halo_a = exp(-d_a / (r_a * 1.8)) * 0.28;
            let bead_col = mode6_palette(pal_phase, head);
            let w = clamp((core_a * 0.90 + halo_a) * fade * (0.68 + u.intensity * 0.45), 0.0, 1.0);
            col = mix(col, bead_col, w * 0.82) + bead_col * core_a * fade * 0.24;
        }

        if (d_b < r_b * 2.8) {
            let core_b = exp(-pow(d_b / r_b, 2.1));
            let partner_col = mode6_palette(pal_phase + 0.14, head * 0.85);
            let w_b = clamp(core_b * fade * 0.72 * (0.68 + u.intensity * 0.45), 0.0, 1.0);
            col = mix(col, partner_col, w_b);
        }
    }

    col = hue_shift(col, u.hue);
    return vec4<f32>(psp_quantize(col), 1.0);
}
