// PSP Visual Player Mode 5: Retro Bars — clean light-grey canvas with chunky taupe square-block
// spectrum columns expanding symmetrically from a center baseline + subtle ghost peak blocks.

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let raw_uv = vec2<f32>(frag.x / u.resolution.x, 1.0 - frag.y / u.resolution.y);
    let uv = psp_uv(raw_uv);
    let react = max(0.50, u.reactivity);

    // Clean neutral light-grey canvas as observed in PPSSPP Mode 5.
    var col = vec3<f32>(0.78, 0.78, 0.79);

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
            let shade = mix(vec3<f32>(0.45, 0.37, 0.25), vec3<f32>(0.58, 0.49, 0.36), f32(dist_from_center) / 6.0);
            col = shade;
        } else if (dist_from_center <= span + 2 && lvl > 0.08) {
            // Subtle light-grey ghost trail blocks above/below peaks.
            col = vec3<f32>(0.68, 0.68, 0.69);
        }
    }

    col *= 0.65 + u.intensity * 0.45;
    col = hue_shift(col, u.hue);
    return vec4<f32>(psp_quantize(col), 1.0);
}
