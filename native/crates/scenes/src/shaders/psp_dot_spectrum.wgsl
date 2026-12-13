// PSP Visual Player Mode 2: Dot-Matrix Spectrum — 12 columns of glowing cyan dots turning amber/orange
// near peaks, with authentic falling orange peak-hold dots & trailing peak ghosts (`m2_dots_strip.png`).

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let raw_uv = vec2<f32>(frag.x / u.resolution.x, 1.0 - frag.y / u.resolution.y);
    let uv = psp_uv(raw_uv);
    let react = max(0.45, u.reactivity);

    // Pure black background as captured in PPSSPP Mode 2.
    var col = vec3<f32>(0.004, 0.007, 0.010);

    // 12 columns x 14 rows of circular glowing LEDs.
    let cols = 12.0;
    let rows = 14.0;
    let margin = vec2<f32>(0.08, 0.10);
    let inner = (uv - margin) / (vec2<f32>(1.0) - margin * 2.0);

    if (inner.x >= 0.0 && inner.x <= 1.0 && inner.y >= 0.0 && inner.y <= 1.0) {
        let cell_xy = inner * vec2<f32>(cols, rows);
        let col_idx = i32(floor(cell_xy.x));
        let row_idx = i32(floor(cell_xy.y));
        let f = fract(cell_xy) - vec2<f32>(0.5);

        // Aspect-corrected circular dot inside each grid cell.
        let cell_aspect = (u.resolution.x / cols) / (u.resolution.y / rows);
        let d = length(vec2<f32>(f.x * cell_aspect, f.y));

        // Map 12 columns cleanly across our 16 log-spaced FFT bands.
        let b_idx = clamp((col_idx * 15) / 11, 0, 15);
        let gain_scale = 0.85 + react * 0.45;
        let level = clamp(band_at(b_idx) * gain_scale, 0.0, 1.0);
        let peak_level = clamp(wave_at(b_idx) * gain_scale, level, 1.0);

        // In Enhanced mode (default), columns & peak dots drop all the way to 0 lit dots on silence;
        // in Authentic mode (bit 1), Row 0 stays lit as on PSP 6.61 hardware (`psvl_silence_x60`).
        let auth_mode = (u.flags & 2u) != 0u;
        let lit_rows = select(
            select(0.0, 1.0 + level * (rows - 1.0), level > 0.012),
            1.0 + level * (rows - 1.0),
            auth_mode,
        );
        let peak_rows = select(
            select(0.0, 1.0 + peak_level * (rows - 1.0), peak_level > 0.012),
            1.0 + peak_level * (rows - 1.0),
            auth_mode,
        );
        let row_f = f32(row_idx) + 0.5;

        let dot_core = smoothstep(0.24, 0.08, d);
        let dot_halo = exp(-d * d * 14.0);

        let themed = has_custom_theme();
        // Unlit dim background grid dot (visible in PPSSPP silence captures).
        let dim_col = select(vec3<f32>(0.02, 0.09, 0.13), u.palette_bot.rgb * 0.20, themed);
        col += dim_col * (dot_core * 0.52 + dot_halo * 0.14);

        let bright = 0.75 + 0.55 * u.intensity;
        let orig_peak_col = vec3<f32>(1.0, 0.52, 0.06);
        let theme_peak_col = u.palette_acc.rgb * 1.20 + vec3<f32>(0.18, 0.12, 0.06);
        let peak_dot_col = select(orig_peak_col, theme_peak_col, themed);

        if (row_f <= lit_rows) {
            // Cyan body -> amber peak in Original mode; chosen Theme Colour body -> bright accent peak when themed.
            let peak_t = smoothstep(6.0, 10.5, row_f);
            let orig_led = mix(vec3<f32>(0.15, 0.88, 1.0), orig_peak_col, peak_t);
            let theme_led = mix(u.palette_top.rgb * 1.25, theme_peak_col, peak_t);
            let led_col = select(orig_led, theme_led, themed);
            col += led_col * (dot_core * 1.15 + dot_halo * 0.48) * bright;
            col += vec3<f32>(0.9, 0.98, 1.0) * smoothstep(0.11, 0.02, d) * 0.45 * bright;
        } else if (peak_rows > 0.5) {
            // Falling orange peak-hold dot + subtle fading ghost dot on the row above (`m2_dots_strip.png`).
            let peak_row_idx = clamp(i32(floor(peak_rows - 0.01)), 0, 13);
            let frac_fall = fract(peak_rows);
            if (row_idx == peak_row_idx) {
                col += peak_dot_col * (dot_core * 1.18 + dot_halo * 0.50) * bright;
                col += vec3<f32>(1.0, 0.92, 0.75) * smoothstep(0.11, 0.02, d) * 0.38 * bright;
            } else if (row_idx == peak_row_idx + 1 && peak_row_idx > i32(floor(lit_rows))) {
                let ghost_w = 0.42 * (1.0 - frac_fall);
                col += peak_dot_col * (dot_core * 0.95 + dot_halo * 0.36) * bright * ghost_w;
            }
        }
    }

    col = hue_shift(col, u.hue);
    return vec4<f32>(psp_quantize(col), 1.0);
}
