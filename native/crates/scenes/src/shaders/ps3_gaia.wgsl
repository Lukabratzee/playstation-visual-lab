// PS3 Gaia ("Planetary Earth") — 3D perspective ray-traced Earth with all 8 RPCS3 camera angles.
//
// Camera angles matched directly against all 11 RPCS3 Gaia recordings (`all_11_gaia_takes.png`):
//   0 (Auto): Non-repeating seeded PS3 sequence across all 8 angles (26s each, fading through black)
//   1: Earthrise Horizon (Row 2 — rising up from the bottom edge of starry space)
//   2: Pacific Solar Glint Macro (Row 4 — wide centered low-orbit horizon with blazing ocean glint)
//   3: Solar Eclipse & Orbiting Moon (Row 5 — backlit crescent, drifting Moon, golden-sapphire corona)
//   4: Twilight Terminator Glide (Rows 7 & 8 — left-limb close-up, dusty-rose clouds into city lights)
//   5: Upper-Right Crescent (Row 3 — medium-close crescent hanging in upper-right quadrant)
//   6: Lower-Left Setting Limb (Row 6 — sunlit curved limb nestled in bottom-left corner)
//   7: Sahara & Mediterranean Overhead (Row 11 — full-width macro looking down over continents & clouds)
//   8: Distant Blue Marble (Rows 1 & 9 — high-orbit whole Earth floating in upper-right space)

@group(0) @binding(1) var t_day: texture_2d<f32>;
@group(0) @binding(2) var t_masks: texture_2d<f32>;
@group(0) @binding(3) var s_earth: sampler;

const PI: f32 = 3.14159265359;
const TAU: f32 = 6.28318530718;
const SHOT_SECONDS: f32 = 26.0;
const NUM_SHOTS: u32 = 8u;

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

fn sample_day_rgb(uv: vec2<f32>, high_res: bool) -> vec3<f32> {
    if (high_res) {
        return textureSampleLevel(t_day, s_earth, uv, 0.0).rgb;
    }
    // 1:1 pixel audit of lossless 1080p RPCS3 captures (`rpcs3_1to1_crop_mexico.png`) shows:
    // The 3D sphere limb, Rayleigh rim, and specular lighting render natively at full 1080p/window
    // resolution, while the flash-ROM continent albedo texture has a 2048x1024 bilinear footprint.
    let d = vec2<f32>(1.0 / 4096.0, 1.0 / 2048.0) * 0.85;
    return 0.25 * (
        textureSampleLevel(t_day, s_earth, vec2<f32>(fract(uv.x - d.x), clamp(uv.y - d.y, 0.001, 0.999)), 0.0).rgb +
        textureSampleLevel(t_day, s_earth, vec2<f32>(fract(uv.x + d.x), clamp(uv.y - d.y, 0.001, 0.999)), 0.0).rgb +
        textureSampleLevel(t_day, s_earth, vec2<f32>(fract(uv.x - d.x), clamp(uv.y + d.y, 0.001, 0.999)), 0.0).rgb +
        textureSampleLevel(t_day, s_earth, vec2<f32>(fract(uv.x + d.x), clamp(uv.y + d.y, 0.001, 0.999)), 0.0).rgb
    );
}

