// PS3 Gaia ("Planetary Earth") — 3D perspective ray-traced Earth using NASA Blue Marble surface,
// dense 2048x1024 MODIS cyclone/marine cloud cover, ocean specular mask, and DMSP city lights.
// Tuned directly against the 1920x1080 RPCS3 Gaia reference stills (`still01`, `still05`, `still09`).

@group(0) @binding(1) var t_day: texture_2d<f32>;
@group(0) @binding(2) var t_masks: texture_2d<f32>;
@group(0) @binding(3) var s_earth: sampler;

const PI: f32 = 3.14159265359;
const TAU: f32 = 6.28318530718;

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
    // Subtle sub-texel wisp sharpening while preserving the real photographic MODIS cloud streets.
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
    // White-point normalised so intense sun-glint & sunlit limb blow out cleanly to pure white (1.0),
    // matching RPCS3 `still01.png` instead of capping at ~0.86 grey.
    return clamp(aces_raw(max(x, vec3<f32>(0.0))) / aces_raw(vec3<f32>(3.0)), vec3<f32>(0.0), vec3<f32>(1.0));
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

    // 96-second orbital choreography modelled directly on RPCS3 Gaia captures:
    // Close-orbit sweep across the Eastern Pacific cyclone & Americas (`still01`, `still05`),
    // gliding across the day/night terminator, then pulling out to a distant sunlit marble and back.
    let cycle = (t / 96.0) * TAU;
    let pull_out = smoothstep(0.58, 0.96, 0.5 - 0.5 * cos(cycle));
    let cam_dist = mix(1.50, 3.25, pull_out);

    // Off-center framing: dark space on the left/bottom-left, curved electric-cyan limb sweeping across,
    // and the right edge plunging across the terminator into darkness.
    let ro = vec3<f32>(-0.24, -0.10, cam_dist);
    let aim_x = mix(-0.12, -0.35, pull_out) + 0.08 * sin(cycle);
    let aim_y = mix(0.06, 0.18, pull_out) - 0.06 * cos(cycle);
    let aim_pt = vec3<f32>(aim_x, aim_y, 0.0);
    let fwd = normalize(aim_pt - ro);
    let world_up = normalize(vec3<f32>(0.06, 1.0, 0.0));
    let right = normalize(cross(fwd, world_up));
    let up = cross(right, fwd);
    let focal = 1.72;
    let rd = normalize(fwd * focal + right * ndc.x + up * ndc.y);

    // Pinpoint starfield in pitch-black space.
    var col = vec3<f32>(0.0008, 0.0012, 0.0020);
    let star_grid = uv * vec2<f32>(240.0, 135.0);
    let s_cell = vec2<i32>(floor(star_grid));
    let s_f = fract(star_grid);
    let s_r = rand2(s_cell, 71u);
    if (s_r > 0.992) {
        let s_pos = vec2<f32>(0.2 + 0.6 * rand2(s_cell, 72u), 0.2 + 0.6 * rand2(s_cell, 73u));
        let sd = length(s_f - s_pos);
        let mag = 0.20 + 0.80 * rand2(s_cell, 74u);
        col += vec3<f32>(0.84, 0.90, 1.0) * exp(-sd * sd * 260.0) * mag * 0.42;
    }

    // Grazing side-to-back sun angle (~85..112 deg from camera):
    // Lights the left/lower-left limb & blazes off the ocean via Schlick Fresnel (`still01.png`),
    // while casting a dramatic twilight terminator so the right side falls into deep night (`still05.png`)!
    let sun_az = -1.42 - 0.36 * sin(cycle * 0.5);
    let sun_el = -0.30 + 0.22 * cos(cycle * 0.5);
    let sun_dir = normalize(vec3<f32>(sin(sun_az), sun_el, cos(sun_az)));

    // Place North-East Pacific cyclone & North/Central America directly in view at start (`still01` / `still09`).
    let tilt = 0.28;
    let surf_lon = 0.31 - t * 0.0034;
    let cloud_lon = 0.16 - t * 0.0046;

    let hit = intersect_sphere(ro, rd, 1.0);
    let atmo_hit = intersect_sphere(ro, rd, 1.042);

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

        // Grade NASA Blue Marble to PS3 Gaia's deep midnight-Prussian ocean & moody sepia-olive land.
        let luma_day = dot(day_tex, vec3<f32>(0.299, 0.587, 0.114));
        let land_col = mix(vec3<f32>(luma_day), day_tex, 0.50) * vec3<f32>(0.72, 0.64, 0.60) * 0.68;
        let ocean_col = mix(vec3<f32>(0.004, 0.020, 0.052), vec3<f32>(0.016, 0.082, 0.155), clamp(day_tex.b * 1.5, 0.0, 1.0));
        let albedo = mix(land_col, ocean_col, water_mask);

        // Cast cloud shadow onto the ocean & land below.
        let sun_geo = rot_x(sun_dir, tilt);
        let shadow_n = normalize(n_geo + sun_geo * 0.009);
        let cloud_shadow = sample_cloud_density(shadow_n, cloud_lon);
        let shadow_factor = 1.0 - cloud_shadow * 0.80;

        // Elevated 3D parallax cloud shell + internal directional cloud relief.
        let cloud_hit = intersect_sphere(ro, rd, 1.004);
        let n_cloud_w = normalize(ro + rd * max(cloud_hit.x, hit.x));
        let n_cloud_geo = rot_x(n_cloud_w, tilt);
        let clouds = sample_cloud_density(n_cloud_geo, cloud_lon);
        let cloud_sun_ahead = sample_cloud_density(normalize(n_cloud_geo + sun_geo * 0.003), cloud_lon);
        let cloud_relief = clamp(1.0 - max(cloud_sun_ahead - clouds, 0.0) * 1.4, 0.48, 1.16);

        let day_lit = smoothstep(-0.08, 0.48, ndl);
        let twilight = exp(-pow((ndl - 0.03) * 4.4, 2.0));

        // Smooth glassy ocean reflection amplified by Schlick Fresnel at grazing angles,
        // naturally carved into dramatic shimmering patches by the dense MODIS clouds & cast shadows!
        let half_v = normalize(sun_dir + view_dir);
        let ndh = max(dot(n_world, half_v), 0.0);
        let vdh = max(dot(view_dir, half_v), 0.0);
        let fresnel_water = 0.04 + 0.96 * pow(1.0 - vdh, 4.0);
        // Smooth ocean swell variation so open-water reflection has organic shimmer rather than a flat disc.
        let swell = 0.55 + 0.90 * smoothstep(0.32, 0.72, fbm(uv_surf * vec2<f32>(140.0, 70.0) + vec2<f32>(t * 0.03, 0.0)));
        let spec_core = pow(ndh, 130.0) * 14.0 * swell;
        let spec_sheen = pow(ndh, 36.0) * 0.65 * swell;
        let sun_glint = (spec_core + spec_sheen)
            * fresnel_water
            * water_mask
            * shadow_factor
            * (1.0 - clouds * 0.92)
            * smoothstep(-0.02, 0.22, ndl);

        var planet = albedo * (0.001 + day_lit * shadow_factor * 1.30);
        planet += vec3<f32>(1.0, 0.88, 0.85) * sun_glint * (1.0 + bass * 0.35);

        // Clouds: dusty rose-lavender along the grazing terminator (`still05.png`),
        // crisp silver-white in daylight, and blazing incandescent HDR bloom ONLY on sunlit cloud banks over the glint!
        let cloud_day = smoothstep(-0.12, 0.50, ndl) * cloud_relief;
        let cloud_tint = mix(vec3<f32>(0.86, 0.92, 1.0), vec3<f32>(0.88, 0.72, 0.77), twilight * 0.88);
        let forward_bloom = pow(ndh, 28.0) * fresnel_water * smoothstep(-0.02, 0.24, ndl) * pow(clouds, 0.75) * 9.5;
        let cloud_col = cloud_tint * cloud_day * 1.25 + vec3<f32>(1.0, 0.86, 0.82) * forward_bloom;
        planet = mix(planet, cloud_col, clouds * 0.96);

        // Night-side city lights (warm golden-amber + cyan-white cores shining out of the dark hemisphere,
        // softly illuminating thin clouds overhead — matches `still09.png`!).
        let night_mask = smoothstep(0.03, -0.16, ndl) * (1.0 - water_mask * 0.92);
        let city_glow = pow(city_mask, 1.8) * 1.6;
        let city_pin = pow(city_mask, 4.8) * 2.6;
        let cities = vec3<f32>(1.0, 0.62, 0.32) * city_glow + vec3<f32>(0.72, 0.98, 1.0) * city_pin;
        planet += cities * night_mask * (1.0 - clouds * 0.45) * (1.0 + bass * 0.4);

        // Rayleigh atmospheric haze & PS3 Gaia's razor-bright electric cyan-to-white sunlit limb
        // (strictly gated by `sun_limb` so the unlit night horizon vanishes into black space!).
        let limb = 1.0 - ndv;
        let sun_limb = smoothstep(-0.18, 0.36, ndl);
        let aerial = pow(limb, 2.0) * 0.42 * sun_limb;
        let rim_cyan = pow(limb, 5.0) * 2.8 * sun_limb;
        let rim_white = pow(limb, 14.0) * 3.8 * sun_limb;

        planet = mix(planet, vec3<f32>(0.06, 0.36, 0.64), aerial);
        planet += vec3<f32>(0.0, 0.86, 1.0) * rim_cyan * (1.0 + high * 0.25);
        planet += vec3<f32>(0.90, 0.99, 1.0) * rim_white;

        col = planet;
    } else if (atmo_hit.x > 0.0 || atmo_hit.y > 0.0) {
        let t_closest = max(-dot(ro, rd), 0.0);
        let p_closest = ro + rd * t_closest;
        let alt = max(length(p_closest) - 1.0, 0.0) / 0.042;
        let n_limb = normalize(p_closest);
        let sun_limb = smoothstep(-0.18, 0.36, dot(n_limb, sun_dir));

        let inner = exp(-alt * 8.5) * 3.0;
        let outer = exp(-alt * 2.8) * 0.68;
        col += (vec3<f32>(0.82, 0.99, 1.0) * inner + vec3<f32>(0.0, 0.84, 1.0) * outer)
            * sun_limb
            * (1.0 + bass * 0.25);
    }

    col *= 0.62 + u.intensity * 0.62;
    col = aces_tonemap(col);
    col = hue_shift(col, u.hue);
    return vec4<f32>(col, 1.0);
}
