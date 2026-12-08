// PSP Visual Player Mode 7: Parchment Ink Tendrils (official PSP 6.61 Visual Player Mode 7) —
// matched directly against the 30-second lossless AVI capture (`psp_mode7_avi_sheet.png`), which
// draws delicate, wandering hairline pen-and-ink / vine contour tendrils across warm parchment paper.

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
    let energy = clamp(bass * 0.5 + mid * 0.5 + high * 0.3, 0.0, 1.2);

    // Measured PSP Mode 7 warm rosy-tan / terracotta parchment gradient (`psp_mode7_avi_sheet.png`).
    let top_col = vec3<f32>(0.775, 0.625, 0.558);
    let bot_col = vec3<f32>(0.672, 0.486, 0.354);
    var col = mix(bot_col, top_col, smoothstep(0.0, 1.0, uv.y));

    // Fine handmade paper / linen grain.
    let tex_uv = uv * vec2<f32>(360.0, 205.0);
    let g0 = noise2(tex_uv);
    let gx = noise2(tex_uv + vec2<f32>(0.8, 0.0)) - g0;
    let gy = noise2(tex_uv + vec2<f32>(0.0, 0.8)) - g0;
    col += vec3<f32>((gx * 0.65 + gy * 0.75) * 0.028 + (noise2(uv * vec2<f32>(90.0, 52.0)) - 0.5) * 0.012);

    // Generative hairline pen-and-ink vine/root contour tendrils (`psp_mode7_avi_sheet.png` 00:25..00:50):
    // Domain-warped zero-level isolines of two drifting organic FBM fields produce razor-thin looping ink tendrils!
    let drift1 = vec2<f32>(t * 0.028, -t * 0.021);
    let drift2 = vec2<f32>(-t * 0.024, t * 0.031);

    let q1 = p * 3.4 + drift1;
    let warp1 = vec2<f32>(fbm(q1 * 1.4), fbm(q1 * 1.4 + vec2<f32>(4.2, 1.9))) - vec2<f32>(0.5);
    let field1 = fbm(q1 * 2.3 + warp1 * (2.6 + bass * 0.9));

    let q2 = p * 4.8 + drift2;
    let field2 = fbm(q2 * 2.1 + warp1 * (2.2 + mid * 0.8));

    // Regional growth mask so tendrils cluster organically toward the edges/quadrants and blossom with audio,
    // matching how Mode 7 grows vine clusters across the right and upper edges of the parchment!
    let cluster = smoothstep(0.36 - energy * 0.22, 0.68, fbm(p * 1.8 + vec2<f32>(1.7, -t * 0.04)));

    // Hairline isolines (`abs(field - threshold)`) -> crisp sepia ink strokes!
    let line1 = smoothstep(0.0085, 0.0015, abs(field1 - 0.50)) * cluster;
    let line2 = smoothstep(0.0065, 0.0012, abs(field2 - 0.52)) * cluster * (0.55 + energy * 0.65);
    let line3 = smoothstep(0.0055, 0.0010, abs(field1 - 0.57)) * cluster * (0.35 + high * 0.85);

    let ink = clamp(line1 * 0.65 + line2 * 0.55 + line3 * 0.45, 0.0, 1.0);
    col = mix(col, vec3<f32>(0.42, 0.26, 0.15), ink * 0.62);

    col *= 0.74 + u.intensity * 0.36;
    col = hue_shift(col, u.hue);
    return vec4<f32>(psp_quantize(col), 1.0);
}
