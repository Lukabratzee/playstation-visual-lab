// PS3 Gaia ("Planetary Earth") — 3D perspective ray-traced Earth matched directly to our
// continuous 330-second RPCS3 timeline capture (`gaia_sheet_p1..p3.png`, `gaia_1080p_t12..t326.png`)
// and all 11 Session 2 takes (`all_11_gaia_takes.png`).
//
// Sweeping ~64-second PS3 animation cycles:
//   0 (Auto): Full non-repeating seeded tour across all 8 PS3 sequences (~64s each, smooth 3s fades)
//   1: Orbital Phase Eclipse (`p1` 0..58s — full daylight globe -> gibbous -> half -> thin cyan/gold crescent)
//   2: Blazing Glint Fly-By (`p1` 60s..`p2` 132s — enters from left, zooms full-height with solar glint, exits right)
//   3: Diamond-Ring Sunrise (`p3` 237..318s & `t290` — white-sapphire Sun rising over copper-gold-white horizon arc)
//   4: Low-Orbit Cyclone Dawn (`p2` 135s..`p3` 231s & `t195` — close lower-right limb rolling from twilight into sunrise)
//   5: Earthrise Horizon (`all_11` Row 2 — glowing northern crescent rising from below bottom edge of starry space)
//   6: Lunar Eclipse & Corona (`all_11` Row 5 — backlit crescent Earth, orbiting Moon & golden-sapphire corona wash)
//   7: Close Pacific Glint Pass (`all_11` Rows 4 & 11 — low-altitude macro sweep over ocean sun glint & embossed ridges)
//   8: Twilight Space Approach (`t326` & `all_11` Row 6 — centered half-lit globe with amber cloud glint descending left)

@group(0) @binding(1) var t_day: texture_2d<f32>;
@group(0) @binding(2) var t_masks: texture_2d<f32>;
@group(0) @binding(3) var s_earth: sampler;

const PI: f32 = 3.14159265359;
const TAU: f32 = 6.28318530718;
const SHOT_SECONDS: f32 = 64.0;
const MANUAL_LOOP_SECONDS: f32 = 56.0;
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
    // Two diagonal taps (bilinearly filtered) give the same gentle PS3 softness at half the texture bandwidth.
    let d = vec2<f32>(1.0 / 4096.0, 1.0 / 2048.0) * 0.75;
    return 0.5 * (
        textureSampleLevel(t_day, s_earth, vec2<f32>(fract(uv.x - d.x), clamp(uv.y - d.y, 0.001, 0.999)), 0.0).rgb +
        textureSampleLevel(t_day, s_earth, vec2<f32>(fract(uv.x + d.x), clamp(uv.y + d.y, 0.001, 0.999)), 0.0).rgb
    );
}

// Lightweight 2-octave fbm for high-frequency cloud wisps (octaves 3-4 are sub-pixel on 720p/1080p).
fn fbm2(p: vec2<f32>) -> f32 {
    return 0.667 * noise2(p) + 0.333 * noise2(p * 2.05 + vec2<f32>(13.1, 7.7));
}

