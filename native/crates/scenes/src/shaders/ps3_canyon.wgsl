// PS3 Canyon — 3D perspective raymarched canyon valley flight modelled directly on the RPCS3
// 235-second Canyon timeline capture (`ps3-vis-canyon_..._timeline_every-10s_music-dark-and-long.png`).
//
// Cycles smoothly across the 5 observed canyon worlds:
//   0: Deep Cobalt/Sapphire Canyon with glowing electric-blue mist (0s, 150s)
//   1: Silvery Snow/Ice Valley under pale overcast sky (20s, 160s)
//   2: Emerald/Cyan Aurora Ridges on pitch-black sky (50s-85s, 190s-220s)
//   3: Glossy Bronze/Sand Ridges with raking specular highlights (90s-115s)
//   4: Lush Olive-Gold Hills under teal sky (120s-135s)

struct CanyonWorld {
    sky_top: vec3<f32>,
    sky_hor: vec3<f32>,
    rock_dark: vec3<f32>,
    rock_lit: vec3<f32>,
    spec_col: vec3<f32>,
}

fn world_at(idx: i32) -> CanyonWorld {
    if (idx == 0) {
        // Cobalt/Sapphire Canyon (0s, 150s)
        return CanyonWorld(
            vec3<f32>(0.01, 0.08, 0.24),
            vec3<f32>(0.12, 0.56, 0.96),
            vec3<f32>(0.01, 0.04, 0.12),
            vec3<f32>(0.08, 0.34, 0.68),
            vec3<f32>(0.55, 0.88, 1.00),
        );
    }
    if (idx == 1) {
        // Silvery Snow/Ice Valley (20s, 160s)
        return CanyonWorld(
            vec3<f32>(0.56, 0.60, 0.63),
            vec3<f32>(0.72, 0.76, 0.79),
            vec3<f32>(0.34, 0.37, 0.44),
            vec3<f32>(0.78, 0.80, 0.85),
            vec3<f32>(1.00, 0.99, 1.00),
        );
    }
    if (idx == 2) {
        // Emerald/Cyan Aurora Canyon on Black Sky (50s-85s)
        return CanyonWorld(
            vec3<f32>(0.002, 0.006, 0.015),
            vec3<f32>(0.02, 0.16, 0.22),
            vec3<f32>(0.005, 0.035, 0.045),
            vec3<f32>(0.06, 0.42, 0.44),
            vec3<f32>(0.52, 1.00, 0.88),
        );
    }
    if (idx == 3) {
        // Glossy Bronze/Sand Ridges on Dark Slate Sky (90s-115s)
        return CanyonWorld(
            vec3<f32>(0.05, 0.06, 0.06),
            vec3<f32>(0.22, 0.24, 0.22),
            vec3<f32>(0.08, 0.07, 0.04),
            vec3<f32>(0.46, 0.42, 0.26),
            vec3<f32>(1.00, 0.95, 0.76),
        );
    }
    // Olive-Gold Hills under Teal Sky (120s-135s)
    return CanyonWorld(
        vec3<f32>(0.18, 0.48, 0.50),
        vec3<f32>(0.36, 0.64, 0.60),
        vec3<f32>(0.10, 0.16, 0.03),
        vec3<f32>(0.44, 0.50, 0.12),
        vec3<f32>(0.88, 0.92, 0.56),
    );
}

fn blend_world(phase: f32) -> CanyonWorld {
    let seg = fract(phase) * 5.0;
    let i0 = i32(floor(seg));
    let i1 = (i0 + 1) % 5;
    let f = smoothstep(0.62, 0.98, fract(seg));
    let a = world_at(i0);
    let b = world_at(i1);
    return CanyonWorld(
        mix(a.sky_top, b.sky_top, f),
        mix(a.sky_hor, b.sky_hor, f),
        mix(a.rock_dark, b.rock_dark, f),
        mix(a.rock_lit, b.rock_lit, f),
        mix(a.spec_col, b.spec_col, f),
    );
}

