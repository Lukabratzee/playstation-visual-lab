// PS3 XMB Waves — silk cloth ribbons + sparkle dust over the measured PS3 theme/month/time-of-day gradient.

fn ps3_xmb_waves(uv: vec2<f32>, t: f32) -> vec3<f32> {
    let beat = u.audio.x * u.reactivity;
    let mid = u.audio.y * u.reactivity;
    let high = u.audio.z * u.reactivity;

    // Measured PS3 vertical gradient (bottom -> top, uv.y = 0 at bottom, 1 at top).
    var bg = mix(u.palette_bot.rgb, u.palette_top.rgb, smoothstep(0.0, 1.0, uv.y));
    // Subtle diagonal sheen characteristic of the XMB backdrop.
    let sheen = 0.04 * sin(uv.x * 2.8 - uv.y * 1.4 + t * 0.10);
    bg += u.palette_acc.rgb * sheen;

    var c = bg;

    // 7 layered translucent silk ribbons with crisp specular crest lines.
    for (var i = 0; i < 7; i++) {
        let fi = f32(i);
        let phase = t * (0.20 + fi * 0.015) + fi * 0.68;
        let swell = 0.055 * sin(uv.x * 4.4 + phase)
            + 0.028 * sin(uv.x * 8.7 - phase * 0.62)
            + 0.015 * sin(uv.x * 2.2 + t * 0.14);
        let audio_lift = sin(uv.x * 6.5 + phase) * (beat * 0.032 + mid * 0.014);
        let center_y = 0.48 + swell + audio_lift - (fi - 3.0) * 0.012;

        let d = uv.y - center_y;
        let ad = abs(d);
        if (ad > 0.24) {
            continue;
        }

        // Soft translucent cloth body + sharp bright edge fold.
        let ad2 = ad * ad;
        let cloth = exp(-ad2 * (260.0 + fi * 40.0));
        let edge = exp(-ad2 * 5200.0);
        let fold = smoothstep(0.06, -0.02, d) * exp(-ad2 * 160.0) * 0.35;

        let ribbon_tint = mix(u.palette_acc.rgb, vec3<f32>(1.0, 1.0, 1.0), 0.35 + fi * 0.06);
        let glow = (0.14 * cloth + 0.16 * edge + fold * 0.12) * (0.55 + u.intensity * 0.75);
        c += ribbon_tint * glow * (1.0 + high * 0.25);
    }

    // Fine drifting sparkle dust (PCG-seeded, cell-contained so never clipped).
    let cells = uv * vec2<f32>(88.0, 52.0);
    let home = floor(cells);
    let f = fract(cells);
    var point = 0.0;
    for (var yy = -1; yy <= 1; yy++) {
        for (var xx = -1; xx <= 1; xx++) {
            let offset = vec2<i32>(xx, yy);
            let cell = vec2<i32>(home) + offset;
            let rnd = rand2(cell, 0u);
            // Early-out 98.2% of empty cells before evaluating trig/exp/extra hashes (byte-identical output).
            if (rnd < 0.982) {
                continue;
            }
            var loc = vec2<f32>(0.15 + rand2(cell, 1u) * 0.70, 0.18 + rand2(cell, 2u) * 0.64);
            loc.y += 0.10 * sin(t * (0.10 + rnd * 0.18) + rnd * 6.2831);
            let diff = f - vec2<f32>(offset) - loc;
            let d2 = dot(diff, diff);
            if (d2 > 0.06) {
                continue;
            }
            let twinkle = 0.5 + 0.5 * sin(t * (1.2 + rnd * 2.4) + rnd * 12.0);
            point += exp(-d2 * 170.0) * (0.18 + 0.65 * rand2(cell, 3u)) * (0.65 + 0.35 * twinkle);
        }
    }
    c += mix(u.palette_acc.rgb, vec3<f32>(1.0), 0.65) * point * u.intensity * 0.75;
    return c;
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = vec2<f32>(frag.x / u.resolution.x, 1.0 - frag.y / u.resolution.y);
    var col = ps3_xmb_waves(uv, u.time);
    col = hue_shift(col, u.hue);
    col = pow(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(0.94));
    return vec4<f32>(col, 1.0);
}
