// PSP Visual Player Mode 1: Classic PSP Wave — layered translucent sine-wave bands in the active PSP theme colour.

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let raw_uv = vec2<f32>(frag.x / u.resolution.x, 1.0 - frag.y / u.resolution.y);
    let uv = psp_uv(raw_uv);
    let t = u.time;
    let react = max(0.25, u.reactivity);
    let bass = u.audio.x * react;
    let mid = u.audio.y * react;

    // Measured PSP theme gradient (bottom -> top).
    var col = mix(u.palette_bot.rgb * 0.55, u.palette_top.rgb * 0.45, smoothstep(0.0, 1.0, uv.y));

    // 3 broad, iconic overlapping translucent PSP wave sheets.
    for (var i = 0; i < 3; i++) {
        let fi = f32(i);
        let freq = 2.6 + fi * 0.7;
        let speed = 0.45 + fi * 0.14;
        let amp = (0.065 + fi * 0.018) * (1.0 + bass * 0.55);
        let y_curve = 0.24 + fi * 0.14
            + amp * sin(uv.x * freq + t * speed + fi * 1.9)
            + 0.025 * sin(uv.x * (freq * 1.9) - t * speed * 0.7 + fi) * (1.0 + mid * 0.6);

        // Filled translucent wave body below the curve, brighter near the crest.
        let below = smoothstep(y_curve + 0.008, y_curve - 0.008, uv.y);
        let crest_dist = max(0.0, y_curve - uv.y);
        let body_fade = exp(-crest_dist * 4.5);
        let edge = exp(-pow((uv.y - y_curve) * 90.0, 2.0));

        let sheet_col = mix(u.palette_bot.rgb, u.palette_acc.rgb, 0.35 + fi * 0.15);
        col = mix(col, sheet_col * (0.65 + 0.45 * body_fade), below * (0.28 + 0.12 * fi));
        col += vec3<f32>(1.0) * edge * (0.14 + 0.10 * bass);
    }

    col *= 0.5 + u.intensity * 0.65;
    col = hue_shift(col, u.hue);
    return vec4<f32>(psp_quantize(col), 1.0);
}