// Smooth 3D U-shaped canyon valley heightfield with bounded plateau rims (no steep horizon stepping).
fn canyon_height(xz: vec2<f32>, bass: f32, mid: f32) -> f32 {
    let meander = 1.45 * sin(xz.y * 0.10) + 0.55 * cos(xz.y * 0.21);
    let dx = xz.x - meander;

    // Smooth bounded canyon rim profile: rises cleanly on left & right, then levels off into rolling mesas.
    let valley = 1.85 * (1.0 - exp(-dx * dx * 0.14));

    let n1 = fbm(vec2<f32>(dx * 0.55, xz.y * 0.20));
    let n2 = noise2(vec2<f32>(dx * 1.65 + n1 * 0.85, xz.y * 0.50));
    let ripples = 0.12 * sin(dx * 3.0 + n1 * 3.2) * (0.65 + mid * 0.65);
    let hills = (n1 - 0.45) * (1.05 + bass * 0.55) + (n2 - 0.5) * 0.22 + ripples;

    return valley + hills * (0.42 + 0.58 * smoothstep(0.0, 2.6, abs(dx)));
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

    let w = blend_world(t / 155.0 + f32(u.seed % 97u) * 0.01);

    // Camera skimming low and fast down the winding canyon channel.
    let z_cam = t * 2.35;
    let cam_x = 1.35 * sin(z_cam * 0.11) + 0.55 * cos(z_cam * 0.23) + 0.45 * sin(t * 0.22);
    let ground_below = canyon_height(vec2<f32>(cam_x, z_cam), bass, mid);
    let ro = vec3<f32>(cam_x, max(ground_below + 0.82, 0.55 + 0.20 * sin(t * 0.31)), z_cam);

    let look_z = z_cam + 5.0;
    let look_x = 1.35 * sin(look_z * 0.11) + 0.55 * cos(look_z * 0.23);
    let fwd = normalize(vec3<f32>(look_x - cam_x, -0.14 + 0.06 * sin(t * 0.19), 5.0));
    let bank = 0.16 * sin(t * 0.24);
    let world_up = normalize(vec3<f32>(sin(bank), cos(bank), 0.0));
    let right = normalize(cross(fwd, world_up));
    let up = cross(right, fwd);
    let rd = normalize(fwd * 1.45 + right * ndc.x + up * ndc.y);

    // Sky gradient.
    let sky_t = clamp(rd.y * 2.2 + 0.25, 0.0, 1.0);
    var col = mix(w.sky_hor, w.sky_top, smoothstep(0.0, 1.0, sky_t));

    // Heightfield raymarch (38 steps with progressive step growth + bisection refinement).
    var dist = 0.35;
    var prev_dist = dist;
    var prev_diff = 1.0;
    var hit = false;
    for (var i = 0; i < 38; i++) {
        let p = ro + rd * dist;
        let h = canyon_height(p.xz, bass, mid);
        let diff = p.y - h;
        if (diff < 0.0) {
            // Linear root interpolation between last positive and first negative sample for silky-smooth silhouettes.
            let frac = clamp(prev_diff / max(prev_diff - diff, 1e-4), 0.0, 1.0);
            dist = mix(prev_dist, dist, frac);
            hit = true;
            break;
        }
        prev_dist = dist;
        prev_diff = diff;
        dist += max(diff * 0.48, 0.10 + dist * 0.032);
        if (dist > 34.0) {
            break;
        }
    }

    if (hit) {
        let pos = ro + rd * dist;
        let eps = 0.08 + dist * 0.008;
        let h_c = canyon_height(pos.xz, bass, mid);
        let h_x = canyon_height(pos.xz + vec2<f32>(eps, 0.0), bass, mid);
        let h_z = canyon_height(pos.xz + vec2<f32>(0.0, eps), bass, mid);
        let n = normalize(vec3<f32>(h_c - h_x, eps, h_c - h_z));

        // Raking low horizon light for glossy longitudinal ridge highlights (`80s-110s` in RPCS3 capture).
        let light_dir = normalize(vec3<f32>(0.35 * sin(t * 0.08), 0.36, 0.90));
        let view_dir = -rd;
        let ndl = clamp(dot(n, light_dir), 0.0, 1.0);
        let half_v = normalize(light_dir + view_dir);
        let spec = pow(max(dot(n, half_v), 0.0), 26.0) * (0.75 + high * 0.65);
        let rim = pow(1.0 - max(dot(n, view_dir), 0.0), 3.0);

        var surf = mix(w.rock_dark, w.rock_lit, smoothstep(0.0, 0.85, ndl));
        surf += w.spec_col * spec * 0.72;
        surf += w.sky_hor * rim * 0.38 * (1.0 + bass * 0.45);

        // Volumetric canyon valley mist & distance fog.
        let valley_fog = exp(-max(pos.y + 0.35, 0.0) * 1.35) * 0.42;
        let dist_fog = 1.0 - exp(-dist * dist * 0.0032);
        let fog_amount = clamp(dist_fog + valley_fog * (1.0 - dist_fog), 0.0, 1.0);
        col = mix(surf, w.sky_hor, fog_amount);
    }

    col *= 0.58 + u.intensity * 0.58;
    col = hue_shift(col, u.hue);
    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
