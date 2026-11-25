// PSP Visual Player Mode 3: Particle Nebula — 3D tumbling multi-arm fountain of soft translucent
// bokeh-ring sprites (`○`) over an emerald-pine backdrop, modelled directly on `psp-vis-3` captures.

fn rot3_yx(v: vec3<f32>, ay: f32, ax: f32) -> vec3<f32> {
    let cy = cos(ay);
    let sy = sin(ay);
    let v1 = vec3<f32>(v.x * cy + v.z * sy, v.y, -v.x * sy + v.z * cy);
    let cx = cos(ax);
    let sx = sin(ax);
    return vec3<f32>(v1.x, v1.y * cx - v1.z * sx, v1.y * sx + v1.z * cx);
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
    let energy = clamp(bass * 0.55 + mid * 0.45 + high * 0.25, 0.0, 1.2);

    // Measured PSP Mode 3 diagonal emerald-pine gradient (dark pine bottom-left -> rich teal-green top-right).
    let diag = clamp(uv.x * 0.45 + uv.y * 0.65, 0.0, 1.0);
    var col = mix(vec3<f32>(0.035, 0.125, 0.075), vec3<f32>(0.115, 0.365, 0.265), smoothstep(0.0, 1.0, diag));

    // Drifting 3D emitter origin (upper-right / center-right bias observed in PPSSPP captures).
    let emit_xy = vec2<f32>(0.14 * sin(t * 0.31 + 0.6) + 0.08, 0.10 * cos(t * 0.27) + 0.05);

    // 11 curved 3D tentacle streams x 24 bokeh-ring sprites = 264 projected 3D sprites.
    var ring_accum = vec3<f32>(0.0);
    var core_accum = 0.0;

    for (var arm = 0; arm < 11; arm++) {
        let fa = f32(arm);
        let base_az = fa * 0.571198 + sin(fa * 1.9) * 0.28;
        let base_el = cos(fa * 2.1) * 0.58;

        for (var k = 0; k < 24; k++) {
            let fk = f32(k);
            let age = fract(fk / 24.0 - t * (0.22 + 0.10 * energy) + fa * 0.061);
            let arc = age * 2.55;

            let curl_az = base_az + age * (2.05 + 0.40 * sin(t * 0.42 + fa));
            let curl_el = base_el + 0.48 * sin(age * 3.2 - t * 0.52 + fa);
            let dir3 = vec3<f32>(cos(curl_el) * cos(curl_az), sin(curl_el), cos(curl_el) * sin(curl_az));

            // Natural per-sprite spread + dramatic audio-driven nebula dispersion (`psp-vis-3` row 2 & `still03.png`).
            let h1 = rand2(vec2<i32>(arm * 31 + k, k * 17), 9u) - 0.5;
            let h2 = rand2(vec2<i32>(k * 23, arm * 13 + k), 11u) - 0.5;
            let h3 = rand2(vec2<i32>(arm * 7 + k, k * 41), 13u) - 0.5;
            let base_spread = 0.07 * age;
            let audio_puff = energy * (0.35 + 0.85 * age);
            var pos3 = dir3 * (0.025 + arc * 0.43) + vec3<f32>(h1, h2, h3) * (base_spread + audio_puff);
            pos3 = rot3_yx(pos3, t * 0.34, 0.42 * sin(t * 0.23));

            let z_cam = 1.45 - pos3.z;
            let proj = emit_xy + pos3.xy / max(z_cam, 0.35);
            let d = length(p - proj);

            // Depth-of-field sprite radius: closer & older sprites expand into soft translucent bokeh rings!
            let radius = (0.016 + age * 0.030 + energy * 0.012) / max(z_cam * 0.85, 0.45);
            if (d < radius * 1.65) {
                let norm_d = d / radius;
                // Signature PSP Mode 3 hollow bokeh-ring profile (`○` soft rim + translucent disc fill).
                let disc = smoothstep(1.12, 0.65, norm_d) * 0.32;
                let rim = exp(-pow((norm_d - 0.82) / 0.22, 2.0)) * 0.72;
                let fade = sin(age * 3.14159265) * smoothstep(1.0, 0.12, age * 0.85);
                let sprite = (disc + rim) * fade;

                // Warm cream-yellow near emitter, cooling to soft mint/chartreuse-sage outward.
                let tint = mix(vec3<f32>(1.0, 0.98, 0.76), vec3<f32>(0.58, 0.88, 0.62), smoothstep(0.05, 0.75, age));
                ring_accum += tint * sprite * 0.26;
                core_accum += smoothstep(0.25, 0.0, age) * sprite * 0.18;
            }
        }
    }

    // Soft glowing cream-white emitter heart where all streams originate.
    let d_emit = length(p - emit_xy);
    let emitter_glow = exp(-d_emit * d_emit * 42.0) * (0.55 + bass * 0.45);

    col += ring_accum * (0.80 + u.intensity * 0.55);
    col += vec3<f32>(1.0, 0.99, 0.82) * (emitter_glow + core_accum) * (0.75 + u.intensity * 0.45);

    col = hue_shift(col, u.hue);
    return vec4<f32>(psp_quantize(col), 1.0);
}
