// PSP Visual Player Mode 3: Particle Nebula — swirling emerald/white luminous particle vortex.

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let raw_uv = vec2<f32>(frag.x / u.resolution.x, 1.0 - frag.y / u.resolution.y);
    let uv = psp_uv(raw_uv);
    let aspect = u.resolution.x / u.resolution.y;
    let t = u.time;
    let react = max(0.35, u.reactivity);
    let bass = u.audio.x * react;
    let mid = u.audio.y * react;
    let high = u.audio.z * react;

    // Subtle shifting vortex center (slightly off-center like the PPSSPP Mode 3 captures).
    let center = vec2<f32>(0.62 + 0.10 * sin(t * 0.22), 0.58 + 0.08 * cos(t * 0.19));
    let p = vec2<f32>((uv.x - center.x) * aspect, uv.y - center.y);
    let r = length(p);
    let ang = atan2(p.y, p.x);

    // Deep emerald-teal nebula backdrop.
    var col = mix(vec3<f32>(0.02, 0.07, 0.05), vec3<f32>(0.06, 0.20, 0.14), exp(-r * 1.8));
    let neb_n = fbm(p * 3.5 + vec2<f32>(t * 0.08, -t * 0.05));
    col += vec3<f32>(0.08, 0.30, 0.20) * neb_n * exp(-r * 1.2) * (0.7 + mid * 0.6);

    // Spiralling streams of luminous particles flowing outward from the bright core.
    var particles = 0.0;
    for (var layer = 0; layer < 3; layer++) {
        let fl = f32(layer);
        let twist = 4.2 + fl * 1.4;
        let flow = t * (0.45 + fl * 0.18 + bass * 0.25);
        // Polar grid warped into logarithmic spiral arms.
        let spiral_a = (ang + r * twist - flow * 0.6) * (6.0 + fl * 3.0) / 6.28318;
        let spiral_r = log(r + 0.06) * (5.5 + fl * 2.0) - flow;
        let grid = vec2<f32>(spiral_a * 4.0, spiral_r * 3.0);
        let cell = vec2<i32>(floor(grid));
        let f = fract(grid) - vec2<f32>(0.5);

        let rnd = rand2(cell, u32(layer) * 19u + 3u);
        if (rnd > 0.35) {
            let jitter = vec2<f32>(rand2(cell, 41u) - 0.5, rand2(cell, 42u) - 0.5) * 0.55;
            let d = length(f - jitter);
            let size = 0.16 + 0.18 * rand2(cell, 43u) + bass * 0.08;
            let dot_v = exp(-d * d / (size * size * 0.22));
            particles += dot_v * (0.28 + 0.45 * rnd) * smoothstep(1.35, 0.05, r);
        }
    }

    // Bright warm-white core glow.
    let core = exp(-r * r * 38.0) * (1.0 + bass * 0.6);
    col += vec3<f32>(0.55, 0.92, 0.72) * particles * (0.65 + high * 0.55);
    col += vec3<f32>(0.95, 1.0, 0.88) * (core + particles * particles * 0.18);

    col *= 0.55 + u.intensity * 0.60;
    col = hue_shift(col, u.hue);
    return vec4<f32>(psp_quantize(col), 1.0);
}
