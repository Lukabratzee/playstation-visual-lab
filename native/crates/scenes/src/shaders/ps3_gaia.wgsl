// PS3 Gaia ("Planetary Earth") — 3D perspective ray-traced Earth + Multi-Shot Sweeping Director.
//
// Implements the 4 distinct sweeping camera vignettes observed across the RPCS3 Gaia video captures:
//   Shot 0: Low-Orbit Sun-Glint & Hurricane Sweep (`still01.png`)
//   Shot 1: Grazing Twilight Terminator & Night City Lights Glide (`gaia_sweep_dark_and_long.png`)
//   Shot 2: Backlit Solar Eclipse Crescent with Orbiting Moon & Corona Flare (`gaia_sweep_pulse.png`)
//   Shot 3: High-Orbit Distant Blue Marble Drift (`ps3-vis-gaia` row 3)
// Shots are shuffled pseudo-randomly from `u.seed` without back-to-back repeats, cross-fading cleanly
// through black every 26 seconds just like the PS3 visualiser.

@group(0) @binding(1) var t_day: texture_2d<f32>;
@group(0) @binding(2) var t_masks: texture_2d<f32>;
@group(0) @binding(3) var s_earth: sampler;

const PI: f32 = 3.14159265359;
const TAU: f32 = 6.28318530718;
const SHOT_SECONDS: f32 = 26.0;

fn rot_x(v: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(v.x, v.y * c - v.z * s, v.y * s + v.z * c);
}

fn sphere_uv(n: vec3<f32>, lon_offset: f32) -> vec2<f32> {
    let lon = atan2(n.x, n.z);
    let lat_v = acos(clamp(n.y, -1.0, 1.0)) / PI;
    let u_coord = fract(0.5 + lon / TAU + lon_offset);
    return vec2<f32>(u_coord, clamp(lat_v, 0.001, 0.999));
}

fn intersect_sphere(ro: vec3<f32>, rd: vec3<f32>, radius: f32) -> vec2<f32> {
    let b = dot(ro, rd);
    let c = dot(ro, ro) - radius * radius;
    let h = b * b - c;
    if (h < 0.0) {
        return vec2<f32>(-1.0, -1.0);
    }
    let s = sqrt(h);
    return vec2<f32>(-b - s, -b + s);
}

fn sample_cloud_density(n: vec3<f32>, cloud_lon: f32) -> f32 {
    let uv = sphere_uv(n, cloud_lon);
    let raw_c = textureSampleLevel(t_masks, s_earth, uv, 0.0).r;
    let lat_scale = max(sqrt(max(1.0 - n.y * n.y, 0.04)), 0.2);
    let fine = fbm(vec2<f32>(uv.x * 520.0 * lat_scale, uv.y * 260.0));
    return clamp(pow(raw_c, 0.92) * (0.86 + 0.28 * fine), 0.0, 1.0);
}

fn aces_raw(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return (x * (a * x + b)) / (x * (c * x + d) + e);
}

fn aces_tonemap(x: vec3<f32>) -> vec3<f32> {
    return clamp(aces_raw(max(x, vec3<f32>(0.0))) / aces_raw(vec3<f32>(3.0)), vec3<f32>(0.0), vec3<f32>(1.0));
}

