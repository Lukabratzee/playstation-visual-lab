// PSP Visual Player Mode 7: Warm Paper Ripple — subtle warm sepia/kraft paper texture with organic audio-reactive ripples.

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

    // Fine organic paper grain.
    let grain = (noise2(uv * vec2<f32>(220.0, 140.0)) - 0.5) * 0.045
        + (noise2(uv * vec2<f32>(60.0, 40.0) + vec2<f32>(3.1, 7.2)) - 0.5) * 0.03;

    // Concentric & drifting organic water-on-paper ripples driven by bass/mid.
    let r1 = length(p - vec2<f32>(0.22 * sin(t * 0.35), 0.14 * cos(t * 0.28)));
    let r2 = length(p + vec2<f32>(0.26 * cos(t * 0.29), 0.12 * sin(t * 0.33)));
    let w1 = sin(r1 * 28.0 - t * 3.8) * exp(-r1 * 2.2) * (0.18 + bass * 0.85);
    let w2 = sin(r2 * 22.0 - t * 3.1) * exp(-r2 * 2.0) * (0.14 + mid * 0.75);
    let ripple = (w1 + w2) * 0.08;

    // Warm sunlit sepia/terracotta paper gradient observed in PPSSPP Mode 7.
    let base_top = vec3<f32>(0.68, 0.52, 0.42);
    let base_bot = vec3<f32>(0.58, 0.41, 0.31);
    var col = mix(base_bot, base_top, smoothstep(0.0, 1.0, uv.y + ripple));

    // Subtle specular sheen along ripple crests.
    let sheen = smoothstep(0.015, 0.06, ripple) * 0.16 - smoothstep(-0.015, -0.06, ripple) * 0.10;
    col += vec3<f32>(1.0, 0.90, 0.80) * sheen + vec3<f32>(grain);

    col *= 0.65 + u.intensity * 0.45;
    col = hue_shift(col, u.hue);
    return vec4<f32>(psp_quantize(col), 1.0);
}
