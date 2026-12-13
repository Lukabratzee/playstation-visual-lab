// PSP Visual Player Mode 4: Oscilloscope — matched directly to 60 fps lossless PPSSPP `acc1`
// captures (`m4_osc_strip.png`): draws ONE single crisp phosphor waveform curve per frame while
// temporal framebuffer persistence (`PersistencePass`) retains ~18-22 decaying historical frame
// waveforms behind it to weave the authentic 3D almond phosphor web!

fn osc_palette(cycle_t: f32) -> vec3<f32> {
    let seg = fract(cycle_t) * 4.0;
    let idx = i32(floor(seg));
    let f = smoothstep(0.0, 1.0, fract(seg));

    // Measured PSP 6.61 Mode 4 phosphor cycle (`m4_osc_strip.png` emerald green <-> golden amber <-> aqua <-> orchid).
    let c0 = vec3<f32>(0.26, 0.96, 0.42);
    let c1 = vec3<f32>(1.00, 0.72, 0.24);
    let c2 = vec3<f32>(0.24, 0.90, 0.96);
    let c3 = vec3<f32>(0.94, 0.46, 0.82);

    if (idx == 0) { return mix(c0, c1, f); }
    if (idx == 1) { return mix(c1, c2, f); }
    if (idx == 2) { return mix(c2, c3, f); }
    return mix(c3, c0, f);
}

fn osc_curve_y(x: f32, t: f32, react: f32) -> f32 {
    let env = sin(clamp(x, 0.0, 1.0) * 3.14159265);
    // C1-continuous dual-phase Hann crossfade across the 64-sample PCM buffer so horizontal scan
    // drift never hits a wrap discontinuity (`wave_at(63) != wave_at(0)`) or vertical slope spike!
    let scan = x * 0.88 + t * 0.46;
    let u1 = fract(scan);
    let u2 = fract(scan + 0.5);
    let s1 = sin(u1 * 3.14159265);
    let w = mix(sample_wave(u2), sample_wave(u1), s1 * s1);
    let breath = 0.045 * (u.audio.x + u.audio.y * 0.85) * sin(x * 11.0 - t * 3.8);
    let amp = (0.31 + 0.13 * react) * env;
    return 0.50 + w * amp + breath * env * (0.45 + react * 0.55);
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let raw_uv = vec2<f32>(frag.x / u.resolution.x, 1.0 - frag.y / u.resolution.y);
    let uv = psp_uv(raw_uv);
    let t = u.time;
    let react = max(0.55, u.reactivity);

    // Pure black background (`rgb(0,0,0)`) so temporal persistence trails decay cleanly to black.
    var col = vec3<f32>(0.0);

    let eps = max(1.0 / max(u.resolution.x, 480.0), 0.0015);
    let y0 = osc_curve_y(uv.x, t, react);
    let y1 = osc_curve_y(min(uv.x + eps, 1.0), t, react);
    let slope = (y1 - y0) / eps;
    let d = abs(uv.y - y0) / sqrt(1.0 + slope * slope * 0.38);

    let crisp = exp(-d * 480.0);
    let halo = exp(-d * 68.0) * 0.22;

    let base_phosphor = select(
        osc_palette(t * 0.032),
        u.palette_acc.rgb * 1.15 + u.palette_top.rgb * 0.35,
        has_custom_theme(),
    );
    let core_white = mix(base_phosphor, vec3<f32>(1.0, 0.99, 0.92), 0.55);
    col += core_white * crisp * 1.05 + base_phosphor * halo;

    col *= 0.58 + u.intensity * 0.65;
    col = hue_shift(col, u.hue);
    return vec4<f32>(psp_quantize(col), 1.0);
}