fn sample_cloud_density(n: vec3<f32>, cloud_lon: f32, high_res: bool) -> f32 {
    let uv = sphere_uv(n, cloud_lon);
    let lat_scale = max(sqrt(max(1.0 - n.y * n.y, 0.04)), 0.2);

    // Subtle procedural curl micro-warp (~3.5 texels) breaks up any 8x8 JPEG macroblocks in dark
    // satellite cloud margins while adding crisp organic cyclone filaments at close range!
    let p_base = vec2<f32>(uv.x * 640.0 * lat_scale, uv.y * 320.0);
    let f1 = fbm(p_base);
    let f2 = noise2(p_base * 2.9 + vec2<f32>(f1 * 2.1, -f1 * 1.7));
    let uv_warped = vec2<f32>(
        fract(uv.x + (f1 - 0.5) * 0.0011 / lat_scale),
        clamp(uv.y + (f2 - 0.5) * 0.0011, 0.001, 0.999),
    );
    let raw_c = smoothstep(0.05, 0.96, textureSampleLevel(t_masks, s_earth, uv_warped, 0.0).r);

    if (!high_res) {
        // PS3 Classic (`dark-and-long_acc1_still05.png` & `75bpm_pulse_still05.png`):
        // Fine directional stratocumulus "mackerel-sky" wavelets + cleaner dark-ocean transparency.
        let mackerel = noise2(p_base * vec2<f32>(1.4, 2.8) + vec2<f32>(f1 * 2.6, -f2 * 1.9));
        let wispy = 0.72 + 0.32 * f1 + 0.24 * mackerel;
        return clamp(pow(raw_c, 1.18) * wispy, 0.0, 1.0);
    }

    // High-Res (4K): full 4096x2048 8K-sourced MODIS cloud map + 3-octave cellular cloud streets.
    let micro = 0.78 + 0.30 * f1 + 0.18 * f2;
    return clamp(pow(raw_c, 1.02) * micro, 0.0, 1.0);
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

fn pick_shot(slot: u32, seed: u32) -> u32 {
    var prev = pcg(seed ^ 0x9E3779B9u) % NUM_SHOTS;
    if (slot == 0u) {
        return prev;
    }
    let steps = min(slot, 64u);
    for (var s = 1u; s <= steps; s++) {
        let step_val = 1u + (pcg(seed ^ (s * 747796405u)) % (NUM_SHOTS - 1u));
        prev = (prev + step_val) % NUM_SHOTS;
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

    // `gaia_camera` unpacked from bits 8..15 of `u.flags`: 0 = Auto, 1..=8 = manual locked angle.
    let manual_cam = (u.flags >> 8u) & 0xFFu;
    var shot: u32 = 0u;
    var p: f32 = 0.5;
    var shot_fade: f32 = 1.0;
    var lon_spin_t: f32 = t;
    var shot_rng: f32 = 0.0;

    if (manual_cam >= 1u && manual_cam <= NUM_SHOTS) {
        shot = manual_cam - 1u;
        // Smooth, gentle continuous drift back-and-forth without ever fading to black!
        p = 0.5 - 0.5 * cos(t * 0.075);
        shot_fade = 1.0;
        lon_spin_t = t;
    } else {
        let slot = u32(floor(max(t, 0.0) / SHOT_SECONDS));
        let local_t = fract(max(t, 0.0) / SHOT_SECONDS) * SHOT_SECONDS;
        p = local_t / SHOT_SECONDS;
        shot = pick_shot(slot, u.seed);
        shot_rng = f32(pcg(u.seed ^ (slot * 2654435761u)) & 0xFFFFu) / 65535.0;
        let fade_in = select(smoothstep(0.0, 2.2, local_t), 1.0, slot == 0u && local_t < 2.2);
        let fade_out = smoothstep(SHOT_SECONDS, SHOT_SECONDS - 2.2, local_t);
        shot_fade = fade_in * fade_out;
        lon_spin_t = local_t;
    }

    var ro = vec3<f32>(0.0, 0.0, 1.65);
    var aim_pt = vec3<f32>(0.0, 0.0, 0.0);
    var roll = 0.0;
    var focal = 1.72;
    var sun_dir = normalize(vec3<f32>(-0.92, -0.25, 0.20));
    var surf_lon = 0.28 + shot_rng * 0.65 - lon_spin_t * 0.0038;
    var cloud_lon = 0.14 + shot_rng * 0.65 - lon_spin_t * 0.0052;
    var show_eclipse_corona = false;

    if (shot == 0u) {
        // Angle 1: Earthrise Horizon (Row 2 of `all_11_gaia_takes.png`)
        // Glowing northern crescent rising up from the bottom edge of pitch-black space!
        ro = vec3<f32>(0.02, mix(0.62, 0.28, p), mix(1.92, 1.64, p));
        aim_pt = vec3<f32>(0.0, mix(0.92, 0.42, p), 0.0);
        roll = 0.02;
        sun_dir = normalize(vec3<f32>(0.18, mix(-0.85, -0.45, p), 0.35));
    } else if (shot == 1u) {
        // Angle 2: Pacific Solar Glint Macro (Row 4 / `silence_still01.png` — wide centered close-up with blazing lower-center glint!)
        surf_lon = 0.04 - lon_spin_t * 0.0038; // Open Pacific / Central America right limb (`silence_still01.png`)!
        ro = vec3<f32>(mix(-0.04, 0.05, p), mix(0.10, 0.18, p), mix(1.36, 1.30, p));
        aim_pt = vec3<f32>(0.0, mix(0.16, 0.22, p), 0.0);
        roll = -0.03;
        focal = 1.62;
        sun_dir = normalize(vec3<f32>(mix(-0.22, -0.36, p), -0.34, 0.88));
    } else if (shot == 2u) {
        // Angle 3: Backlit Solar Eclipse Crescent + Orbiting Moon + Corona (Row 5)
        ro = vec3<f32>(mix(0.10, -0.08, p), mix(0.04, -0.06, p), mix(4.7, 4.0, p));
        aim_pt = vec3<f32>(0.08, -0.04, 0.0);
        roll = 0.04;
        focal = 1.85;
        sun_dir = normalize(vec3<f32>(mix(0.44, 0.26, p), mix(-0.24, -0.44, p), -0.86));
        show_eclipse_corona = true;
    } else if (shot == 3u) {
        // Angle 4: Grazing Twilight Terminator Glide (`silence_still09.png` & Rows 7-8 — curved left limb, dusk cities & storm flashes!)
        surf_lon = 0.76 - lon_spin_t * 0.0034; // Americas / Mexico / Gulf twilight (`silence_still09.png`)!
        ro = vec3<f32>(mix(-0.34, -0.22, p), mix(-0.14, -0.02, p), mix(1.56, 1.46, p));
        aim_pt = vec3<f32>(mix(0.24, 0.12, p), mix(0.16, 0.06, p), 0.0);
        roll = -0.10;
        sun_dir = normalize(vec3<f32>(-0.92, 0.12, 0.10));
    } else if (shot == 4u) {
        // Angle 5: Upper-Right Crescent Terminator (Row 3 — medium-close crescent in upper-right corner!)
        ro = vec3<f32>(mix(-0.42, -0.32, p), mix(-0.36, -0.24, p), mix(2.15, 1.95, p));
        aim_pt = vec3<f32>(-0.48, -0.32, 0.0);
        roll = 0.14;
        focal = 1.72;
        sun_dir = normalize(vec3<f32>(0.86, -0.32, 0.38));
    } else if (shot == 5u) {
        // Angle 6: Lower-Left Setting Limb (Row 6 — sunlit planet nestled in bottom-left quadrant!)
        ro = vec3<f32>(mix(0.52, 0.62, p), mix(0.42, 0.54, p), mix(2.25, 2.55, p));
        aim_pt = vec3<f32>(0.68, 0.46, 0.0);
        roll = -0.12;
        focal = 1.78;
        sun_dir = normalize(vec3<f32>(0.68, 0.42, 0.58));
    } else if (shot == 6u) {
        // Angle 7: Sahara & Mediterranean Overhead Macro (Row 11 — full-width sunlit continent & cloud vista!)
        surf_lon = 0.52 - lon_spin_t * 0.0034; // Prime meridian / Sahara / Europe centered!
        ro = vec3<f32>(0.0, mix(0.28, 0.16, p), mix(1.56, 1.50, p));
        aim_pt = vec3<f32>(0.0, mix(0.32, 0.22, p), 0.0);
        roll = 0.04;
        focal = 1.58;
        sun_dir = normalize(vec3<f32>(-0.22, 0.48, 0.85));
    } else {
        // Angle 8: High-Orbit Distant Blue Marble (Rows 1 & 9 — whole sunlit marble in upper-right space!)
        ro = vec3<f32>(mix(-0.62, -0.48, p), mix(-0.38, -0.26, p), mix(4.25, 3.65, p));
        aim_pt = vec3<f32>(mix(-0.78, -0.62, p), mix(-0.44, -0.34, p), 0.0);
        roll = 0.08;
        focal = 1.80;
        sun_dir = normalize(vec3<f32>(-0.55, 0.34, 0.76));
    }

    let fwd = normalize(aim_pt - ro);
    let world_up = normalize(vec3<f32>(sin(roll), cos(roll), 0.0));
    let right = normalize(cross(fwd, world_up));
    let up = cross(right, fwd);
    let rd = normalize(fwd * focal + right * ndc.x + up * ndc.y);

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

    if (show_eclipse_corona) {
        let flare_uv = vec2<f32>(0.88, mix(0.08, -0.02, p));
        let fd = length((uv - flare_uv) * vec2<f32>(aspect, 1.0));
        col += vec3<f32>(0.32, 0.52, 0.95) * exp(-fd * fd * 14.0) * 0.85;
        col += vec3<f32>(0.95, 0.62, 0.18) * exp(-fd * fd * 4.2) * 0.42;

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

    let high_res = (u.flags & 4u) != 0u;
    // 1:1 pixel audit (`rpcs3_1to1_crop_clouds.png`): PS3 outer atmospheric shell is razor-tight (~4 px at 1080p = 1.011R).
    let atmo_radius = select(1.0115, 1.024, high_res);
    let tilt = 0.28;
    let hit = intersect_sphere(ro, rd, 1.0);
    let atmo_hit = intersect_sphere(ro, rd, atmo_radius);

    if (hit.x > 0.0) {
        let pos = ro + rd * hit.x;
        let n_world = normalize(pos);
        let view_dir = -rd;
        let ndv = max(dot(n_world, view_dir), 0.0);
        let ndl = dot(n_world, sun_dir);

        let n_geo = rot_x(n_world, tilt);
        let uv_surf = sphere_uv(n_geo, surf_lon);
        let day_tex = sample_day_rgb(uv_surf, high_res);
        let masks = textureSampleLevel(t_masks, s_earth, uv_surf, 0.0).rgb;
        let water_mask = smoothstep(0.18, 0.65, masks.g);
        let city_mask = masks.b;

        let sun_geo = rot_x(sun_dir, tilt);
        // Strong embossed tangent-space mountain relief (`rpcs3_1to1_crop_mexico.png` Sierra Madre ridges)!
        var topo_bump = 1.0;
        if (water_mask < 0.5) {
            let bump_step = select(0.0016, 0.0010, high_res);
            let uv_sun = sphere_uv(normalize(n_geo + sun_geo * bump_step), surf_lon);
            let l0 = dot(day_tex, vec3<f32>(0.333));
            let l1 = dot(sample_day_rgb(uv_sun, high_res), vec3<f32>(0.333));
            let bump_strength = select(2.65, 2.05, high_res);
            topo_bump = clamp(1.0 + (l0 - l1) * bump_strength, 0.62, 1.45);
        }

        let luma_day = dot(day_tex, vec3<f32>(0.299, 0.587, 0.114));
        var land_col = vec3<f32>(0.0);
        var ocean_col = vec3<f32>(0.0);
        if (!high_res) {
            // PS3 Classic RSX Grading (`75bpm_pulse_still05.png`, `rpcs3_1to1_crop_mexico.png`):
            // Dusty bronze-taupe / muted olive continents + deep dark petrol-teal / slate ocean.
            land_col = mix(vec3<f32>(luma_day), day_tex, 0.32) * vec3<f32>(0.78, 0.62, 0.56) * 0.68 * topo_bump;
            ocean_col = mix(
                vec3<f32>(0.003, 0.018, 0.036),
                vec3<f32>(0.018, 0.095, 0.142),
                clamp(day_tex.b * 1.45, 0.0, 1.0),
            );
        } else {
            // High-Res (4K) True-Colour NASA Blue Marble: vibrant natural emerald/ochre land & deep sapphire ocean.
            land_col = mix(vec3<f32>(luma_day), day_tex, 0.85) * vec3<f32>(0.92, 0.90, 0.86) * 0.84 * topo_bump;
            ocean_col = mix(
                vec3<f32>(0.004, 0.026, 0.072),
                vec3<f32>(0.020, 0.105, 0.220),
                clamp(day_tex.b * 1.55, 0.0, 1.0),
            );
        }
        let albedo = mix(land_col, ocean_col, water_mask);

        let shadow_n = normalize(n_geo + sun_geo * 0.0085);
        let cloud_shadow = sample_cloud_density(shadow_n, cloud_lon, high_res);
        let shadow_factor = 1.0 - cloud_shadow * 0.82;

        let cloud_hit = intersect_sphere(ro, rd, 1.0035);
        let n_cloud_w = normalize(ro + rd * max(cloud_hit.x, hit.x));
        let n_cloud_geo = rot_x(n_cloud_w, tilt);
        let clouds = sample_cloud_density(n_cloud_geo, cloud_lon, high_res);
        // 1:1 pixel audit (`rpcs3_1to1_crop_clouds.png`): PS3 lights clouds with strong 3D bump-normal embossing
        // so every stratocumulus cloudlet has a warm rose sunlit crest and a dark slate-blue shadowed flank!
        let cloud_step = select(0.0019, 0.0022, high_res);
        let cloud_sun_ahead = sample_cloud_density(normalize(n_cloud_geo + sun_geo * cloud_step), cloud_lon, high_res);
        let cloud_sun_behind = sample_cloud_density(normalize(n_cloud_geo - sun_geo * cloud_step), cloud_lon, high_res);
        let cloud_slope = cloud_sun_behind - cloud_sun_ahead;
        let emboss_gain = select(2.35, 1.35, high_res);
        let cloud_relief = clamp(1.0 + cloud_slope * emboss_gain, 0.32, 1.48);

        let day_lit = smoothstep(-0.08, 0.48, ndl);
        let twilight = exp(-pow((ndl - 0.04) * 4.2, 2.0));

        let half_v = normalize(sun_dir + view_dir);
        let ndh = max(dot(n_world, half_v), 0.0);
        let vdh = max(dot(view_dir, half_v), 0.0);
        let fresnel_water = 0.08 + 0.92 * pow(1.0 - vdh, 3.6);
        let swell = 0.55 + 0.90 * smoothstep(0.32, 0.72, fbm(uv_surf * vec2<f32>(150.0, 75.0) + vec2<f32>(t * 0.03, 0.0)));
        let spec_core = pow(ndh, select(90.0, 120.0, high_res)) * select(24.0, 14.0, high_res) * swell;
        // 1:1 pixel audit (`rpcs3_1to1_crop_mexico.png`): broad, silky warm rose-mauve grazing ocean sheen on PS3!
        let spec_sheen = pow(ndh, select(14.0, 30.0, high_res)) * select(1.45, 0.70, high_res) * mix(0.65, 1.0, swell);
        let sun_glint = (spec_core + spec_sheen)
            * fresnel_water
            * water_mask
            * shadow_factor
            * (1.0 - clouds * 0.88)
            * smoothstep(-0.04, 0.22, ndl);

        var planet = albedo * (0.0004 + day_lit * shadow_factor * 1.32);
        let glint_tint = select(vec3<f32>(0.96, 0.74, 0.80), vec3<f32>(1.0, 0.95, 0.90), high_res);
        planet += glint_tint * sun_glint * (1.0 + bass * 0.35);

        let cloud_day = smoothstep(-0.10, 0.50, ndl) * cloud_relief;
        var cloud_tint = vec3<f32>(1.0);
        if (!high_res) {
            // PS3 Classic signature warm pinkish-ivory / dusty-rose clouds (`rpcs3_1to1_crop_clouds.png`)!
            cloud_tint = mix(vec3<f32>(0.88, 0.78, 0.83), vec3<f32>(0.78, 0.54, 0.62), twilight * 0.88);
        } else {
            // High-Res (4K) crisp pure-white clouds warming to golden-coral at sunset.
            cloud_tint = mix(vec3<f32>(0.96, 0.98, 1.00), vec3<f32>(0.98, 0.76, 0.66), twilight * 0.82);
        }

        let forward_bloom = pow(ndh, 24.0) * fresnel_water * smoothstep(-0.02, 0.24, ndl) * pow(clouds, 0.75) * 11.5;
        let classic_cyan_edge = select(
            pow(ndh, 48.0) * smoothstep(0.20, 0.55, clouds) * smoothstep(0.92, 0.45, clouds) * 6.5,
            0.0,
            high_res,
        );
        let cloud_col = cloud_tint * cloud_day * select(1.16, 1.26, high_res)
            + glint_tint * forward_bloom
            + vec3<f32>(0.22, 0.94, 1.0) * classic_cyan_edge;
        planet = mix(planet, cloud_col, clouds * 0.96);

        if (!high_res) {
            // 1:1 pixel audit (`rpcs3_1to1_crop_mexico.png` & `silence_still09.png`):
            // Real PS3 Gaia has NO night-side city lights (night hemisphere is pure pitch black!).
            // Instead, dense cloud tops & mountain peaks in the grazing sunset/glint zone trigger
            // Sony's RSX HDR threshold bloom: scorching coral-white core + soft cyan-teal outer spill!
            let grazing_zone = smoothstep(-0.04, 0.12, ndl) * smoothstep(0.46, 0.14, ndl) * (0.45 + 0.55 * fresnel_water);
            let peak_trigger = smoothstep(0.56, 0.84, clouds * cloud_relief) * grazing_zone;
            let mountain_peak = (1.0 - water_mask) * smoothstep(1.18, 1.42, topo_bump) * grazing_zone * 0.65;
            let rsx_hdr = peak_trigger + mountain_peak;
            planet += vec3<f32>(1.0, 0.62, 0.58) * pow(rsx_hdr, 1.6) * 4.2;
            planet += vec3<f32>(0.22, 0.88, 0.96) * smoothstep(0.12, 0.65, rsx_hdr) * 0.55;
        } else {
            // High-Res (4K) Modern Edition: NOAA DMSP golden night-side city lights across dark continents!
            let night_mask = smoothstep(0.06, -0.14, ndl) * (1.0 - water_mask * 0.92);
            let city_glow = pow(city_mask, 1.70) * 1.65;
            let city_pin = pow(city_mask, 4.4) * 2.8;
            let cities = vec3<f32>(1.0, 0.56, 0.28) * city_glow + vec3<f32>(0.80, 0.98, 1.0) * city_pin;
            let city_vis = select(1.0, 0.25, show_eclipse_corona);
            planet += cities * night_mask * (1.0 - clouds * 0.40) * city_vis * (1.0 + bass * 0.4);
        }

        let limb = 1.0 - ndv;
        let sun_limb = smoothstep(-0.28, 0.34, ndl);
        let horn_sunset = exp(-pow((ndl + 0.05) * 7.5, 2.0)) * pow(limb, 5.0);
        let eclipse_warm = select(0.0, smoothstep(0.55, 0.0, p), show_eclipse_corona);
        let base_rim_col = select(vec3<f32>(0.22, 0.88, 1.0), vec3<f32>(0.12, 0.78, 1.0), high_res);
        let rim_tint = mix(base_rim_col, vec3<f32>(1.0, 0.48, 0.24), clamp(eclipse_warm * 0.75 + horn_sunset * 0.85, 0.0, 1.0));

        // 1:1 pixel audit (`rpcs3_1to1_crop_clouds.png`): smooth slate-cyan Rayleigh inner haze
        // transitioning cleanly into a razor-tight 2-px icy-white limb!
        let glint_boost = select(1.0 + 1.35 * pow(max(dot(view_dir, -sun_dir), 0.0), 2.0) + 0.75 * pow(ndh, 8.0), 1.0, high_res);
        let aerial = pow(limb, select(1.85, 2.4, high_res)) * select(0.42, 0.34, high_res) * smoothstep(-0.12, 0.38, ndl);
        let rim_cyan = pow(limb, select(8.5, 6.2, high_res)) * select(1.75, 1.85, high_res) * sun_limb * glint_boost;
        let rim_white = pow(limb, select(24.0, 16.0, high_res)) * select(2.9, 2.4, high_res) * sun_limb * glint_boost;

        let aerial_col = select(vec3<f32>(0.12, 0.40, 0.56), vec3<f32>(0.07, 0.36, 0.66), high_res);
        planet = mix(planet, aerial_col, aerial);
        planet += rim_tint * rim_cyan * (1.0 + high * 0.25);
        planet += mix(vec3<f32>(0.92, 0.99, 1.0), vec3<f32>(1.0, 0.72, 0.48), clamp(eclipse_warm * 0.6 + horn_sunset, 0.0, 1.0)) * rim_white;

        col = planet;
    } else if (atmo_hit.x > 0.0 || atmo_hit.y > 0.0) {
        let t_closest = max(-dot(ro, rd), 0.0);
        let p_closest = ro + rd * t_closest;
        let shell_w = atmo_radius - 1.0;
        let alt = max(length(p_closest) - 1.0, 0.0) / shell_w;
        let n_limb = normalize(p_closest);
        let ndl_limb = dot(n_limb, sun_dir);
        let sun_limb = smoothstep(-0.28, 0.34, ndl_limb);
        let horn_sunset = exp(-pow((ndl_limb + 0.05) * 7.5, 2.0));
        let eclipse_warm = select(0.0, smoothstep(0.55, 0.0, p), show_eclipse_corona);
        let outer_tint = mix(
            vec3<f32>(0.08, 0.86, 1.0),
            vec3<f32>(1.0, 0.44, 0.20),
            clamp(eclipse_warm * 0.75 + horn_sunset * 0.90, 0.0, 1.0),
        );

        let inner = exp(-alt * 10.5) * select(2.3, 2.0, high_res);
        let outer = exp(-alt * 4.0) * select(0.45, 0.48, high_res);
        col += (mix(vec3<f32>(0.88, 0.99, 1.0), vec3<f32>(1.0, 0.68, 0.42), horn_sunset * 0.85) * inner + outer_tint * outer)
            * sun_limb
            * (1.0 + bass * 0.25);
    }

    col *= (0.62 + u.intensity * 0.62) * shot_fade;
    col = aces_tonemap(col);
    if (has_custom_theme()) {
        let luma = dot(col, vec3<f32>(0.299, 0.587, 0.114));
        let tinted = mix(u.palette_bot.rgb * luma * 1.4, u.palette_acc.rgb * (0.35 + luma * 0.95), clamp(luma, 0.0, 1.0));
        col = mix(col, tinted, 0.48);
    }
    col = hue_shift(col, u.hue);
    return vec4<f32>(col, 1.0);
}
