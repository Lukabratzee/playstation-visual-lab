// PSP Visual Player Mode 5: Retro Bars — clean light-grey canvas with chunky taupe square-block
// spectrum columns expanding symmetrically from a center baseline + subtle ghost peak blocks.

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let raw_uv = vec2<f32>(frag.x / u.resolution.x, 1.0 - frag.y / u.resolution.y);
    let uv = psp_uv(raw_uv);
    let react = max(0.50, u.reactivity);

    let themed = has_custom_theme();
    // Clean neutral light-grey canvas in Original mode; softly tinted canvas when a fixed Theme Colour is chosen.
    var col = select(
        vec3<f32>(0.78, 0.78, 0.79),
        mix(vec3<f32>(0.80, 0.80, 0.82), u.palette_top.rgb * 0.45 + vec3<f32>(0.55), 0.36),
        themed,
    );

    let cols = 28.0;
    let rows = 15.0;
    let center_row = 7;

    let cell_xy = uv * vec2<f32>(cols, rows);
    let col_idx = i32(floor(cell_xy.x));
    let row_idx = i32(floor(cell_xy.y));
    let f = fract(cell_xy);

    // Crisp square block margin inside each cell.
    let in_block = f.x > 0.10 && f.x < 0.90 && f.y > 0.12 && f.y < 0.88;

    if (in_block) {
        // Mirror / span 16 FFT bands across the 28 columns.
        let b_idx = clamp((col_idx * 15) / 27, 0, 15);
        let lvl = clamp(band_at(b_idx) * (0.85 + react * 0.55), 0.0, 1.0);
        let span = i32(round(lvl * 5.5));
        let dist_from_center = abs(row_idx - center_row);

        // Always draw the solid center baseline row, plus active bars above/below.
        if (dist_from_center <= span) {
            let grad_t = f32(dist_from_center) / 6.0;
            let orig_shade = mix(vec3<f32>(0.45, 0.37, 0.25), vec3<f32>(0.58, 0.49, 0.36), grad_t);
            // Boost chroma and deepen luminance so themed bars pop vividly against the light-grey canvas!
            let base_t = clamp(u.palette_top.rgb * 0.78, vec3<f32>(0.05), vec3<f32>(0.88));
            let luma_t = dot(base_t, vec3<f32>(0.299, 0.587, 0.114));
            let vivid = clamp(mix(vec3<f32>(luma_t), base_t, 1.65), vec3<f32>(0.04), vec3<f32>(0.92));
            let theme_shade = mix(vivid * 0.72, vivid * 1.04, grad_t);
            col = select(orig_shade, theme_shade, themed);
        } else if (dist_from_center <= span + 2 && lvl > 0.08) {
            // Subtle light-grey ghost trail blocks above/below peaks.
            let theme_ghost = mix(vec3<f32>(0.68, 0.68, 0.70), u.palette_top.rgb * 0.75 + vec3<f32>(0.25), 0.35);
            col = select(vec3<f32>(0.68, 0.68, 0.69), theme_ghost, themed);
        }
    }

    col *= 0.65 + u.intensity * 0.45;
    col = hue_shift(col, u.hue);
    return vec4<f32>(psp_quantize(col), 1.0);
}
