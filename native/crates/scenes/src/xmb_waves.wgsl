// Independently authored XMB-wave STUDY. Not firmware-derived, not verified
// against any console capture (scene status: experimental).
//
// WGSL port of `xmbWaves` from web/shaders.js (this project's own MIT-licensed
// v0.1 study) with these deliberate changes:
//  * Per-cell randomness comes from an integer PCG hash mixed with the
//    animation clock's seed, instead of `fract(sin(..))`. Float sin() differs
//    between GPU vendors; integer maths is exact everywhere, so the same seed
//    gives the same sparkle pattern on Metal, Vulkan and D3D12.
//  * Audio reactivity arrives pre-resolved (`reactivity` is already 0 in
//    Authentic mode, decided on the CPU in psvl-core).

struct Uniforms {
    resolution: vec2<f32>,
    time: f32,          // seconds on the animation clock
    seed: u32,
    audio: vec3<f32>,   // smoothed bass, mid, high; 0..1
    reactivity: f32,    // 0..1, already zero in Authentic mode
    intensity: f32,     // 0..1
    hue: f32,           // radians
}

@group(0) @binding(0) var<uniform> u: Uniforms;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    // One oversized triangle covers the viewport; no vertex buffer needed.
    let p = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

// PCG hash (Jarzynski & Olano, "Hash Functions for GPU Rendering").
fn pcg(v: u32) -> u32 {
    let state = v * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

// Uniform random number in [0, 1) for an integer cell; `salt` picks an
// independent stream. Only 24 bits are used so the result is exact in f32.
fn rand(cell: vec2<i32>, salt: u32) -> f32 {
    let h = pcg(bitcast<u32>(cell.x) ^ pcg(bitcast<u32>(cell.y) ^ pcg(salt ^ u.seed)));
    return f32(h >> 8u) * (1.0 / 16777216.0);
}

fn xmb_waves(uv: vec2<f32>, t: f32, audio: vec3<f32>) -> vec3<f32> {
    let beat = audio.x * u.reactivity;
    let low = mix(vec3(0.035, 0.09, 0.20), vec3(0.14, 0.33, 0.43), uv.y);
    let bg = mix(low, vec3(0.18, 0.26, 0.37), smoothstep(0.18, 1.0, uv.y) * 0.32);
    var c = bg + 0.045 * vec3(0.1, 0.5, 1.0) * sin(uv.x * 3.0 + t * 0.12);

    // Layered smooth silk ribbons. A visual approximation, not the PS3 B-spline mesh.
    for (var i = 0; i < 6; i++) {
        let fi = f32(i);
        let phase = t * (0.22 + fi * 0.012) + fi * 0.73;
        var y = 0.45 + 0.052 * sin(uv.x * 7.6 + phase) + 0.03 * sin(uv.x * 13.0 - phase * 0.65)
            + 0.017 * sin(uv.x * 3.0 + t * 0.13) - fi * 0.009;
        y += sin(uv.x * 9.0 + phase) * beat * 0.020;
        let d = abs(uv.y - y);
        let broad = exp(-d * d * 540.0);
        let bright = exp(-d * d * 6400.0);
        let tint = mix(vec3(0.10, 0.33, 0.78), vec3(0.53, 0.86, 0.95), saturate((fi + 1.0) / 6.0));
        c += tint * (0.17 * broad + 0.14 * bright) * (0.75 + u.intensity * 0.75);
    }

    // Small drifting glints evoke the particle field. Every particle stays
    // inside its own cell, so the 3x3 neighbourhood below can never clip one.
    let cells = uv * vec2(88.0, 53.0);
    let home = floor(cells);
    let f = fract(cells);
    var point = 0.0;
    for (var yy = -1; yy <= 1; yy++) {
        for (var xx = -1; xx <= 1; xx++) {
            let offset = vec2<i32>(xx, yy);
            let cell = vec2<i32>(home) + offset;
            let rnd = rand(cell, 0u);
            var location = vec2(0.15 + rand(cell, 1u) * 0.7, 0.18 + rand(cell, 2u) * 0.65);
            location.y += 0.10 * sin(t * (0.10 + rnd * 0.19) + rnd * 6.0);
            let d = length(f - vec2<f32>(offset) - location);
            let mask = step(0.983, rnd);
            point += mask * exp(-d * d * 140.0) * (0.12 + 0.55 * rand(cell, 3u));
        }
    }
    c += vec3(0.43, 0.68, 1.0) * point * u.intensity * 0.7;
    return c;
}

// Approximate hue rotation about the grey axis, as in web/shaders.js.
fn hue_shift(col: vec3<f32>, angle: f32) -> vec3<f32> {
    let k = vec3<f32>(0.577350269);
    return col * cos(angle) + cross(k, col) * sin(angle) + k * dot(k, col) * (1.0 - cos(angle));
}

fn tone(col: vec3<f32>) -> vec3<f32> {
    return pow(clamp(col, vec3(0.0), vec3(1.0)), vec3(0.92));
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    // Framebuffer y grows downward in WGSL; the study was written for GLSL's
    // bottom-left origin. Flip so uv.y = 0 is the bottom edge, as in the browser.
    let uv = vec2<f32>(frag.x / u.resolution.x, 1.0 - frag.y / u.resolution.y);
    let audio = clamp(u.audio, vec3(0.0), vec3(1.0));
    var col = xmb_waves(uv, u.time, audio);
    col = hue_shift(col, u.hue);
    col = tone(col);
    return vec4<f32>(col, 1.0);
}
