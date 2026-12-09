// PS3 Abstract Landscape / "Canyon" (PS3 XMB Music Visualiser #2)
//
// Matched directly against the 235-second RPCS3 1080p capture (`ps3-vis-canyon_..._timeline_every-10s`)
// and full-res 1080p stills (`silence_acc1_still03.png`, `dark-and-long_acc1_still03.png`):
//   Chapter 0 (0-26s):   Deep Cobalt/Sapphire Ocean Valley with glowing electric-blue mist
//   Chapter 1 (26-52s):  Silvery Snow Valley -> Pale Sage Sky with rushing Violet/White Shards & Sparks (`still03`)
//   Chapter 2 (52-84s):  Emerald/Cyan Silk Aurora Ridges on pitch-black night sky
//   Chapter 3 (84-116s): Glossy Metallic Bronze/Sand Dunes with raking specular streaks
//   Chapter 4 (116-155s): Motion-Streaked Olive Hill Crest Dome under soft Teal Sky (`silence_still03`)
// Kept purely trigonometric inside the 18-step raymarch loop for locked 60+ FPS on Retina/4K.

struct CanyonWorld {
    sky_top: vec3<f32>,
    sky_hor: vec3<f32>,
    rock_dark: vec3<f32>,
    rock_lit: vec3<f32>,
    spec_col: vec3<f32>,
    // +1.0 = U-shaped canyon valley (`0s`, `60s`, `90s`), -0.85 = convex hill crest dome (`120s` `silence_still03`)!
    valley_sign: f32,
}

fn world_at(idx: i32) -> CanyonWorld {
    if (idx == 0) {
        return CanyonWorld(
            vec3<f32>(0.01, 0.08, 0.24),
            vec3<f32>(0.10, 0.54, 0.96),
            vec3<f32>(0.01, 0.03, 0.11),
            vec3<f32>(0.07, 0.32, 0.68),
            vec3<f32>(0.55, 0.88, 1.00),
            1.0,
        );
    }
    if (idx == 1) {
        // Silvery Snow -> Pale Sage Sky (`20s-45s`)
        return CanyonWorld(
            vec3<f32>(0.54, 0.64, 0.65),
            vec3<f32>(0.68, 0.76, 0.76),
            vec3<f32>(0.38, 0.42, 0.48),
            vec3<f32>(0.78, 0.82, 0.86),
            vec3<f32>(1.00, 0.99, 1.00),
            0.65,
        );
    }
    if (idx == 2) {
        // Emerald/Cyan Aurora on Pitch-Black Sky (`50s-85s`)
        return CanyonWorld(
            vec3<f32>(0.002, 0.005, 0.012),
            vec3<f32>(0.02, 0.16, 0.22),
            vec3<f32>(0.004, 0.030, 0.040),
            vec3<f32>(0.05, 0.42, 0.44),
            vec3<f32>(0.52, 1.00, 0.88),
            1.0,
        );
    }
    if (idx == 3) {
        // Glossy Bronze/Sand Dunes on Dark Slate Sky (`90s-115s`)
        return CanyonWorld(
            vec3<f32>(0.05, 0.06, 0.06),
            vec3<f32>(0.22, 0.24, 0.22),
            vec3<f32>(0.07, 0.06, 0.03),
            vec3<f32>(0.46, 0.42, 0.25),
            vec3<f32>(1.00, 0.95, 0.76),
            0.25,
        );
    }
    // Motion-Streaked Olive Hill Crest Dome under Soft Teal Sky (`120s-135s` = `silence_acc1_still03.png`!)
    return CanyonWorld(
        vec3<f32>(0.34, 0.60, 0.61),
        vec3<f32>(0.48, 0.68, 0.67),
        vec3<f32>(0.06, 0.11, 0.02),
        vec3<f32>(0.42, 0.48, 0.14),
        vec3<f32>(0.68, 0.74, 0.42),
        -0.85,
    );
}

fn blend_world(phase: f32) -> CanyonWorld {
    let seg = fract(phase) * 5.0;
    let i0 = i32(floor(seg));
    let i1 = (i0 + 1) % 5;
    let f = smoothstep(0.58, 0.98, fract(seg));
    let a = world_at(i0);
    let b = world_at(i1);
    return CanyonWorld(
        mix(a.sky_top, b.sky_top, f),
        mix(a.sky_hor, b.sky_hor, f),
        mix(a.rock_dark, b.rock_dark, f),
        mix(a.rock_lit, b.rock_lit, f),
        mix(a.spec_col, b.spec_col, f),
        mix(a.valley_sign, b.valley_sign, f),
    );
}

