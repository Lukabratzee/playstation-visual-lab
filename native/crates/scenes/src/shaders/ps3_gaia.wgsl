// PS3 Gaia — analytic 3D Earth in space with procedural continents, swirling clouds,
// crisp cyan-white atmospheric rim scattering, ocean sun glint, night-side city lights, and orbital camera.

fn sphere_fbm(n: vec3<f32>) -> f32 {
    // Tri-planar blend of 2D fbm on the unit sphere to avoid polar seams.
    let a = fbm(n.xy * 3.2 + vec2<f32>(1.7, 3.1));
    let b = fbm(n.yz * 3.2 + vec2<f32>(5.3, 2.4));
    let c = fbm(n.zx * 3.2 + vec2<f32>(8.1, 4.9));
    let w = abs(n);
    let wn = w / (w.x + w.y + w.z + 1e-4);
    return a * wn.z + b * wn.x + c * wn.y;
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / u.resolution.y;
    let uv = vec2<f32>(frag.x / u.resolution.x, 1.0 - frag.y / u.resolution.y);
    let p = vec2<f32>((uv.x - 0.5) * 2.0 * aspect, (uv.y - 0.5) * 2.0);
    let t = u.time;
    let react = u.reactivity;
    let pulse = u.audio.x * react;

    // Deep space background + subtle starfield.
    var col = vec3<f32>(0.004, 0.006, 0.012);
    let star_grid = uv * vec2<f32>(140.0, 80.0);
    let s_cell = vec2<i32>(floor(star_grid));
    let s_f = fract(star_grid);
    let s_r = rand2(s_cell, 31u);
    if (s_r > 0.986) {
        let s_pos = vec2<f32>(0.2 + 0.6 * rand2(s_cell, 32u), 0.2 + 0.6 * rand2(s_cell, 33u));
        let sd = length(s_f - s_pos);
        let tw = 0.65 + 0.35 * sin(t * (1.0 + s_r * 3.0) + s_r * 40.0);
        col += vec3<f32>(0.85, 0.92, 1.0) * exp(-sd * sd * 180.0) * tw * 0.7;
    }

    // Slow orbital camera choreography (mirrors Gaia's ~30s sweeping arcs).
    let cam_phase = t * 0.14;
    let center = vec2<f32>(0.28 * sin(cam_phase * 0.7), -0.14 * cos(cam_phase * 0.5));
    let radius = 0.76 + 0.14 * sin(cam_phase * 0.42);
    let rel = (p - center) / radius;
    let r2 = dot(rel, rel);

    // Directional sun slowly orbiting.
    let sun_ang = 0.65 + t * 0.05;
    let sun_dir = normalize(vec3<f32>(cos(sun_ang), 0.28, sin(sun_ang) + 0.35));

    // Outer atmospheric halo around the limb.
    let dist_from_edge = sqrt(max(r2, 0.0)) - 1.0;
    if (dist_from_edge > 0.0) {
        let halo_n = normalize(vec3<f32>(rel, 0.0));
        let sun_side = smoothstep(-0.35, 0.85, dot(halo_n, sun_dir));
        let halo = exp(-dist_from_edge * 18.0) * (0.28 + 0.72 * sun_side);
        col += vec3<f32>(0.36, 0.76, 1.0) * halo * (0.85 + pulse * 0.35);
    }

    if (r2 < 1.0) {
        let z = sqrt(1.0 - r2);
        let n = normalize(vec3<f32>(rel.x, rel.y, z));

        // Rotate planet around Y axis.
        let spin = t * 0.075;
        let cs = cos(spin);
        let sn = sin(spin);
        let nr = vec3<f32>(n.x * cs - n.z * sn, n.y, n.x * sn + n.z * cs);

        // Continents vs ocean.
        let land_val = sphere_fbm(nr * 1.15);
        let land_mask = smoothstep(0.49, 0.53, land_val);
        let ocean = mix(vec3<f32>(0.02, 0.09, 0.24), vec3<f32>(0.05, 0.22, 0.42), sphere_fbm(nr * 2.0));
        let land_low = vec3<f32>(0.14, 0.28, 0.14);
        let land_high = vec3<f32>(0.48, 0.42, 0.32);
        let land = mix(land_low, land_high, smoothstep(0.53, 0.76, land_val));
        let polar = smoothstep(0.76, 0.90, abs(nr.y));
        var surface = mix(ocean, land, land_mask);
        surface = mix(surface, vec3<f32>(0.88, 0.92, 0.96), polar);

        // Swirling cloud layer rotating slightly faster than the surface.
        let c_spin = t * 0.095;
        let ccs = cos(c_spin);
        let csn = sin(c_spin);
        let nc = vec3<f32>(n.x * ccs - n.z * csn, n.y, n.x * csn + n.z * ccs);
        let cloud_noise = sphere_fbm(nc * 1.85 + vec3<f32>(0.4, 0.0, 0.7));
        let clouds = smoothstep(0.48, 0.72, cloud_noise);
        surface = mix(surface, vec3<f32>(0.94, 0.96, 0.99), clouds * 0.78);

        // Lighting: diffuse terminator + ocean specular glint.
        let ndl = dot(n, sun_dir);
        let day = smoothstep(-0.12, 0.32, ndl);
        let view_dir = vec3<f32>(0.0, 0.0, 1.0);
        let half_v = normalize(sun_dir + view_dir);
        let spec = pow(max(dot(n, half_v), 0.0), 42.0) * (1.0 - land_mask) * (1.0 - clouds * 0.85) * day;

        // Night-side city lights on land masses.
        let night = smoothstep(0.08, -0.22, ndl);
        let city_n = sphere_fbm(nr * 6.5);
        let cities = smoothstep(0.62, 0.74, city_n) * land_mask * (1.0 - clouds * 0.6) * night;

        // Crisp cyan-white Fresnel atmospheric rim.
        let fresnel = pow(1.0 - max(n.z, 0.0), 3.2);
        let rim = vec3<f32>(0.42, 0.84, 1.0) * fresnel * (0.22 + 0.95 * smoothstep(-0.25, 0.55, ndl));

        col = surface * (0.025 + 0.975 * day)
            + vec3<f32>(0.95, 0.92, 0.85) * spec * 0.65
            + vec3<f32>(1.0, 0.74, 0.36) * cities * (0.9 + pulse * 0.4)
            + rim * (0.95 + u.audio.z * react * 0.35);
    }

    col *= 0.45 + u.intensity * 0.65;
    col = hue_shift(col, u.hue);
    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
