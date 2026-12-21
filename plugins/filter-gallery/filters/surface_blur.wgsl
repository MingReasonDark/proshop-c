// Filter Gallery: shared helpers (straight colour in and out, premultiplied while averaging).
fn fg_pre(c: vec4<f32>) -> vec4<f32> { return vec4<f32>(c.rgb * c.a, c.a); }
fn fg_straight(c: vec4<f32>) -> vec4<f32> {
    return select(vec4<f32>(0.0), vec4<f32>(c.rgb / c.a, c.a), c.a > 1e-6);
}
fn fg_luma(c: vec4<f32>) -> f32 { return dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)) * c.a; }
fn fg_hash(p: vec2<f32>, seed: f32) -> f32 {
    var h = (u32(max(p.x, 0.0)) * 73856093u) ^ (u32(max(p.y, 0.0)) * 19349663u) ^ (u32(max(seed, 0.0)) * 83492791u);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h) / 4294967295.0;
}
fn fg_noise(p: vec2<f32>, cell: f32, seed: f32) -> f32 {
    let g = p / max(cell, 1.0);
    let i = floor(g);
    let f = g - i;
    let s = f * f * (3.0 - 2.0 * f);
    let a = fg_hash(i, seed);
    let b = fg_hash(i + vec2<f32>(1.0, 0.0), seed);
    let c = fg_hash(i + vec2<f32>(0.0, 1.0), seed);
    let d = fg_hash(i + vec2<f32>(1.0, 1.0), seed);
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}
fn fg_fbm(p: vec2<f32>, scale: f32, seed: f32) -> f32 {
    return 0.55 * fg_noise(p, scale, seed)
        + 0.3 * fg_noise(p, scale * 0.46, seed + 7.0)
        + 0.15 * fg_noise(p, scale * 0.21, seed + 13.0);
}
fn fg_disc(at: vec2<f32>, radius: f32, taps: i32) -> vec4<f32> {
    var sum = vec4<f32>(0.0);
    var weights = 0.0;
    for (var k = 0; k < taps; k++) {
        let t = (f32(k) + 0.5) / f32(taps);
        let a = f32(k) * 2.39996323;
        let w = exp(-3.0 * t);
        sum += fg_pre(layer_at(at + vec2<f32>(cos(a), sin(a)) * sqrt(t) * radius)) * w;
        weights += w;
    }
    return fg_straight(sum / max(weights, 1e-6));
}
fn fg_median(at: vec2<f32>, radius: f32) -> vec4<f32> {
    var samples: array<vec4<f32>, 9>;
    var n = 0;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            samples[n] = fg_pre(layer_at(at + vec2<f32>(f32(dx), f32(dy)) * max(radius, 0.0)));
            n += 1;
        }
    }
    var out = vec4<f32>(0.0);
    for (var c = 0; c < 4; c++) {
        var vals: array<f32, 9>;
        for (var i = 0; i < 9; i++) { vals[i] = samples[i][c]; }
        for (var i = 0; i < 9; i++) {
            for (var j = i + 1; j < 9; j++) {
                if (vals[j] < vals[i]) { let t = vals[i]; vals[i] = vals[j]; vals[j] = t; }
            }
        }
        out[c] = vals[4];
    }
    return fg_straight(out);
}

fn pixel(colour: vec4<f32>, at: vec2<f32>) -> vec4<f32> {
    if (v.radius < 0.25) { return colour; }
    var sum = vec4<f32>(0.0);
    var weights = 0.0;
    let step = v.radius / 3.0;
    for (var dy = -3; dy <= 3; dy++) {
        for (var dx = -3; dx <= 3; dx++) {
            let p = layer_at(at + vec2<f32>(f32(dx), f32(dy)) * step);
            let diff = abs(fg_luma(p) - fg_luma(colour)) + abs(p.a - colour.a);
            let w = exp(-diff / max(v.threshold, 0.02) * 2.0);
            sum += fg_pre(p) * w;
            weights += w;
        }
    }
    return fg_straight(sum / max(weights, 1e-6));
}