fn canyon_height_fast(xz: vec2<f32>, bass: f32, mid: f32, valley_sign: f32) -> f32 {
    let meander = 1.45 * sin(xz.y * 0.10) + 0.55 * cos(xz.y * 0.21);
    let dx = xz.x - meander;
    let profile = 1.80 * (1.0 - exp(-dx * dx * 0.14)) * valley_sign;

    let w1 = sin(dx * 0.72 + xz.y * 0.24) * cos(dx * 0.48 - xz.y * 0.19);
    let w2 = 0.42 * sin(dx * 1.55 - xz.y * 0.41 + w1 * 1.4);
    let ripples = 0.12 * sin(dx * 3.1 + xz.y * 0.65 + w1 * 2.2) * (0.65 + mid * 0.65);
    let hills = (w1 * 0.50 + w2) * (1.0 + bass * 0.50) + ripples;
    let mask = mix(0.25, 1.0, smoothstep(0.0, 2.4, abs(dx)));
    return profile + hills * mask;
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / u.resolution.y;
    let uv = vec2<f32>(frag.x / u.resolution.x, 1.0 - frag.y / u.resolution.y);
    let ndc = vec2<f32>((uv.x - 0.5) * 2.0 * aspect, (uv.y - 0.5) * 2.0);

    let t = u.time;
    let react = max(0.35, u.reactivity);
    let bass = u.audio.x * react;
    let mid = u.audio.y * react;
    let high = u.audio.z * react;

    let loop_phase = fract(t / 155.0 + f32(u.seed % 97u) * 0.01);
    let w = blend_world(loop_phase);

    // Pale-sky Floating Shards & Star-Sparks interlude (`30s-45s` -> `loop_phase` ~ `0.19..0.31`,
    // matching `dark-and-long_acc1_still03.png`!).
    let shard_fade = smoothstep(0.18, 0.22, loop_phase) * smoothstep(0.33, 0.29, loop_phase);

    let z_cam = t * 3.55;
    let cam_x = 1.45 * sin(z_cam * 0.10) + 0.55 * cos(z_cam * 0.21) + 0.35 * sin(t * 0.26);
    let ground_below = canyon_height_fast(vec2<f32>(cam_x, z_cam), bass, mid, w.valley_sign);
    let ro = vec3<f32>(cam_x, ground_below + 0.78 + 0.14 * sin(t * 0.32), z_cam);

    let look_z = z_cam + 5.2;
    let look_x = 1.45 * sin(look_z * 0.10) + 0.55 * cos(look_z * 0.21);
    let fwd = normalize(vec3<f32>(look_x - cam_x, -0.15 + 0.05 * sin(t * 0.22), 5.2));
    let bank = 0.15 * sin(t * 0.26);
    let world_up = normalize(vec3<f32>(sin(bank), cos(bank), 0.0));
    let right = normalize(cross(fwd, world_up));
    let up = cross(right, fwd);
    let rd = normalize(fwd * 1.45 + right * ndc.x + up * ndc.y);

    let sky_t = clamp(rd.y * 2.2 + 0.25, 0.0, 1.0);
    var col = mix(w.sky_hor, w.sky_top, smoothstep(0.0, 1.0, sky_t));

    if (!(rd.y > 0.08 && ro.y + rd.y * 2.0 > 2.45) && shard_fade < 0.96) {
        var dist = 0.40;
        var prev_dist = dist;
        var prev_diff = 1.0;
        var hit = false;
        for (var i = 0; i < 18; i++) {
            let p = ro + rd * dist;
            let h = canyon_height_fast(p.xz, bass, mid, w.valley_sign);
            let diff = p.y - h;
            if (diff < 0.0) {
                let frac = clamp(prev_diff / max(prev_diff - diff, 1e-4), 0.0, 1.0);
                dist = mix(prev_dist, dist, frac);
                hit = true;
                break;
            }
            prev_dist = dist;
            prev_diff = diff;
            dist += max(diff * 0.68, 0.20 + dist * 0.065);
            if (dist > 30.0) {
                break;
            }
        }

        if (hit) {
            let pos = ro + rd * dist;
            let eps = 0.11 + dist * 0.012; // Soft shallow-DOF normals matching PS3's dreamy defocused look!
            let h_c = canyon_height_fast(pos.xz, bass, mid, w.valley_sign);
            let h_x = canyon_height_fast(pos.xz + vec2<f32>(eps, 0.0), bass, mid, w.valley_sign);
            let h_z = canyon_height_fast(pos.xz + vec2<f32>(0.0, eps), bass, mid, w.valley_sign);
            let n = normalize(vec3<f32>(h_c - h_x, eps, h_c - h_z));

            // Forward longitudinal motion-blur streaks (`silence_acc1_still03.png`!):
            // High frequency across X, stretched long along Z!
            let streak = noise2(vec2<f32>(pos.x * 7.5, pos.z * 0.16 - t * 0.8));

            let light_dir = normalize(vec3<f32>(0.35 * sin(t * 0.09), 0.36, 0.90));
            let view_dir = -rd;
            let ndl = clamp(dot(n, light_dir), 0.0, 1.0);
            let half_v = normalize(light_dir + view_dir);
            let spec = pow(max(dot(n, half_v), 0.0), 24.0) * (0.75 + high * 0.65);
            let rim = pow(1.0 - max(dot(n, view_dir), 0.0), 2.8);

            var surf = mix(w.rock_dark, w.rock_lit, smoothstep(0.0, 0.85, ndl) * (0.78 + 0.38 * streak));
            surf += w.spec_col * spec * (0.55 + 0.45 * streak);
            surf += w.sky_hor * rim * 0.36 * (1.0 + bass * 0.45);

            // Soft horizon DOF blend + valley mist.
            let valley_fog = exp(-max(pos.y + 0.35, 0.0) * 1.35) * 0.40;
            let dist_fog = 1.0 - exp(-dist * dist * 0.0040);
            let fog_amount = clamp(dist_fog + valley_fog * (1.0 - dist_fog), 0.0, 1.0);
            let terrain_col = mix(surf, w.sky_hor, fog_amount);
            col = mix(terrain_col, col, shard_fade);
        }
    }

    // Pale-Sky Rushing Shards & Star-Sparks layer (`30s-45s`, `dark-and-long_acc1_still03.png`)!
    if (shard_fade > 0.01) {
        var sky_mist = mix(vec3<f32>(0.62, 0.73, 0.74), vec3<f32>(0.53, 0.67, 0.69), uv.y);
        // Soft pale-ivory cloud wisps drifting past (`30s` frame).
        let wisp = 0.65 * noise2(ndc * 1.4 + vec2<f32>(t * 0.18, -t * 0.12))
            + 0.35 * noise2(ndc * 2.9 - vec2<f32>(t * 0.24, t * 0.15));
        let shard_sub = smoothstep(0.27, 0.23, loop_phase); // Shards peak around 30s (`0.19-0.25`), calm stars at 40s (`0.26-0.31`)
        sky_mist += vec3<f32>(0.24, 0.25, 0.18) * smoothstep(0.52, 0.86, wisp) * shard_sub;

        // 10 defocused perspective-rushing 3D violet & dark-obsidian shards (`30s` RPCS3 frame).
        if (shard_sub > 0.01) {
            for (var k = 0; k < 10; k++) {
                let fk = f32(k);
                let z_p = fract(fk * 0.137 - t * (0.28 + 0.03 * (fk % 3.0)));
                let depth = 0.18 + z_p * 2.6;
                let ang_k = fk * 2.39996 + 0.4;
                let rad_k = 0.28 + 0.42 * fract(fk * 0.618);
                let center = vec2<f32>(cos(ang_k) * rad_k * aspect * 0.7, sin(ang_k) * rad_k) / depth;
                let radial = normalize(center + vec2<f32>(1e-4, 1e-4));
                let perp = vec2<f32>(-radial.y, radial.x);
                let rel = ndc - center;
                let along = dot(rel, radial);
                let across = dot(rel, perp);
                let len_s = (0.16 + 0.10 * fract(fk * 0.37)) / depth;
                let wid_s = (0.020 + 0.012 * fract(fk * 0.73)) / depth;
                // Soft DOF defocused ribbon shard mask
                let m_s = smoothstep(len_s, len_s * 0.15, abs(along))
                    * smoothstep(wid_s, wid_s * 0.18, abs(across))
                    * smoothstep(0.04, 0.22, z_p)
                    * smoothstep(1.0, 0.75, z_p);
                let is_dark = (k % 3) == 0;
                let s_col = select(vec3<f32>(0.34, 0.20, 0.78), vec3<f32>(0.05, 0.03, 0.14), is_dark);
                sky_mist = mix(sky_mist, s_col, m_s * 0.82 * shard_sub);
            }
        }

        // Sparse jittered pinpoint star-sparks with soft halo (`40s` RPCS3 frame)!
        let spark_grid = ndc * vec2<f32>(3.4, 3.4) + vec2<f32>(t * 0.08, -t * 0.11);
        let sp_cell = vec2<i32>(floor(spark_grid));
        let jx = rand2(sp_cell, 31u) - 0.5;
        let jy = rand2(sp_cell, 47u) - 0.5;
        let sp_f = fract(spark_grid) - vec2<f32>(0.5) - vec2<f32>(jx, jy) * 0.42;
        let sp_r = rand2(sp_cell, 29u);
        if (sp_r > 0.86) {
            let d = length(sp_f);
            let edge_fade = smoothstep(0.28, 0.08, d);
            let mag = (0.45 + 0.75 * fract(sp_r * 17.3)) * (0.65 + high * 0.65);
            let core = exp(-d * d * 460.0);
            let halo = exp(-d * d * 55.0) * 0.35 * edge_fade;
            sky_mist += vec3<f32>(0.96, 1.0, 0.94) * (core + halo) * mag;
        }
        col = mix(col, sky_mist, shard_fade);
    }

    col *= 0.58 + u.intensity * 0.58;
    if (has_custom_theme()) {
        let luma = dot(col, vec3<f32>(0.299, 0.587, 0.114));
        let tinted = mix(u.palette_bot.rgb * 0.45, u.palette_acc.rgb * 1.25, clamp(luma * 1.35, 0.0, 1.0));
        col = mix(col, tinted, 0.62);
    }
    col = hue_shift(col, u.hue);
    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