fn sample_cloud_fast(uv: vec2<f32>, lat_scale: f32, high_res: bool) -> vec2<f32> {
    let p_base = vec2<f32>(uv.x * 640.0 * lat_scale, uv.y * 320.0);
    let f1 = fbm2(p_base);
    let f2 = noise2(p_base * 2.9 + vec2<f32>(f1 * 2.1, -f1 * 1.7));
    let uv_warped = vec2<f32>(
        fract(uv.x + (f1 - 0.5) * 0.0011 / lat_scale),
        clamp(uv.y + (f2 - 0.5) * 0.0011, 0.001, 0.999),
    );
    let raw_c = smoothstep(0.05, 0.96, textureSampleLevel(t_masks, s_earth, uv_warped, 0.0).r);

    var density = 0.0;
    if (!high_res) {
        let wispy = 0.76 + 0.32 * f1 + 0.20 * f2;
        density = clamp(pow(raw_c, 1.15) * wispy, 0.0, 1.0);
    } else {
        let micro = 0.78 + 0.30 * f1 + 0.18 * f2;
        density = clamp(pow(raw_c, 1.02) * micro, 0.0, 1.0);
    }
    return vec2<f32>(density, raw_c);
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

// Visits all 8 PS3 animation sequences in a complete non-repeating tour (`gcd(odd_step, 8) == 1`).
fn pick_shot(slot: u32, seed: u32) -> u32 {
    let tour = slot / NUM_SHOTS;
    let idx = slot % NUM_SHOTS;
    let h = pcg(seed ^ (tour * 0x9E3779B9u + 0x505333u));
    let start = h % NUM_SHOTS;
    let odd_step = 1u + 2u * ((h >> 5u) & 3u); // {1, 3, 5, 7} are all coprime to 8
    return (start + idx * odd_step) % NUM_SHOTS;
}

fn smooth01(x: f32) -> f32 {
    let c = clamp(x, 0.0, 1.0);
    return c * c * (3.0 - 2.0 * c);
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

    // `gaia_camera` unpacked from bits 8..15 of `u.flags`: 0 = Auto, 1..=8 = manual sequence.
    let manual_cam = (u.flags >> 8u) & 0xFFu;
    var shot: u32 = 0u;
    var p: f32 = 0.35;
    var shot_fade: f32 = 1.0;
    var lon_spin_t: f32 = t;
    var shot_rng: f32 = 0.0;

    if (manual_cam >= 1u && manual_cam <= NUM_SHOTS) {
        shot = manual_cam - 1u;
        // Start right at `p = 0.28` (iconic mid-sweep hero view) and play the full continuous
        // 56-second PS3 orbital sweep, cross-fading smoothly across the `0.97..0.03` loop seam.
        let raw_loop = fract(0.28 + max(t, 0.0) / MANUAL_LOOP_SECONDS);
        p = raw_loop;
        shot_fade = smoothstep(0.0, 0.035, raw_loop) * smoothstep(1.0, 0.965, raw_loop);
        lon_spin_t = t;
    } else {
        let slot = u32(floor(max(t, 0.0) / SHOT_SECONDS));
        let local_t = fract(max(t, 0.0) / SHOT_SECONDS) * SHOT_SECONDS;
        p = local_t / SHOT_SECONDS;
        shot = pick_shot(slot, u.seed);
        shot_rng = f32(pcg(u.seed ^ (slot * 2654435761u)) & 0xFFFFu) / 65535.0;
        let fade_in = select(smoothstep(0.0, 3.0, local_t), smoothstep(0.0, 1.4, local_t), slot == 0u);
        let fade_out = smoothstep(SHOT_SECONDS, SHOT_SECONDS - 3.0, local_t);
        shot_fade = fade_in * fade_out;
        lon_spin_t = local_t;
    }

    let sp = smooth01(p);
    var ro = vec3<f32>(0.0, 0.0, 2.2);
    var aim_pt = vec3<f32>(0.0, 0.0, 0.0);
    var roll = 0.0;
    var focal = 1.72;
    var sun_dir = normalize(vec3<f32>(0.3, 0.2, 0.9));
    var surf_lon = 0.28 + shot_rng * 0.55 - lon_spin_t * 0.0028;
    var cloud_lon = 0.14 + shot_rng * 0.55 - lon_spin_t * 0.0039;
    var is_diamond_sunrise = false;
    var is_lunar_corona = false;

    if (shot == 0u) {
        // Sequence 1: Orbital Phase Eclipse (`gaia_sheet_p1.png` 0s..58s)
        // Medium-distant whole Earth in right half of space while the Sun sweeps 160° around
        // from full daylight Blue Marble -> Gibbous -> Half -> Thin Cyan/Gold Backlit Crescent!
        surf_lon = 0.72 - lon_spin_t * 0.0026; // Americas & Atlantic cloud swirls (`gaia_1080p_t12.png`)
        cloud_lon = 0.68 - lon_spin_t * 0.0036;
        ro = vec3<f32>(mix(-0.62, -1.05, sp), mix(0.02, -0.04, sp), mix(3.85, 3.65, sp));
        aim_pt = vec3<f32>(mix(-0.88, -1.36, sp), mix(0.02, -0.05, sp), 0.0);
        roll = 0.04;
        focal = 1.78;
        let sun_az = mix(0.18, 2.76, pow(p, 1.08));
        sun_dir = normalize(vec3<f32>(sin(sun_az), mix(0.10, 0.24, sp), cos(sun_az)));
    } else if (shot == 1u) {
        // Sequence 2: Blazing Glint Fly-By (`gaia_sheet_p1.png` 60s -> `p2` 132s & `gaia_1080p_t96.png`)
        // Enters from off-screen LEFT as half-lit Earth, flies across the full screen while zooming
        // to full-height solar glint (`t96` over SE Asia & Australia), and exits off the RIGHT edge!
        surf_lon = 0.34 - lon_spin_t * 0.0030; // Western Pacific / SE Asia / Australia (`gaia_1080p_t96.png`)
        cloud_lon = 0.30 - lon_spin_t * 0.0042;
        let bell = sin(p * PI);
        let cam_z = mix(3.45, 2.08, pow(bell, 0.75));
        let offset_x = mix(2.25, -2.15, p);
        ro = vec3<f32>(offset_x * 0.42, mix(0.04, -0.02, p), cam_z);
        aim_pt = vec3<f32>(offset_x, mix(0.02, -0.03, p), 0.0);
        roll = -0.03;
        focal = 1.74;
        let sun_az = mix(1.42, -0.25, smooth01(p * 1.15));
        sun_dir = normalize(vec3<f32>(sin(sun_az), -0.16, cos(sun_az)));
    } else if (shot == 2u) {
        // Sequence 3: Diamond-Ring Sunrise (`gaia_sheet_p3.png` 237s..318s & `gaia_1080p_t290.png`)
        // Wide dark Earth silhouette filling lower screen crowned by a copper-gold-white atmospheric
        // horizon arc while the crisp white-sapphire Sun orb emerges at 12 o'clock and climbs into space!
        ro = vec3<f32>(0.0, 0.62, 1.62);
        aim_pt = vec3<f32>(0.0, 0.84, 0.0);
        roll = 0.0;
        focal = 1.68;
        // Exact horizon tangent from `ro=(0, 0.62, 1.62)` to `R=1.0` sits at `+0.249 rad`; climb from
        // tucked behind the limb (`0.236`) through diamond-ring emergence into clear space (`0.405`)!
        let sun_elev = mix(0.236, 0.405, p);
        sun_dir = normalize(vec3<f32>(0.0, sin(sun_elev), -cos(sun_elev)));
        is_diamond_sunrise = true;
    } else if (shot == 3u) {
        // Sequence 4: Low-Orbit Cyclone Dawn (`gaia_sheet_p2.png` 135s -> `p3` 231s, `t195` & `t242`)
        // Giant close-up lower-right curved limb rolling steadily from deep dark crescent twilight
        // into warm dusty-rose cyclone sunrise & silky ocean specular sheen!
        surf_lon = 0.56 - lon_spin_t * 0.0028;
        cloud_lon = 0.51 - lon_spin_t * 0.0038;
        ro = vec3<f32>(mix(-0.26, -0.18, sp), mix(-0.18, -0.10, sp), mix(1.52, 1.44, sp));
        aim_pt = vec3<f32>(mix(-0.34, -0.24, sp), mix(-0.24, -0.14, sp), 0.0);
        roll = -0.12;
        focal = 1.64;
        let dawn_az = mix(1.62, 0.54, p);
        sun_dir = normalize(vec3<f32>(sin(dawn_az), -0.28, cos(dawn_az)));
    } else if (shot == 4u) {
        // Sequence 5: Earthrise Horizon (`all_11_gaia_takes.png` Row 2)
        // Glowing cyan-lit northern Earth rising majestically up from below the bottom edge of starry space!
        surf_lon = 0.16 - lon_spin_t * 0.0030;
        ro = vec3<f32>(0.02, mix(0.76, 0.20, sp), mix(2.05, 1.54, sp));
        aim_pt = vec3<f32>(0.0, mix(1.16, 0.32, sp), 0.0);
        roll = 0.02;
        focal = 1.70;
        sun_dir = normalize(vec3<f32>(0.22, mix(-0.78, -0.22, sp), mix(0.42, 0.78, sp)));
    } else if (shot == 5u) {
        // Sequence 6: Lunar Eclipse & Corona (`all_11_gaia_takes.png` Row 5)
        // High-orbit backlit crescent Earth with orbiting Moon & warm golden-sapphire corona wash!
        ro = vec3<f32>(mix(0.14, -0.12, p), mix(0.06, -0.06, p), mix(4.75, 3.85, sp));
        aim_pt = vec3<f32>(0.06, -0.04, 0.0);
        roll = 0.04;
        focal = 1.85;
        sun_dir = normalize(vec3<f32>(mix(0.48, 0.24, p), mix(-0.22, -0.46, p), -0.86));
        is_lunar_corona = true;
    } else if (shot == 6u) {
        // Sequence 7: Close Pacific & Sahara Glint Pass (`all_11_gaia_takes.png` Rows 4 & 11)
        // Low-altitude orbital glide over embossed mountain ridges, 3D cloud shadows & blazing ocean glint!
        surf_lon = 0.06 - lon_spin_t * 0.0036;
        ro = vec3<f32>(mix(-0.22, 0.24, p), mix(0.14, 0.22, sp), mix(1.38, 1.31, sin(p * PI)));
        aim_pt = vec3<f32>(mix(-0.14, 0.18, p), mix(0.18, 0.26, sp), 0.0);
        roll = -0.04;
        focal = 1.60;
        sun_dir = normalize(vec3<f32>(mix(-0.18, -0.42, p), -0.28, 0.86));
    } else {
        // Sequence 8: Twilight Space Approach (`gaia_1080p_t326.png` & `all_11_gaia_takes.png` Row 6)
        // Centered medium-orbit half-lit globe with golden-amber specular cloud streak descending toward bottom-left!
        surf_lon = 0.82 - lon_spin_t * 0.0028;
        ro = vec3<f32>(mix(0.0, 0.58, sp), mix(0.02, 0.46, sp), mix(3.65, 2.35, sp));
        aim_pt = vec3<f32>(mix(0.0, 0.72, sp), mix(0.0, 0.52, sp), 0.0);
        roll = -0.08;
        focal = 1.78;
        sun_dir = normalize(vec3<f32>(mix(-0.78, -0.90, sp), mix(0.46, 0.22, sp), mix(0.42, 0.18, sp)));
    }

    let fwd = normalize(aim_pt - ro);
    let world_up = normalize(vec3<f32>(sin(roll), cos(roll), 0.0));
    let right = normalize(cross(fwd, world_up));
    let up = cross(right, fwd);
    let rd = normalize(fwd * focal + right * ndc.x + up * ndc.y);

    let high_res = (u.flags & 4u) != 0u;
    let atmo_radius = select(1.0155, 1.024, high_res);
    let tilt = 0.28;
    let hit = intersect_sphere(ro, rd, 1.0);
    let atmo_hit = intersect_sphere(ro, rd, atmo_radius);

    var col = vec3<f32>(0.0005, 0.0008, 0.0014);

    // Pinpoint background starfield (occluded naturally whenever `hit.x > 0.0`!).
    if (hit.x <= 0.0) {
        let star_grid = uv * vec2<f32>(260.0, 146.0);
        let s_cell = vec2<i32>(floor(star_grid));
        let s_f = fract(star_grid);
        let s_r = rand2(s_cell, 71u);
        if (s_r > 0.9905) {
            let s_pos = vec2<f32>(0.2 + 0.6 * rand2(s_cell, 72u), 0.2 + 0.6 * rand2(s_cell, 73u));
            let sd = length(s_f - s_pos);
            let mag = 0.20 + 0.80 * rand2(s_cell, 74u);
            let tint_s = mix(vec3<f32>(1.0, 0.84, 0.68), vec3<f32>(0.84, 0.91, 1.0), rand2(s_cell, 75u));
            col += tint_s * exp(-sd * sd * 270.0) * mag * 0.46;
        }
    }

    // Sequence 3 (`gaia_1080p_t290.png`): True 3D Sun orb + tight sapphire-cobalt corona occluded by Earth!
    if (is_diamond_sunrise && hit.x <= 0.0) {
        let cos_sun = dot(rd, sun_dir);
        let sun_ang = acos(clamp(cos_sun, -1.0, 1.0));
        let sun_r = 0.0175;
        let sun_disc = smoothstep(sun_r * 1.06, sun_r * 0.86, sun_ang);
        let sun_blue_halo = exp(-max(sun_ang - sun_r * 0.75, 0.0) * 145.0);
        let sun_soft_corona = exp(-sun_ang * 32.0);
        col += vec3<f32>(0.22, 0.50, 1.00) * (sun_blue_halo * 1.85 + sun_soft_corona * 0.20);
        col += vec3<f32>(1.0, 1.0, 1.0) * sun_disc * 4.5;
    }

    // Sequence 6 (`all_11_gaia_takes.png` Row 5): Orbiting Moon + lower-right golden-sapphire corona wash!
    if (is_lunar_corona && hit.x <= 0.0) {
        let flare_uv = vec2<f32>(0.88, mix(0.10, -0.02, p));
        let fd = length((uv - flare_uv) * vec2<f32>(aspect, 1.0));
        col += vec3<f32>(0.28, 0.50, 0.96) * exp(-fd * fd * 14.0) * 0.85;
        col += vec3<f32>(0.96, 0.62, 0.16) * exp(-fd * fd * 4.0) * 0.44;

        let moon_pos = vec3<f32>(mix(0.58, 0.84, p), mix(0.00, -0.44, p), -0.35);
        let moon_hit = intersect_sphere(ro - moon_pos, rd, 0.032);
        if (moon_hit.x > 0.0) {
            let mn = normalize((ro - moon_pos) + rd * moon_hit.x);
            let m_lit = smoothstep(-0.2, 0.6, dot(mn, -sun_dir));
            col = vec3<f32>(1.0, 0.96, 0.88) * (0.28 + 2.1 * m_lit);
        } else {
            let t_m = max(-dot(ro - moon_pos, rd), 0.0);
            let md = length((ro - moon_pos) + rd * t_m);
            col += vec3<f32>(1.0, 0.92, 0.78) * exp(-max(md - 0.032, 0.0) * 95.0) * 0.55;
        }
    }

    if (hit.x > 0.0) {
        let pos = ro + rd * hit.x;
        let n_world = normalize(pos);
        let view_dir = -rd;
        let ndv = max(dot(n_world, view_dir), 0.0);
        let ndl = dot(n_world, sun_dir);
        let limb = 1.0 - ndv;

        if (is_diamond_sunrise) {
            // Fast path for Sequence 3 backlit silhouette: Earth disc is pitch-black except the
            // burnt copper-gold-white horizon rim, so skip all surface/cloud/noise work!
            let fwd_align = max(dot(rd, sun_dir), 0.0);
            let crest = pow(fwd_align, 28.0);
            let rim_band = pow(limb, 16.0);
            let inner_copper = vec3<f32>(0.95, 0.36, 0.07) * pow(limb, 10.0) * 1.4;
            let outer_white = mix(vec3<f32>(1.0, 0.68, 0.26), vec3<f32>(1.0, 1.0, 0.98), clamp(crest * (0.45 + 0.95 * p), 0.0, 1.0));
            col = inner_copper + outer_white * rim_band * (1.8 + 2.4 * crest);
        } else {
            let n_geo = rot_x(n_world, tilt);
            let uv_surf = sphere_uv(n_geo, surf_lon);
            let masks = textureSampleLevel(t_masks, s_earth, uv_surf, 0.0).rgb;
            let water_mask = smoothstep(0.18, 0.65, masks.g);
            let city_mask = masks.b;
            let sun_geo = rot_x(sun_dir, tilt);

            var planet = vec3<f32>(0.0);
            var clouds = 0.0;
            let half_v = normalize(sun_dir + view_dir);
            let ndh = max(dot(n_world, half_v), 0.0);
            let noon_mix = smoothstep(0.05, 0.48, ndl);

            if (ndl > -0.10) {
                let day_tex = sample_day_rgb(uv_surf, high_res);

                var topo_bump = 1.0;
                if (water_mask < 0.5) {
                    let bump_step = select(0.0015, 0.0010, high_res);
                    let uv_sun = sphere_uv(normalize(n_geo + sun_geo * bump_step), surf_lon);
                    let l0 = dot(day_tex, vec3<f32>(0.333));
                    let l1 = dot(textureSampleLevel(t_day, s_earth, uv_sun, 0.0).rgb, vec3<f32>(0.333));
                    let bump_strength = select(2.55, 2.05, high_res);
                    topo_bump = clamp(1.0 + (l0 - l1) * bump_strength, 0.62, 1.45);
                }

                // Sun-elevation factor (`gaia_1080p_t96.png` vs `gaia_1080p_t195.png`):
                // High sun (`ndl > 0.42`) renders rich cobalt-cerulean oceans & pure crisp white clouds;
                // grazing sun (`ndl < 0.36`) shifts smoothly into PS3's signature warm dusty-rose twilight!
                let luma_day = dot(day_tex, vec3<f32>(0.299, 0.587, 0.114));
                var land_col = vec3<f32>(0.0);
                var ocean_col = vec3<f32>(0.0);
                if (!high_res) {
                    let land_twilight = mix(vec3<f32>(luma_day), day_tex, 0.36) * vec3<f32>(0.78, 0.63, 0.57) * 0.70;
                    let land_noon = mix(vec3<f32>(luma_day), day_tex, 0.62) * vec3<f32>(0.84, 0.78, 0.68) * 0.78;
                    land_col = mix(land_twilight, land_noon, noon_mix) * topo_bump;

                    let ocean_twilight = mix(vec3<f32>(0.003, 0.020, 0.042), vec3<f32>(0.020, 0.105, 0.165), clamp(day_tex.b * 1.45, 0.0, 1.0));
                    let ocean_noon = mix(vec3<f32>(0.008, 0.058, 0.142), vec3<f32>(0.036, 0.215, 0.365), clamp(day_tex.b * 1.55, 0.0, 1.0));
                    ocean_col = mix(ocean_twilight, ocean_noon, noon_mix);
                } else {
                    land_col = mix(vec3<f32>(luma_day), day_tex, 0.85) * vec3<f32>(0.92, 0.90, 0.86) * 0.84 * topo_bump;
                    ocean_col = mix(
                        vec3<f32>(0.004, 0.028, 0.080),
                        vec3<f32>(0.024, 0.125, 0.255),
                        clamp(day_tex.b * 1.55, 0.0, 1.0),
                    );
                }
                let albedo = mix(land_col, ocean_col, water_mask);

                // Direct texture fetch for cloud shadow (avoids a full second 4-octave fbm!).
                let uv_shadow = sphere_uv(normalize(n_geo + sun_geo * 0.0085), cloud_lon);
                let cloud_shadow = smoothstep(0.05, 0.96, textureSampleLevel(t_masks, s_earth, uv_shadow, 0.0).r);
                let shadow_factor = 1.0 - cloud_shadow * 0.80;

                let cloud_hit = intersect_sphere(ro, rd, 1.0035);
                let n_cloud_w = normalize(ro + rd * max(cloud_hit.x, hit.x));
                let n_cloud_geo = rot_x(n_cloud_w, tilt);
                let uv_cloud = sphere_uv(n_cloud_geo, cloud_lon);
                let lat_scale = max(sqrt(max(1.0 - n_cloud_geo.y * n_cloud_geo.y, 0.04)), 0.2);
                let cloud_res = sample_cloud_fast(uv_cloud, lat_scale, high_res);
                clouds = cloud_res.x;

                // Cloud embossing slope via 2 direct mask taps instead of 2 full procedural fbm calls!
                let cloud_step = select(0.0019, 0.0022, high_res);
                let uv_c_ahead = sphere_uv(normalize(n_cloud_geo + sun_geo * cloud_step), cloud_lon);
                let uv_c_behind = sphere_uv(normalize(n_cloud_geo - sun_geo * cloud_step), cloud_lon);
                let cloud_sun_ahead = smoothstep(0.05, 0.96, textureSampleLevel(t_masks, s_earth, uv_c_ahead, 0.0).r);
                let cloud_sun_behind = smoothstep(0.05, 0.96, textureSampleLevel(t_masks, s_earth, uv_c_behind, 0.0).r);
                let cloud_slope = cloud_sun_behind - cloud_sun_ahead;
                let emboss_gain = select(mix(2.35, 1.45, noon_mix), 1.35, high_res);
                let cloud_relief = clamp(1.0 + cloud_slope * emboss_gain, 0.34, 1.46);

                let day_lit = smoothstep(-0.08, 0.48, ndl);
                let twilight = exp(-pow((ndl - 0.05) * 3.8, 2.0));

                let vdh = max(dot(view_dir, half_v), 0.0);
                let fresnel_water = 0.12 + 0.88 * pow(1.0 - vdh, 3.2);
                // Only evaluate ocean swell noise where ocean specular glint is actually visible!
                var sun_glint = 0.0;
                if (water_mask > 0.02 && ndh > 0.55 && ndl > -0.04) {
                    let swell = 0.58 + 0.85 * smoothstep(0.30, 0.72, fbm2(uv_surf * vec2<f32>(150.0, 75.0) + vec2<f32>(t * 0.03, 0.0)));
                    let spec_core = pow(ndh, select(85.0, 120.0, high_res)) * select(22.0, 14.0, high_res) * swell;
                    let spec_sheen = pow(ndh, select(13.0, 28.0, high_res)) * select(1.55, 0.75, high_res) * mix(0.65, 1.0, swell);
                    sun_glint = (spec_core + spec_sheen)
                        * fresnel_water
                        * water_mask
                        * shadow_factor
                        * (1.0 - clouds * 0.82)
                        * smoothstep(-0.04, 0.22, ndl);
                }

                planet = albedo * (0.0002 + day_lit * shadow_factor * 1.34);
                // Warm peachy-rose outer glint blooming to incandescent white core (`gaia_1080p_t96.png` & `t242.png`)!
                let glint_tint = select(vec3<f32>(1.0, 0.78, 0.80), vec3<f32>(1.0, 0.95, 0.90), high_res);
                planet += glint_tint * sun_glint * (1.0 + bass * 0.35);

                let cloud_day = smoothstep(-0.10, 0.50, ndl) * cloud_relief;
                var cloud_tint = vec3<f32>(1.0);
                if (!high_res) {
                    // Pure white clouds under high sun (`t96`), warming to signature dusty-rose near terminator (`t195`)!
                    let noon_cloud = vec3<f32>(0.95, 0.97, 1.00);
                    let dusk_cloud = vec3<f32>(0.82, 0.58, 0.65);
                    cloud_tint = mix(mix(vec3<f32>(0.90, 0.82, 0.86), noon_cloud, noon_mix), dusk_cloud, twilight * 0.85);
                } else {
                    cloud_tint = mix(vec3<f32>(0.96, 0.98, 1.00), vec3<f32>(0.98, 0.76, 0.66), twilight * 0.82);
                }

                // Specular sun reflection blooming warmly across overlying clouds (`t96` & `t326` golden-peach streak)!
                let cloud_spec = pow(ndh, 32.0) * (0.35 + 0.65 * fresnel_water) * smoothstep(-0.02, 0.28, ndl) * pow(clouds, 0.75) * 9.5;
                let cloud_spec_tint = select(
                    mix(vec3<f32>(1.0, 0.72, 0.56), vec3<f32>(1.0, 0.88, 0.86), noon_mix),
                    vec3<f32>(1.0, 0.94, 0.88),
                    high_res,
                );
                let cloud_col = cloud_tint * cloud_day * select(1.18, 1.26, high_res) + cloud_spec_tint * cloud_spec;
                planet = mix(planet, cloud_col, clouds * 0.96);

                if (!high_res) {
                    // RSX HDR grazing sunset/glint cloud-crest bloom (`t326` & `silence_still09.png`).
                    let grazing_zone = smoothstep(-0.04, 0.14, ndl) * smoothstep(0.48, 0.14, ndl) * (0.40 + 0.60 * fresnel_water);
                    let peak_trigger = smoothstep(0.56, 0.84, clouds * cloud_relief) * grazing_zone;
                    let mountain_peak = (1.0 - water_mask) * smoothstep(1.18, 1.42, topo_bump) * grazing_zone * 0.60;
                    let rsx_hdr = peak_trigger + mountain_peak;
                    planet += vec3<f32>(1.0, 0.66, 0.56) * pow(rsx_hdr, 1.6) * 3.8;
                }
            } else {
                // Fast night-side cloud occlusion without procedural fbm.
                clouds = smoothstep(0.05, 0.96, masks.r);
            }

            if (!high_res) {
                // Soft sparse warm-amber night-side city bokeh clusters observed in `look_07_z2.png`.
                if (!is_lunar_corona && ndl < -0.04) {
                    let night_mask = smoothstep(-0.04, -0.22, ndl) * (1.0 - water_mask * 0.95);
                    let soft_city = pow(city_mask, 2.4) * 0.62;
                    planet += vec3<f32>(1.0, 0.56, 0.20) * soft_city * night_mask * (1.0 - clouds * 0.55);
                }
            } else if (ndl < 0.06) {
                let night_mask = smoothstep(0.06, -0.14, ndl) * (1.0 - water_mask * 0.92);
                let city_glow = pow(city_mask, 1.70) * 1.65;
                let city_pin = pow(city_mask, 4.4) * 2.8;
                let cities = vec3<f32>(1.0, 0.56, 0.28) * city_glow + vec3<f32>(0.80, 0.98, 1.0) * city_pin;
                let city_vis = select(1.0, 0.25, is_lunar_corona);
                planet += cities * night_mask * (1.0 - clouds * 0.40) * city_vis * (1.0 + bass * 0.4);
            }

            let sun_limb = smoothstep(-0.26, 0.34, ndl);
            let horn_sunset = exp(-pow((ndl + 0.06) * 7.0, 2.0)) * pow(limb, 4.5);
            let eclipse_warm = select(0.0, smoothstep(0.55, 0.0, p), is_lunar_corona);
            let base_rim_col = select(vec3<f32>(0.18, 0.86, 1.0), vec3<f32>(0.12, 0.78, 1.0), high_res);
            let rim_tint = mix(base_rim_col, vec3<f32>(1.0, 0.48, 0.20), clamp(eclipse_warm * 0.75 + horn_sunset * 0.88, 0.0, 1.0));

            // Broad cerulean Rayleigh scattering on sunlit hemisphere (`gaia_1080p_t96.png`)!
            let aerial_strength = select(mix(0.36, 0.56, noon_mix), 0.38, high_res);
            let aerial = pow(limb, select(2.0, 2.3, high_res)) * aerial_strength * smoothstep(-0.10, 0.36, ndl);
            let aerial_col = select(
                mix(vec3<f32>(0.12, 0.40, 0.56), vec3<f32>(0.12, 0.58, 0.86), noon_mix),
                vec3<f32>(0.08, 0.40, 0.72),
                high_res,
            );
            let glint_boost = select(1.0 + 0.85 * pow(ndh, 6.0), 1.0, high_res);
            let rim_cyan = pow(limb, select(7.5, 6.2, high_res)) * select(1.85, 1.85, high_res) * sun_limb * glint_boost;
            let rim_white = pow(limb, select(20.0, 16.0, high_res)) * select(2.85, 2.4, high_res) * sun_limb * glint_boost;

            planet = mix(planet, aerial_col, aerial);
            planet += rim_tint * rim_cyan * (1.0 + high * 0.25);
            planet += mix(vec3<f32>(0.92, 0.99, 1.0), vec3<f32>(1.0, 0.72, 0.46), clamp(eclipse_warm * 0.6 + horn_sunset, 0.0, 1.0)) * rim_white;

            col = planet;
        }
    } else if (atmo_hit.x > 0.0 || atmo_hit.y > 0.0) {
        let t_closest = max(-dot(ro, rd), 0.0);
        let p_closest = ro + rd * t_closest;
        let shell_w = atmo_radius - 1.0;
        let alt = max(length(p_closest) - 1.0, 0.0) / shell_w;

        if (is_diamond_sunrise) {
            // Layered Copper -> Amber-Gold -> Pure-White Sunrise Atmospheric Arc (`gaia_1080p_t290.png`)!
            let fwd_align = max(dot(rd, sun_dir), 0.0);
            let crest = pow(fwd_align, 26.0);
            let wide_arc = pow(fwd_align, 4.5);
            let band = exp(-alt * 5.8) * (0.65 + 1.85 * wide_arc);
            let core_band = exp(-alt * 11.5) * (1.2 + 3.4 * crest * (0.45 + 0.90 * p));
            let arc_col = mix(vec3<f32>(0.96, 0.38, 0.08), vec3<f32>(1.0, 0.76, 0.32), clamp(wide_arc * 1.2, 0.0, 1.0));
            let white_crest = mix(arc_col, vec3<f32>(1.0, 1.0, 0.98), clamp(crest * (0.40 + 1.05 * p), 0.0, 1.0));
            col += arc_col * band + white_crest * core_band;
        } else {
            let n_limb = normalize(p_closest);
            let ndl_limb = dot(n_limb, sun_dir);
            let sun_limb = smoothstep(-0.28, 0.34, ndl_limb);
            let horn_sunset = exp(-pow((ndl_limb + 0.05) * 7.5, 2.0));
            let eclipse_warm = select(0.0, smoothstep(0.55, 0.0, p), is_lunar_corona);
            let outer_tint = mix(
                vec3<f32>(0.10, 0.86, 1.0),
                vec3<f32>(1.0, 0.44, 0.18),
                clamp(eclipse_warm * 0.75 + horn_sunset * 0.90, 0.0, 1.0),
            );

            let inner = exp(-alt * 9.5) * select(2.35, 2.0, high_res);
            let outer = exp(-alt * 3.8) * select(0.52, 0.48, high_res);
            col += (mix(vec3<f32>(0.90, 0.99, 1.0), vec3<f32>(1.0, 0.68, 0.42), horn_sunset * 0.85) * inner + outer_tint * outer)
                * sun_limb
                * (1.0 + bass * 0.25);
        }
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
