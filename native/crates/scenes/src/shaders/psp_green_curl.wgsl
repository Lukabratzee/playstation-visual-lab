// PSP Visual Player Mode 6: Green Curl — acrobatic 3D twisting double-strand of discrete glowing
// pink/yellow/tangerine beads over the measured olive-chartreuse backdrop (`psp-vis-6` & `still03.png`).

fn curl_path(ts: f32, bass: f32, mid: f32) -> vec3<f32> {
    // Tumbling 3D Lissajous ribbon path that forms figure-8s, hairpins, and graceful loops.
    let scale = 0.27 + 0.11 * bass;
    let x = scale * (sin(ts * 1.35) + 0.58 * cos(ts * 2.75 + 0.4));
    let y = scale * 0.80 * (cos(ts * 1.75) + 0.52 * sin(ts * 3.10 - 0.7)) + 0.04;
    let z = 0.22 * sin(ts * 2.15 + mid * 1.2);
    return vec3<f32>(x, y, z);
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

    // Exact olive-chartreuse backdrop sampled from PPSSPP Mode 6 (`rgb(165, 189, 8)`).
    var col = mix(vec3<f32>(0.625, 0.720, 0.028), vec3<f32>(0.665, 0.758, 0.036), uv.y * 0.6);

    // Wandering anchor so the ribbon dances across the upper-center & center of the frame.
    let anchor = vec2<f32>(0.16 * sin(t * 0.41), 0.08 + 0.11 * cos(t * 0.33));

    // Two intertwined 3D beaded strands (36 discrete beads per strand) forming twisting loops & ladders.
    for (var i = 35; i >= 0; i--) {
        let fi = f32(i) / 35.0; // 0 = bright head, 1 = fading dotted tail
        let ts = t * (1.55 + bass * 0.25) - fi * (1.65 + mid * 0.55);
        let spine = curl_path(ts, bass, mid);
        let delta = curl_path(ts + 0.04, bass, mid) - spine;
        let perp = vec2<f32>(-delta.y, delta.x);
        let perp_len = length(perp);
        let normal2 = select(vec2<f32>(0.0, 1.0), perp / max(perp_len, 1e-5), perp_len > 1e-5);

        let twist = sin(fi * 9.0 - t * 3.8);
        let sep = (0.014 + 0.024 * sin(fi * 3.14159)) * twist * (1.0 + high * 0.45);
        let z_scale = 1.0 / (1.25 - spine.z);

        let pt_a = anchor + spine.xy * z_scale + normal2 * sep;
        let pt_b = anchor + spine.xy * z_scale - normal2 * sep;

        let head = max(1.0 - fi, 0.0);
        // Avoid `pow(0.0, y)` which evaluates via `exp2(y * log2(0.0))` and yields NaN on Metal!
        let fade = head * sqrt(head);
        let r_a = (0.0065 + 0.0085 * head) * z_scale;
        let r_b = (0.0050 + 0.0065 * head) * z_scale;

        let d_a = length(p - pt_a);
        let d_b = length(p - pt_b);

        if (d_a < r_a * 3.2) {
            let core_a = exp(-pow(d_a / r_a, 2.0));
            let halo_a = exp(-d_a / (r_a * 1.9)) * 0.32;
            // Strand A: hot pastel-pink/white tip -> warm lemon-yellow -> tangerine/coral tail (`still03.png`).
            let c_tip = vec3<f32>(1.0, 0.76, 0.92);
            let c_mid = vec3<f32>(1.0, 0.96, 0.38);
            let c_tail = vec3<f32>(1.0, 0.52, 0.16);
            let bead_col = mix(mix(c_tail, c_mid, smoothstep(0.15, 0.72, head)), c_tip, smoothstep(0.82, 1.0, head));
            let w = clamp((core_a * 0.85 + halo_a) * fade * (0.65 + u.intensity * 0.45), 0.0, 1.0);
            col = mix(col, bead_col, w * 0.78) + bead_col * core_a * fade * 0.22;
        }

        if (d_b < r_b * 3.0) {
            let core_b = exp(-pow(d_b / r_b, 2.0));
            // Strand B: crisp lime-yellow / pale cream partner beads creating the double-helix ladder look.
            let c_partner = mix(vec3<f32>(0.88, 0.62, 0.18), vec3<f32>(0.96, 1.0, 0.62), head);
            let w_b = clamp(core_b * fade * 0.62 * (0.65 + u.intensity * 0.45), 0.0, 1.0);
            col = mix(col, c_partner, w_b);
        }
    }

    col = hue_shift(col, u.hue);
    return vec4<f32>(psp_quantize(col), 1.0);
}