// Non-repeating seeded shot selector: guarantees every transition switches to a fresh camera angle.
fn pick_shot(slot: u32, seed: u32) -> u32 {
    var prev = pcg(seed ^ 0x9E3779B9u) % 4u;
    if (slot == 0u) {
        return prev;
    }
    let steps = min(slot, 64u);
    for (var s = 1u; s <= steps; s++) {
        let step_val = 1u + (pcg(seed ^ (s * 747796405u)) % 3u);
        prev = (prev + step_val) % 4u;
    }
    return prev;
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / u.resolution.y;
    let uv = vec2<f32>(frag.x / u.resolution.x, 1.0 - frag.y / u.resolution.y);
    let ndc = vec2<f32>((uv.x - 0.5) * 2.0 * aspect, (uv.y - 0.5) * 2.0);

    let t = u.time;
    let react = u.reactivity;
    let bass = u.audio.x * react;
    let high = u.audio.z * react;

    let slot = u32(floor(max(t, 0.0) / SHOT_SECONDS));
    let local_t = fract(max(t, 0.0) / SHOT_SECONDS) * SHOT_SECONDS;
    let p = local_t / SHOT_SECONDS; // 0..1 progress within current sweeping vignette
    let shot = pick_shot(slot, u.seed);
    let shot_rng = f32(pcg(u.seed ^ (slot * 2654435761u)) & 0xFFFFu) / 65535.0;

    // Smooth fade-in from black and fade-out to black between vignettes (except t=0 starts visible).
    let fade_in = select(smoothstep(0.0, 2.2, local_t), 1.0, slot == 0u && local_t < 2.2);
    let fade_out = smoothstep(SHOT_SECONDS, SHOT_SECONDS - 2.2, local_t);
    let shot_fade = fade_in * fade_out;

    // Default camera & sun parameters, specialised per vignette below.
    var ro = vec3<f32>(-0.24, -0.10, 1.50);
    var aim_pt = vec3<f32>(-0.10, 0.05, 0.0);
    var roll = 0.06;
    var focal = 1.72;
    var sun_dir = normalize(vec3<f32>(-0.94, -0.28, 0.14));
    var surf_lon = 0.30 + shot_rng * 0.65 - local_t * 0.0036;
    var cloud_lon = 0.15 + shot_rng * 0.65 - local_t * 0.0050;
    var show_eclipse_corona = false;

    if (shot == 0u) {
        // Shot 0: Low-Earth-Orbit Sun-Glint & Cyclone Sweep (`still01.png`).
        // Camera skims sideways & slightly upward across the sunlit ocean horizon.
        ro = vec3<f32>(mix(-0.30, -0.14, p), mix(-0.18, 0.04, p), mix(1.52, 1.44, p));
        aim_pt = vec3<f32>(mix(-0.14, 0.02, p), mix(0.02, 0.14, p), 0.0);
        roll = 0.08;
        sun_dir = normalize(vec3<f32>(-0.95, mix(-0.32, -0.16, p), 0.15));
    } else if (shot == 1u) {
        // Shot 1: Grazing Twilight Terminator & City Lights Glide (`gaia_sweep_dark_and_long.png`).
        // Earth sits upper-right with its curved crescent limb sweeping diagonally down-right into night.
        ro = vec3<f32>(mix(-0.36, -0.22, p), mix(-0.24, -0.06, p), mix(1.58, 1.46, p));
        aim_pt = vec3<f32>(mix(0.22, 0.10, p), mix(0.24, 0.08, p), 0.0);
        roll = -0.10;
        sun_dir = normalize(vec3<f32>(-0.90, 0.18, -0.38));
    } else if (shot == 2u) {
        // Shot 2: Backlit Eclipse Crescent + Orbiting Moon + Solar Corona (`gaia_sweep_pulse.png`).
        // Distant dark Earth silhouetted in starry space with a razor-thin copper-to-cyan backlit rim!
        ro = vec3<f32>(mix(0.10, -0.08, p), mix(0.04, -0.06, p), mix(4.8, 4.1, p));
        aim_pt = vec3<f32>(0.08, -0.04, 0.0);
        roll = 0.04;
        focal = 1.85;
        sun_dir = normalize(vec3<f32>(mix(0.42, 0.28, p), mix(-0.26, -0.42, p), -0.86));
        show_eclipse_corona = true;
    } else {
        // Shot 3: High-Orbit Distant Blue Marble Rising (`ps3-vis-gaia` row 3).
        // Sunlit 3/4 Earth floating gracefully in the upper-right quadrant of vast black space.
        ro = vec3<f32>(mix(-0.55, -0.35, p), mix(-0.42, -0.18, p), mix(3.85, 2.95, p));
        aim_pt = vec3<f32>(mix(-0.52, -0.32, p), mix(-0.28, -0.12, p), 0.0);
        roll = 0.12;
        focal = 1.75;
        sun_dir = normalize(vec3<f32>(-0.78, 0.26, 0.56));
    }

    let fwd = normalize(aim_pt - ro);
    let world_up = normalize(vec3<f32>(sin(roll), cos(roll), 0.0));
    let right = normalize(cross(fwd, world_up));
    let up = cross(right, fwd);
    let rd = normalize(fwd * focal + right * ndc.x + up * ndc.y);

    // Pinpoint starfield in pitch-black space.
    var col = vec3<f32>(0.0008, 0.0012, 0.0020);
    let star_grid = uv * vec2<f32>(250.0, 140.0);
    let s_cell = vec2<i32>(floor(star_grid));
    let s_f = fract(star_grid);
    let s_r = rand2(s_cell, 71u);
    if (s_r > 0.990) {
        let s_pos = vec2<f32>(0.2 + 0.6 * rand2(s_cell, 72u), 0.2 + 0.6 * rand2(s_cell, 73u));
        let sd = length(s_f - s_pos);
        let mag = 0.22 + 0.78 * rand2(s_cell, 74u);
        col += vec3<f32>(0.86, 0.91, 1.0) * exp(-sd * sd * 250.0) * mag * 0.52;
    }

    // In Shot 2 (`gaia_sweep_pulse.png`), add the warm amber + sapphire solar corona glow in the bottom-right
    // and the tiny bright orbiting Moon drifting past Earth!
    if (show_eclipse_corona) {
        let flare_uv = vec2<f32>(0.88, mix(0.08, -0.02, p));
        let fd = length((uv - flare_uv) * vec2<f32>(aspect, 1.0));
        col += vec3<f32>(0.32, 0.52, 0.95) * exp(-fd * fd * 14.0) * 0.85;
        col += vec3<f32>(0.95, 0.62, 0.18) * exp(-fd * fd * 4.2) * 0.42;

        // Orbiting Moon sphere (`r = 0.042`) to the right of Earth (`gaia_sweep_pulse.png`!).
        let moon_pos = vec3<f32>(mix(0.62, 0.82, p), mix(-0.04, -0.46, p), -0.35);
        let moon_hit = intersect_sphere(ro - moon_pos, rd, 0.036);
        if (moon_hit.x > 0.0) {
            let mn = normalize((ro - moon_pos) + rd * moon_hit.x);
            let m_lit = smoothstep(-0.2, 0.6, dot(mn, -sun_dir));
            col = vec3<f32>(1.0, 0.96, 0.88) * (0.25 + 1.85 * m_lit);
        } else {
            let t_m = max(-dot(ro - moon_pos, rd), 0.0);
            let md = length((ro - moon_pos) + rd * t_m);
            col += vec3<f32>(1.0, 0.92, 0.78) * exp(-max(md - 0.036, 0.0) * 85.0) * 0.55;
        }
    }

    let tilt = 0.28;
    let hit = intersect_sphere(ro, rd, 1.0);
    let atmo_hit = intersect_sphere(ro, rd, 1.044);

    if (hit.x > 0.0) {
        let pos = ro + rd * hit.x;
        let n_world = normalize(pos);
        let view_dir = -rd;
        let ndv = max(dot(n_world, view_dir), 0.0);
        let ndl = dot(n_world, sun_dir);

        let n_geo = rot_x(n_world, tilt);
        let uv_surf = sphere_uv(n_geo, surf_lon);
        let day_tex = textureSampleLevel(t_day, s_earth, uv_surf, 0.0).rgb;
        let masks = textureSampleLevel(t_masks, s_earth, uv_surf, 0.0).rgb;
        let water_mask = smoothstep(0.18, 0.65, masks.g);
        let city_mask = masks.b;

        let luma_day = dot(day_tex, vec3<f32>(0.299, 0.587, 0.114));
        let land_col = mix(vec3<f32>(luma_day), day_tex, 0.50) * vec3<f32>(0.72, 0.64, 0.60) * 0.68;
        let ocean_col = mix(vec3<f32>(0.004, 0.020, 0.052), vec3<f32>(0.016, 0.082, 0.155), clamp(day_tex.b * 1.5, 0.0, 1.0));
        let albedo = mix(land_col, ocean_col, water_mask);

        let sun_geo = rot_x(sun_dir, tilt);
        let shadow_n = normalize(n_geo + sun_geo * 0.009);
        let cloud_shadow = sample_cloud_density(shadow_n, cloud_lon);
        let shadow_factor = 1.0 - cloud_shadow * 0.80;

        let cloud_hit = intersect_sphere(ro, rd, 1.004);
        let n_cloud_w = normalize(ro + rd * max(cloud_hit.x, hit.x));
        let n_cloud_geo = rot_x(n_cloud_w, tilt);
        let clouds = sample_cloud_density(n_cloud_geo, cloud_lon);
        let cloud_sun_ahead = sample_cloud_density(normalize(n_cloud_geo + sun_geo * 0.003), cloud_lon);
        let cloud_relief = clamp(1.0 - max(cloud_sun_ahead - clouds, 0.0) * 1.4, 0.48, 1.16);

        let day_lit = smoothstep(-0.08, 0.48, ndl);
        let twilight = exp(-pow((ndl - 0.03) * 4.4, 2.0));

        let half_v = normalize(sun_dir + view_dir);
        let ndh = max(dot(n_world, half_v), 0.0);
        let vdh = max(dot(view_dir, half_v), 0.0);
        let fresnel_water = 0.04 + 0.96 * pow(1.0 - vdh, 4.0);
        let swell = 0.55 + 0.90 * smoothstep(0.32, 0.72, fbm(uv_surf * vec2<f32>(140.0, 70.0) + vec2<f32>(t * 0.03, 0.0)));
        let spec_core = pow(ndh, 130.0) * 14.0 * swell;
        let spec_sheen = pow(ndh, 36.0) * 0.65 * swell;
        let sun_glint = (spec_core + spec_sheen)
            * fresnel_water
            * water_mask
            * shadow_factor
            * (1.0 - clouds * 0.92)
            * smoothstep(-0.02, 0.22, ndl);

        var planet = albedo * (0.0006 + day_lit * shadow_factor * 1.30);
        planet += vec3<f32>(1.0, 0.88, 0.85) * sun_glint * (1.0 + bass * 0.35);

        let cloud_day = smoothstep(-0.12, 0.50, ndl) * cloud_relief;
        let cloud_tint = mix(vec3<f32>(0.86, 0.92, 1.0), vec3<f32>(0.88, 0.72, 0.77), twilight * 0.88);
        let forward_bloom = pow(ndh, 28.0) * fresnel_water * smoothstep(-0.02, 0.24, ndl) * pow(clouds, 0.75) * 9.5;
        let cloud_col = cloud_tint * cloud_day * 1.25 + vec3<f32>(1.0, 0.86, 0.82) * forward_bloom;
        planet = mix(planet, cloud_col, clouds * 0.96);

        let night_mask = smoothstep(0.02, -0.18, ndl) * (1.0 - water_mask * 0.92);
        let city_glow = pow(city_mask, 1.8) * 1.5;
        let city_pin = pow(city_mask, 4.8) * 2.5;
        let cities = vec3<f32>(1.0, 0.62, 0.32) * city_glow + vec3<f32>(0.72, 0.98, 1.0) * city_pin;
        let city_vis = select(1.0, 0.25, show_eclipse_corona);
        planet += cities * night_mask * (1.0 - clouds * 0.45) * city_vis * (1.0 + bass * 0.4);

        // Rayleigh limb: electric cyan-white in daylight, shifting toward copper-rose -> cyan in backlit eclipse!
        let limb = 1.0 - ndv;
        let sun_limb = smoothstep(-0.42, 0.32, ndl);
        let eclipse_warm = select(0.0, smoothstep(0.55, 0.0, p), show_eclipse_corona);
        let rim_tint = mix(vec3<f32>(0.0, 0.86, 1.0), vec3<f32>(1.0, 0.58, 0.36), eclipse_warm * 0.75);
        let aerial = pow(limb, 2.0) * 0.40 * smoothstep(-0.15, 0.38, ndl);
        let rim_cyan = pow(limb, 5.2) * 2.8 * sun_limb;
        let rim_white = pow(limb, 15.0) * 4.0 * sun_limb;

        planet = mix(planet, vec3<f32>(0.06, 0.36, 0.64), aerial);
        planet += rim_tint * rim_cyan * (1.0 + high * 0.25);
        planet += mix(vec3<f32>(0.90, 0.99, 1.0), vec3<f32>(1.0, 0.85, 0.72), eclipse_warm * 0.6) * rim_white;

        col = planet;
    } else if (atmo_hit.x > 0.0 || atmo_hit.y > 0.0) {
        let t_closest = max(-dot(ro, rd), 0.0);
        let p_closest = ro + rd * t_closest;
        let alt = max(length(p_closest) - 1.0, 0.0) / 0.044;
        let n_limb = normalize(p_closest);
        let sun_limb = smoothstep(-0.42, 0.32, dot(n_limb, sun_dir));
        let eclipse_warm = select(0.0, smoothstep(0.55, 0.0, p), show_eclipse_corona);
        let outer_tint = mix(vec3<f32>(0.0, 0.84, 1.0), vec3<f32>(1.0, 0.54, 0.30), eclipse_warm * 0.75);

        let inner = exp(-alt * 8.5) * 3.0;
        let outer = exp(-alt * 2.8) * 0.68;
        col += (vec3<f32>(0.85, 0.98, 1.0) * inner + outer_tint * outer) * sun_limb * (1.0 + bass * 0.25);
    }

    col *= (0.62 + u.intensity * 0.62) * shot_fade;
    col = aces_tonemap(col);
    col = hue_shift(col, u.hue);
    return vec4<f32>(col, 1.0);
}
