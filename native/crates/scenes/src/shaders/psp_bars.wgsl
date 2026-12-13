// PSP Visual Player Mode 5: Retro Bars — matched to 60 fps lossless PPSSPP `acc1` captures
// (`m5_bars_strip.png` & `m5_bars_music_strip.png`): clean `#C8C8C8` silver-grey canvas with 30
// chunky square-block columns, smoothly cycling block palette (warm taupe / emerald green / slate)
// in Original mode, and smoothly decaying translucent peak ghost blocks!

fn bars_orig_palette(cycle_t: f32) -> vec3<f32> {
    let seg = fract(cycle_t) * 3.0;
    let idx = i32(floor(seg));
    let f = smoothstep(0.0, 1.0, fract(seg));

    // 0: Warm rose-taupe (`m5_bars_strip.png`)
    let c0 = vec3<f32>(0.46, 0.36, 0.28);
    // 1: Classic PSP emerald forest green (`m5_bars_music_strip.png` `#286E34`)
    let c1 = vec3<f32>(0.16, 0.43, 0.21);
    // 2: Deep slate-indigo
    let c2 = vec3<f32>(0.24, 0.35, 0.48);

    if (idx == 0) { return mix(c0, c1, f); }
    if (idx == 1) { return mix(c1, c2, f); }
    return mix(c2, c0, f);
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let raw_uv = vec2<f32>(frag.x / u.resolution.x, 1.0 - frag.y / u.resolution.y);
    let uv = psp_uv(raw_uv);
    let react = max(0.50, u.reactivity);

    let themed = has_custom_theme();
    let canvas_col = select(
        vec3<f32>(0.784, 0.784, 0.788),
        mix(vec3<f32>(0.80, 0.80, 0.82), u.palette_top.rgb * 0.45 + vec3<f32>(0.55), 0.36),
        themed,
    );
    var col = canvas_col;

    let cols = 30.0;
    let rows = 15.0;
    let center_row = 7;

    let cell_xy = uv * vec2<f32>(cols, rows);
    let col_idx = i32(floor(cell_xy.x));
    let row_idx = i32(floor(cell_xy.y));
    let f = fract(cell_xy);

    let in_block = f.x > 0.08 && f.x < 0.92 && f.y > 0.11 && f.y < 0.89;

    if (in_block) {
        let b_idx = clamp((col_idx * 15) / 29, 0, 15);
        let gain_scale = 0.85 + react * 0.55;
        let lvl = clamp(band_at(b_idx) * gain_scale, 0.0, 1.0);
        let peak_lvl = clamp(wave_at(b_idx) * gain_scale, lvl, 1.0);

        let span = i32(round(lvl * 5.5));
        let peak_span_f = peak_lvl * 5.5;
        let peak_span = i32(ceil(peak_span_f));
        let dist_from_center = abs(row_idx - center_row);

        let grad_t = f32(dist_from_center) / 6.0;
        let orig_base = bars_orig_palette(u.time * 0.022);
        let orig_shade = mix(orig_base, min(orig_base * 1.28 + vec3<f32>(0.04), vec3<f32>(0.90)), grad_t);

        let base_t = clamp(u.palette_top.rgb * 0.78, vec3<f32>(0.05), vec3<f32>(0.88));
        let luma_t = dot(base_t, vec3<f32>(0.299, 0.587, 0.114));
        let vivid = clamp(mix(vec3<f32>(luma_t), base_t, 1.65), vec3<f32>(0.04), vec3<f32>(0.92));
        let theme_shade = mix(vivid * 0.72, vivid * 1.04, grad_t);
        let bar_col = select(orig_shade, theme_shade, themed);

        if (dist_from_center <= span) {
            col = bar_col;
        } else if (dist_from_center <= peak_span && peak_lvl > 0.04) {
            // Smoothly decaying translucent ghost blocks (`m5_bars_music_strip.png` ~42% alpha).
            let fade = clamp(1.0 - (f32(dist_from_center) - f32(span) - 0.35) / max(peak_span_f - f32(span) + 0.8, 1.0), 0.16, 0.52);
            col = mix(canvas_col, bar_col, fade * 0.82);
        }
    }

    col *= 0.65 + u.intensity * 0.45;
    col = hue_shift(col, u.hue);
    return vec4<f32>(psp_quantize(col), 1.0);
}
