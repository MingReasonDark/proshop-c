// Frosted panels: what is behind a panel, drawn small, blurred, and put back in its place for a
// translucent panel to be drawn over.

struct BackdropUniform {
    // blur: (step x, step y in 0..1 of the source, sigma in texels, radius in texels)
    // frost: the region (left, top, right, bottom) in target pixels
    v0: vec4<f32>,
    // frost: (corner radius, target width, target height, unused)
    v1: vec4<f32>,
    // frost: (how much it shows, 0..1, as the panel fades in and out; 1 to spread the scene
    // over a texel, for a window over the panels' small scene; where the scene's texels lie
    // from a target pixel, with v3: scene = (v3.x*x + v3.z*y + v2.z, v3.y*x + v3.w*y + v2.w),
    // so a scene drawn for an earlier view is sampled where that view had what shows now
    // while the canvas only moves)
    v2: vec4<f32>,
    v3: vec4<f32>,
}

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
@group(1) @binding(0) var<uniform> u: BackdropUniform;

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

// One direction of a Gaussian blur, from a source the size of the target.
@fragment
fn fs_blur(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / vec2<f32>(textureDimensions(source));
    let sigma = max(u.v0.z, 0.5);
    let radius = i32(u.v0.w);
    var sum = textureSampleLevel(source, smp, uv, 0.0);
    var total = 1.0;
    // Adjacent taps are combined through the sampler's linear filtering: half the
    // samples and half the exp() calls of the direct kernel, same Gaussian weights.
    for (var i = 1; i <= radius; i += 2) {
        let x0 = f32(i);
        let w0 = exp(-0.5 * x0 * x0 / (sigma * sigma));
        var w1 = 0.0;
        if (i + 1 <= radius) {
            let x1 = x0 + 1.0;
            w1 = exp(-0.5 * x1 * x1 / (sigma * sigma));
        }
        let w = w0 + w1;
        let offset = (x0 * w0 + (x0 + 1.0) * w1) / w;
        sum += textureSampleLevel(source, smp, uv + u.v0.xy * offset, 0.0) * w;
        sum += textureSampleLevel(source, smp, uv - u.v0.xy * offset, 0.0) * w;
        total += 2.0 * w;
    }
    return sum / total;
}

@vertex
fn vs_frost(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0),
    );
    // a pixel beyond the region, for its smoothed edge
    let p = mix(u.v0.xy - 1.0, u.v0.zw + 1.0, corners[vi % 6u]);
    return vec4<f32>(p.x / u.v1.y * 2.0 - 1.0, 1.0 - p.y / u.v1.z * 2.0, 0.0, 1.0);
}

// The blurred scene inside the rounded region, its edge smoothed over a pixel.
@fragment
fn fs_frost(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let centre = (u.v0.xy + u.v0.zw) * 0.5;
    let half = max((u.v0.zw - u.v0.xy) * 0.5, vec2<f32>(0.0));
    let r = clamp(u.v1.x, 0.0, min(half.x, half.y));
    let q = abs(pos.xy - centre) - (half - vec2<f32>(r));
    let d = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
    let cover = clamp(0.5 - d, 0.0, 1.0) * clamp(u.v2.x, 0.0, 1.0);
    let dims = vec2<f32>(textureDimensions(source));
    let scene = vec2<f32>(
        u.v3.x * pos.x + u.v3.z * pos.y + u.v2.z,
        u.v3.y * pos.x + u.v3.w * pos.y + u.v2.w,
    );
    let uv = scene / dims;
    var c = textureSampleLevel(source, smp, uv, 0.0);
    // a window over the panels' small scene: spread over a texel each way (a tent), so its
    // texels, each many target pixels across, don't show as steps along an edge
    if (u.v2.y > 0.5) {
        c = vec4<f32>(0.0);
        for (var dy = -1; dy <= 1; dy++) {
            for (var dx = -1; dx <= 1; dx++) {
                let w = f32((2 - abs(dx)) * (2 - abs(dy)));
                c += textureSampleLevel(source, smp, uv + vec2<f32>(f32(dx), f32(dy)) / dims, 0.0) * w;
            }
        }
        c = c / 16.0;
    }
    return vec4<f32>(c.rgb * cover, cover);
}
