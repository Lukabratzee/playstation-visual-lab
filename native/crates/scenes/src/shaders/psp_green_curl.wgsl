// PSP Visual Player Mode 6: Green Curl — vibrant lime-green canvas with a dancing luminous neon light-ribbon curl.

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

    // Iconic vibrant lime-green backdrop observed in PPSSPP Mode 6.
    var col = mix(vec3<f32>(0.52, 0.68, 0.02), vec3<f32>(0.62, 0.78, 0.04), uv.y);

    // Parametric 3D-like Lissajous / curl light-ribbon sampled along 28 trailing beads.
    var glow_acc = vec3<f32>(0.0);
    for (var i = 0; i < 28; i++) {
        let fi = f32(i) / 27.0;
        let ts = t * (1.35 + bass * 0.4) - fi * 1.15;
        let rx = (0.28 + 0.16 * bass) * sin(ts * 1.7 + sin(ts * 0.6));
        let ry = (0.16 + 0.14 * mid) * cos(ts * 2.3 + cos(ts * 0.8));
        let pt = vec2<f32>(rx, ry);

        let d = length(p - pt);
        let head = 1.0 - fi;
        let width = mix(0.010, 0.026, head) * (1.0 + high * 0.35);
        let core = exp(-d * d / (width * width));
        let halo = exp(-d * 18.0) * 0.18;

        // Neon yellow-white head trailing into electric cyan and magenta-orange sparks.
        let c_head = vec3<f32>(1.0, 1.0, 0.82);
        let c_mid = vec3<f32>(0.38, 0.92, 1.0);
        let c_tail = vec3<f32>(1.0, 0.52, 0.25);
        let bead_col = mix(mix(c_tail, c_mid, smoothstep(0.0, 0.55, head)), c_head, smoothstep(0.55, 1.0, head));
        glow_acc += bead_col * (core * 0.55 + halo) * (0.25 + 0.75 * head);
    }

    col += glow_acc * (0.7 + u.intensity * 0.55);
    col = hue_shift(col, u.hue);
    return vec4<f32>(psp_quantize(col), 1.0);
}
