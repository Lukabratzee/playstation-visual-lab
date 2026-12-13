// Shared uniform block and helpers prepended to every full-screen scene shader.

struct Uniforms {
    resolution: vec2<f32>,
    time: f32,
    seed: u32,
    audio: vec4<f32>,          // bass, mid, high, rms (sensitivity-scaled, 0..1)
    reactivity: f32,           // 0 in Authentic mode, 0..1 in Enhanced
    intensity: f32,            // 0..1
    hue: f32,                  // radians
    flags: u32,                // bit 0: retro_pixel_mode, bit 1: authentic_mode
    palette_top: vec4<f32>,    // rgb
    palette_bot: vec4<f32>,    // rgb
    palette_acc: vec4<f32>,    // rgb
    bands: array<vec4<f32>, 4>,
    waveform: array<vec4<f32>, 16>,
}

@group(0) @binding(0) var<uniform> u: Uniforms;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

fn pcg(v: u32) -> u32 {
    let state = v * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn rand2(cell: vec2<i32>, salt: u32) -> f32 {
    let h = pcg(bitcast<u32>(cell.x) ^ pcg(bitcast<u32>(cell.y) ^ pcg(salt ^ u.seed)));
    return f32(h >> 8u) * (1.0 / 16777216.0);
}

fn hash21(p: vec2<f32>) -> f32 {
    let ip = vec2<i32>(floor(p));
    return rand2(ip, 17u);
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

fn fbm(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var v = 0.0;
    var a = 0.5;
    let rot = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);
    for (var i = 0; i < 4; i++) {
        v += a * noise2(p);
        p = rot * p * 2.03 + vec2<f32>(13.1, 7.7);
        a *= 0.5;
    }
    return v;
}

fn band_at(idx: i32) -> f32 {
    let clamped = clamp(idx, 0, 15);
    let v = u.bands[clamped / 4];
    let lane = clamped % 4;
    if (lane == 0) { return v.x; }
    if (lane == 1) { return v.y; }
    if (lane == 2) { return v.z; }
    return v.w;
}

fn wave_at(idx: i32) -> f32 {
    let clamped = clamp(idx, 0, 63);
    let v = u.waveform[clamped / 4];
    let lane = clamped % 4;
    if (lane == 0) { return v.x; }
    if (lane == 1) { return v.y; }
    if (lane == 2) { return v.z; }
    return v.w;
}

fn sample_wave(x_norm: f32) -> f32 {
    // Smooth Catmull-Rom cubic interpolation across the 64 triggered PCM samples (eliminates polygonal kinks).
    let f = clamp(x_norm, 0.0, 1.0) * 63.0;
    let i1 = i32(floor(f));
    let t = fract(f);
    let p0 = wave_at(max(i1 - 1, 0));
    let p1 = wave_at(i1);
    let p2 = wave_at(min(i1 + 1, 63));
    let p3 = wave_at(min(i1 + 2, 63));
    let t2 = t * t;
    let t3 = t2 * t;
    return 0.5 * ((2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3);
}

fn hue_shift(col: vec3<f32>, angle: f32) -> vec3<f32> {
    if (abs(angle) < 1e-4) {
        return col;
    }
    let k = vec3<f32>(0.577350269);
    return col * cos(angle) + cross(k, col) * sin(angle) + k * dot(k, col) * (1.0 - cos(angle));
}

fn has_custom_theme() -> bool {
    return (u.flags & 8u) != 0u;
}

fn has_persistence() -> bool {
    return (u.flags & 16u) != 0u;
}

fn psp_uv(raw_uv: vec2<f32>) -> vec2<f32> {
    if ((u.flags & 1u) != 0u) {
        let grid = vec2<f32>(480.0, 272.0);
        return (floor(raw_uv * grid) + 0.5) / grid;
    }
    return raw_uv;
}

fn psp_quantize(col: vec3<f32>) -> vec3<f32> {
    if ((u.flags & 1u) != 0u) {
        // Authentic PSP 16-bit (5-6-5) colour stepping observed in PPSSPP software captures.
        let steps = vec3<f32>(31.0, 63.0, 31.0);
        return floor(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)) * steps + 0.5) / steps;
    }
    return clamp(col, vec3<f32>(0.0), vec3<f32>(1.0));
}
