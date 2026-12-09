// PSP Visual Player Mode 4: Oscilloscope — intertwined golden-amber harmonic waveform ribbons on pure black.

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let raw_uv = vec2<f32>(frag.x / u.resolution.x, 1.0 - frag.y / u.resolution.y);
    let uv = psp_uv(raw_uv);
    let t = u.time;
    let react = max(0.55, u.reactivity);
    let env = sin(uv.x * 3.14159265); // Pin ends smoothly to the horizontal centerline as in PPSSPP Mode 4.
    let raw_w = sample_wave(uv.x);

    var col = vec3<f32>(0.004, 0.003, 0.002);

    // 5 intertwined golden-amber oscilloscope strands.
    for (var i = 0; i < 5; i++) {
        let fi = f32(i);
        let phase_shift = fi * 0.08;
        let w_sample = sample_wave(fract(uv.x + phase_shift * 0.25));
        let harmonic = 0.04 * (u.audio.x + u.audio.y) * sin(uv.x * (8.0 + fi * 4.5) + t * (2.4 + fi * 0.7) + fi * 1.4);
        let amp = (0.28 + 0.12 * react) * env;
        let strand_y = 0.50
            + (mix(raw_w, w_sample, fi * 0.18) * amp)
            + harmonic * env * (0.45 + react * 0.55);

        let d = abs(uv.y - strand_y);
        let crisp = exp(-d * 340.0);
        let halo = exp(-d * 48.0) * 0.22;

        let weight = select(0.45, 1.0, i == 0);
        let orig_strand = mix(vec3<f32>(0.85, 0.58, 0.22), vec3<f32>(1.0, 0.88, 0.58), weight);
        let theme_strand = mix(u.palette_top.rgb * 1.20, u.palette_acc.rgb * 1.15 + vec3<f32>(0.18), weight);
        let strand_col = select(orig_strand, theme_strand, has_custom_theme());
        col += strand_col * (crisp * 0.95 + halo) * weight;
    }

    col *= 0.55 + u.intensity * 0.65;
    col = hue_shift(col, u.hue);
    return vec4<f32>(psp_quantize(col), 1.0);
}
