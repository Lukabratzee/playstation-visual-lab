// PSP Visual Player Mode 7: Paper Ripple — warm rosy-terracotta parchment with delicate etched
// calligraphic sand/caustic swirl filaments (`psp-vis-7` & native 480x272 `still03.png`).

// Evaluates one localized calligraphic vortex swirl patch, returning signed relief height (-1..+1).
fn swirl_patch(p: vec2<f32>, center: vec2<f32>, t: f32, seed_phase: f32, strength: f32) -> f32 {
    let rel = p - center;
    let r = length(rel);
    if (r > 0.34) {
        return 0.0;
    }
    let ang = atan2(rel.y, rel.x);
    let env = smoothstep(0.32, 0.03, r) * smoothstep(0.005, 0.045, r);

    // Domain-warped spiral filaments that curl like wind-blown sand / ink strokes in wet clay.
    let warp = fbm(rel * 16.0 + vec2<f32>(seed_phase, -t * 0.22));
    let phase1 = ang * 3.0 + log(r + 0.035) * 9.5 - t * 1.15 + warp * 5.2 + seed_phase;
    let phase2 = ang * 5.0 - r * 26.0 + t * 0.85 + warp * 4.0;

    // Sharpen sine crests into hair-thin calligraphic etched grooves & ridges (`still03.png`).
    let groove1 = pow(max(sin(phase1), 0.0), 14.0) - pow(max(-sin(phase1 + 0.35), 0.0), 14.0);
    let groove2 = pow(max(sin(phase2), 0.0), 18.0) * 0.65;

    return (groove1 + groove2) * env * strength;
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
    let audio_drive = clamp(0.28 + bass * 0.75 + mid * 0.65 + high * 0.35, 0.25, 1.35);

    // Measured PSP Mode 7 warm rosy-tan / terracotta parchment gradient (`still03.png`).
    let top_col = vec3<f32>(0.784, 0.635, 0.569);
    let bot_col = vec3<f32>(0.682, 0.494, 0.361);
    var col = mix(bot_col, top_col, smoothstep(0.0, 1.0, uv.y));

    // Fine handmade woven paper / clay micro-emboss texture (directional derivative lighting).
    let tex_uv = uv * vec2<f32>(380.0, 215.0);
    let g0 = noise2(tex_uv);
    let gx = noise2(tex_uv + vec2<f32>(0.8, 0.0)) - g0;
    let gy = noise2(tex_uv + vec2<f32>(0.0, 0.8)) - g0;
    let weave = (gx * 0.65 + gy * 0.75) * 0.032 + (noise2(uv * vec2<f32>(95.0, 54.0)) - 0.5) * 0.014;
    col += vec3<f32>(weave);

    // 4 drifting calligraphic swirl patches across the parchment (subtle in silence, intricate on music/sweep).
    var relief = 0.0;
    for (var i = 0; i < 4; i++) {
        let fi = f32(i);
        let cx = 0.52 * sin(t * (0.14 + fi * 0.03) + fi * 2.1);
        let cy = 0.26 * cos(t * (0.11 + fi * 0.04) + fi * 1.7) - 0.04;
        let w = select(audio_drive, 0.32 + audio_drive * 0.75, i < 2);
        relief += swirl_patch(p, vec2<f32>(cx, cy), t, fi * 4.7, w);
    }

    // Etched umber shadow in grooves + warm cream highlight on raised lips (`still03.png`).
    let shadow = clamp(-relief, 0.0, 1.0);
    let highlight = clamp(relief, 0.0, 1.0);
    col = mix(col, vec3<f32>(0.40, 0.24, 0.14), shadow * 0.58);
    col = mix(col, vec3<f32>(0.90, 0.78, 0.70), highlight * 0.36);

    col *= 0.72 + u.intensity * 0.38;
    col = hue_shift(col, u.hue);
    return vec4<f32>(psp_quantize(col), 1.0);
}
