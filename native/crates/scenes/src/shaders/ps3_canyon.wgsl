// PS3 Canyon — dreamy multi-palette procedural ridge flythrough with audio-reactive crest energy and bokeh.
// Inspired by the RPCS3 Canyon timeline captures (teal/green hills, amber/rose sunset, twilight blue, misty ridges).

fn canyon_palette(phase: f32) -> array<vec3<f32>, 3> {
    // 4 distinct palettes observed in the RPCS3 Canyon 235s timeline, blended smoothly over ~155s.
    let seg = fract(phase) * 4.0;
    let idx = i32(floor(seg));
    let f = smoothstep(0.0, 1.0, fract(seg));

    // Palette 0: Teal sky, emerald/olive ridge, warm sunlit mist
    let s0 = vec3<f32>(0.18, 0.56, 0.58);
    let r0 = vec3<f32>(0.24, 0.46, 0.14);
    let g0 = vec3<f32>(0.78, 0.88, 0.84);

    // Palette 1: Golden-yellow sky, coral/pink ridge, lavender haze
    let s1 = vec3<f32>(0.98, 0.80, 0.22);
    let r1 = vec3<f32>(0.88, 0.42, 0.48);
    let g1 = vec3<f32>(0.68, 0.58, 0.72);

    // Palette 2: Deep twilight blue water/sky, silvery-blue ridges, bright cyan horizon
    let s2 = vec3<f32>(0.06, 0.16, 0.36);
    let r2 = vec3<f32>(0.12, 0.28, 0.46);
    let g2 = vec3<f32>(0.66, 0.90, 0.98);

    // Palette 3: Pale sage mist sky, warm ochre/bronze dunes, soft cream glow
    let s3 = vec3<f32>(0.76, 0.84, 0.82);
    let r3 = vec3<f32>(0.42, 0.36, 0.26);
    let g3 = vec3<f32>(0.92, 0.86, 0.74);

    if (idx == 0) { return array<vec3<f32>, 3>(mix(s0, s1, f), mix(r0, r1, f), mix(g0, g1, f)); }
    if (idx == 1) { return array<vec3<f32>, 3>(mix(s1, s2, f), mix(r1, r2, f), mix(g1, g2, f)); }
    if (idx == 2) { return array<vec3<f32>, 3>(mix(s2, s3, f), mix(r2, r3, f), mix(g2, g3, f)); }
    return array<vec3<f32>, 3>(mix(s3, s0, f), mix(r3, r0, f), mix(g3, g0, f));
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = vec2<f32>(frag.x / u.resolution.x, 1.0 - frag.y / u.resolution.y);
    let t = u.time;
    let react = max(0.35, u.reactivity);
    let bass = u.audio.x * react;
    let mid = u.audio.y * react;
    let high = u.audio.z * react;

    let pal = canyon_palette(t / 155.0 + f32(u.seed % 100u) * 0.01);
    let sky_col = pal[0];
    let ridge_col = pal[1];
    let glow_col = pal[2];

    // Dreamy sky gradient with a soft low sun/horizon bloom.
    var col = mix(glow_col, sky_col, smoothstep(0.18, 0.92, uv.y));
    let sun_pos = vec2<f32>(0.5 + 0.22 * sin(t * 0.09), 0.56 + 0.08 * cos(t * 0.07));
    let sun_d = length((uv - sun_pos) * vec2<f32>(u.resolution.x / u.resolution.y, 1.0));
    col += glow_col * exp(-sun_d * sun_d * 4.5) * (0.45 + bass * 0.35);

    // 6 layered depth-of-field canyon ridges scrolling toward the camera.
    for (var i = 0; i < 6; i++) {
        let fi = f32(i);
        let depth = (fi + 1.0) / 6.0; // 0 = far, 1 = near
        let speed = 0.06 + depth * 0.14;
        let x_coord = uv.x * (2.2 + depth * 2.4) + t * speed + fi * 3.7;
        let h_noise = fbm(vec2<f32>(x_coord, fi * 1.9 + t * 0.03));
        let ridge_h = 0.14 + (1.0 - depth) * 0.34
            + (h_noise - 0.5) * (0.20 + bass * 0.14)
            + 0.04 * sin(uv.x * 5.0 + t * 0.4 + fi) * (0.4 + mid);

        // Soft defocused silhouette edge (shallower blur in mid-ground, dreamier in foreground/far).
        let softness = mix(0.035, 0.014, sin(depth * 3.14159));
        let mask = smoothstep(ridge_h + softness, ridge_h - softness, uv.y);

        // Ridge internal shading: sunlit crest fading into deep valley shadow.
        let crest = exp(-abs(uv.y - ridge_h) * 22.0);
        let shade = mix(ridge_col * (0.38 + 0.5 * (1.0 - depth)), glow_col, crest * (0.45 + high * 0.35));
        // Atmospheric perspective blends far ridges into the haze.
        let fogged = mix(glow_col, shade, 0.28 + 0.72 * depth);
        col = mix(col, fogged, mask * (0.65 + 0.35 * depth));
    }

    // Soft out-of-focus floating bokeh motes (observed in Canyon captures).
    let b_grid = uv * vec2<f32>(16.0, 9.0);
    let b_cell = vec2<i32>(floor(b_grid));
    let b_f = fract(b_grid);
    var bokeh = 0.0;
    for (var yy = -1; yy <= 1; yy++) {
        for (var xx = -1; xx <= 1; xx++) {
            let off = vec2<i32>(xx, yy);
            let c = b_cell + off;
            let r = rand2(c, 5u);
            if (r > 0.88) {
                var p = vec2<f32>(rand2(c, 6u), rand2(c, 7u));
                p.x += 0.15 * sin(t * 0.25 + r * 20.0);
                p.y += 0.15 * cos(t * 0.21 + r * 14.0);
                let d = length(b_f - vec2<f32>(off) - p);
                let radius = 0.10 + 0.14 * rand2(c, 8u);
                bokeh += smoothstep(radius, radius * 0.45, d) * 0.16;
            }
        }
    }
    col += glow_col * bokeh * (0.6 + high * 0.6);

    col *= 0.55 + u.intensity * 0.55;
    col = hue_shift(col, u.hue);
    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
