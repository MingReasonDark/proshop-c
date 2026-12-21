// A true distance field for the layer-effects stroke, by jump flooding: a seed pass
// marks each pixel that is paint (or, the other way, each pixel that is not), then
// jump passes at halving steps carry the nearest seed's place across the picture, so
// the effects pass reads how far each pixel truly stands from the paint's edge
// instead of reading a blurred alpha back as a distance — that reading wobbled by a
// pixel or so along the rim, and at a convex tip, where the blur holds less paint
// than a straight edge's, it pulled the stroke in notches: teeth a user could see
// without magnifying much, where other painting apps' strokes stay smooth.
//
// A seed's place is packed into the four bytes of a plain rgba8 texel (x in the first
// two, y in the last two, 65535 for none), so it is exact at any canvas size and the
// texture is one every phone renders. Every read is a whole-pixel textureLoad, the
// neighbour loop is a fixed 3x3, and every function returns at its end: the structure
// the effects shader keeps since filtered reads in a data-dependent branch and loop
// left some phones with a dark, empty canvas.

struct DistUniform {
    // step (jump passes), seed mode (0: paint seeds, 1: empty seeds),
    // 1 where transparency doesn't shape the layer (its shape is the canvas rectangle),
    // and the field's scale: 1, or 2 (4 over a megapixel under a wide stroke) while
    // a stroke is being drawn over a wide area, when the field is made at half (a
    // quarter) of the canvas's resolution and the effects pass reads it at p / scale
    // — a wide fast fill under a thick stroke paid some eleven full-area passes a
    // preview frame, and the rim it shows meanwhile stands within a pixel or two of
    // the full field's, which the lift makes again whole. Seeds still hold canvas
    // places, so distances read true.
    params: vec4<f32>,
    // the rectangle this field is seeded and jumped over (x0, y0, x1, y1, the far sides
    // past the last pixel): a jump reads no seed outside it, where the texture still
    // holds a previous composite's seeds — read, they stood nearer than any true seed
    // along a strip's edge and the stroke's width wobbled there, with fragments of the
    // old shape's stroke showing in the new one
    area: vec4<f32>,
}

@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(1) @binding(0) var<uniform> dist: DistUniform;

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

fn encode_seed(seed: vec2<i32>) -> vec4<f32> {
    let s = clamp(seed, vec2<i32>(0), vec2<i32>(65535));
    return vec4<f32>(
        f32(s.x % 256) / 255.0,
        f32(s.x / 256) / 255.0,
        f32(s.y % 256) / 255.0,
        f32(s.y / 256) / 255.0,
    );
}

fn decode_seed(texel: vec4<f32>) -> vec2<i32> {
    let b = vec4<i32>(round(texel * 255.0));
    return vec2<i32>(b.x + b.y * 256, b.z + b.w * 256);
}

// Where the field's pixel `p` stands on the canvas: itself at scale 1, the middle
// of its block at a wider scale.
fn canvas_at(p: vec2<i32>) -> vec2<i32> {
    let scale = max(i32(dist.params.w), 1);
    return p * scale + vec2<i32>(scale / 2);
}

@fragment
fn fs_seed(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = canvas_at(vec2<i32>(pos.xy));
    let dims = vec2<i32>(textureDimensions(src_tex));
    let at = clamp(p, vec2<i32>(0), dims - 1);
    let paint = textureLoad(src_tex, at, 0).a > 0.5 || dist.params.z > 0.5;
    // where the shape is the canvas rectangle, its edge is the canvas's border: the
    // border pixels seed the empty side, so an inside stroke bands along it
    let border = dist.params.z > 0.5 && (p.x <= 0 || p.y <= 0 || p.x >= dims.x - 1 || p.y >= dims.y - 1);
    let seed = select(vec2<i32>(65535), p, paint == (dist.params.y < 0.5) || (border && dist.params.y > 0.5));
    return encode_seed(seed);
}

@fragment
fn fs_jump(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(pos.xy);
    let here = canvas_at(p);
    let step = i32(dist.params.x);
    var best = vec2<i32>(65535);
    var best_d = 1.0e12;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let q = clamp(p + vec2<i32>(dx, dy) * step, vec2<i32>(dist.area.xy), vec2<i32>(dist.area.zw) - 1);
            let seed = decode_seed(textureLoad(src_tex, q, 0));
            let off = vec2<f32>(seed - here);
            let d = select(dot(off, off), 1.0e12, seed.x >= 65535);
            if (d < best_d) {
                best_d = d;
                best = seed;
            }
        }
    }
    return encode_seed(best);
}

