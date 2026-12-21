// Photoshop-style layer effects (the fx panel), drawn in two passes over a layer's own paint
// (binding 0; with a stroke being drawn on the layer, the paint with the stroke in it, so the
// effects follow the stroke live). Colours are premultiplied, as everywhere here. Effects whose
// switch is off are encoded at nothing (no size, no opacity), so each is skipped whole. The
// blend functions (blend, blend_rgb) come from blend.wgsl, prepended to this file.
//
// The outer pass (phase.x 1) lays the effects that show past the paint — drop shadow, outer
// glow, the bevel's outside part, the stroke's outside part, back to front — straight onto
// what is below the layer (binding 3, the stack's backdrop), each blended by its own mode
// against that and the outer effects under it, as Photoshop blends them: a multiply shadow
// darkens the layers below, a screen glow lightens them. The layer's opacity, mask (binding
// 6), clipping (bindings 2 and 8) and an onion skin's tint are applied here, as the composite
// applies them to the paint; the layer's own blend mode and fill opacity are not — those are
// the inner pass's, as Photoshop's "blend interior effects as group" keeps them.
//
// The inner pass (phase.x 0) draws the paint itself (faded by the fill opacity, the effects at
// their own strength) with pattern, gradient and colour overlays, satin, bevel, inner glow,
// inner shadow and the stroke's inside part laid over it clipped to it, into a picture of its
// own that then composites as the layer does (blend mode, opacity and clipping the
// composite's; the mask is this pass's own, as "layer mask hides effects" says — see
// inner_picture). A layer with no outer effect takes the inner pass alone.
//
// Blurs are a gaussian about the paint's alpha (sigma half the size asked, as a box blur of
// that radius spreads), sampled in rings of whole-pixel taps out to three sigma, each ring
// weighted by the gaussian's own mass in its annulus (the tail past the last ring folded
// into it), so the falloff and the distance read from it stay smooth and true to the size
// asked instead of ragged and shrunk. The taps stay textureLoads in fixed-count rings: a
// filtered read (textureSampleLevel) inside a data-dependent branch and loop, however few,
// left some phones drawing nothing but the dark canvas and its grid on artwork whose layers
// carry effects, where the whole-pixel rings had drawn fine. Spread/choke, the stroke's
// reach, a precise glow and the chisel bevels read the
// blurred alpha as a signed distance from the paint's edge (distance_from_alpha) and work in
// pixels of distance, as Photoshop's do, rather than by gains on the alpha. Gradients aligned
// with the layer run across the box round its paint (`bounds`); unaligned, across the canvas.
// Procedural patterns stay anchored to the canvas, as Photoshop's snap to its origin. A
// custom pattern picture (bindings 10-12: the stroke's, the bevel texture's, the pattern
// overlay's) tiles the same way, its own size at scale 1, turned by its angle and shifted
// by its phase; where the document holds no picture for an effect, its flag is off and the
// procedural pattern stands. A contour with its own curve points reads its curve from the
// LUT (binding 13, a row an effect: drop shadow, inner shadow, outer glow, inner glow,
// bevel gloss, bevel contour, satin), the preset curves drawn here otherwise.

struct FxUniform {
    // canvas width and height, fill opacity, global light angle (radians)
    canvas: vec4<f32>,
    // stroke colour and opacity; size, on, blend mode, position (0 out, 1 in, 2 centre)
    stroke: vec4<f32>,
    stroke_at: vec4<f32>,
    // fill type (0 colour, 1 gradient, 2 pattern), gradient angle (radians), scale, reverse
    stroke_fill: vec4<f32>,
    // gradient start colour and pattern id; end colour and pattern scale
    stroke_gradient_a: vec4<f32>,
    stroke_gradient_b: vec4<f32>,
    // drop shadow colour and opacity; offset x, y, blur, on
    drop_shadow: vec4<f32>,
    drop_shadow_at: vec4<f32>,
    // blend mode, spread, contour, antialias; noise
    drop_shadow_more: vec4<f32>,
    drop_shadow_noise: vec4<f32>,
    // inner shadow, as the drop shadow
    inner_shadow: vec4<f32>,
    inner_shadow_at: vec4<f32>,
    inner_shadow_more: vec4<f32>,
    inner_shadow_noise: vec4<f32>,
    // outer glow colour and opacity; radius, on, blend mode, choke
    outer_glow: vec4<f32>,
    outer_glow_at: vec4<f32>,
    // contour, antialias, noise, range; jitter, technique, fill type, source; end colour
    outer_glow_more: vec4<f32>,
    outer_glow_fill: vec4<f32>,
    outer_glow_b: vec4<f32>,
    // inner glow, as the outer
    inner_glow: vec4<f32>,
    inner_glow_at: vec4<f32>,
    inner_glow_more: vec4<f32>,
    inner_glow_fill: vec4<f32>,
    inner_glow_b: vec4<f32>,
    // bevel highlight and shadow colours and opacities; size, depth, light angle (radians), on
    bevel_highlight: vec4<f32>,
    bevel_shadow: vec4<f32>,
    bevel_at: vec4<f32>,
    // style, technique, direction up, soften; altitude (degrees), gloss contour, antialias,
    // highlight blend; shadow blend, contour on, contour preset, contour range; texture on,
    // texture pattern, texture scale, texture depth; texture invert
    bevel_more: vec4<f32>,
    bevel_light: vec4<f32>,
    bevel_contour: vec4<f32>,
    bevel_texture: vec4<f32>,
    bevel_texture_more: vec4<f32>,
    // satin colour and opacity; on, blend mode, angle (radians), distance; size, contour,
    // antialias, invert
    satin: vec4<f32>,
    satin_at: vec4<f32>,
    satin_more: vec4<f32>,
    // colour overlay colour and opacity (0: off); blend mode
    colour_overlay: vec4<f32>,
    colour_overlay_more: vec4<f32>,
    // gradient overlay start colour and opacity (0: off); end colour and angle (radians);
    // on, blend mode, style, scale; reverse, dither, align with layer
    gradient_a: vec4<f32>,
    gradient_b: vec4<f32>,
    gradient_at: vec4<f32>,
    gradient_more: vec4<f32>,
    // pattern overlay on, blend mode, pattern id, scale; opacity, angle (radians)
    pattern_overlay: vec4<f32>,
    pattern_overlay_at: vec4<f32>,
    // the box round the layer's paint (x0, y0, x1, y1 in canvas pixels; the canvas itself
    // where it isn't known), for gradients aligned with the layer
    bounds: vec4<f32>,
    // pass (0 inner, 1 outer), the distance field's scale (1, or 2/4 in a wide
    // preview, read at p / scale), the outer pass's opacity (the layer's and its look's),
    // flags for the outer pass: 1 masked, 2 clipped by its base, 4 atop its base in a clipping
    // group, 8 the base shown through its own mask
    phase: vec4<f32>,
    // an onion skin's tint for the outer pass, as the composite tints the paint
    tint: vec4<f32>,
    // a custom pattern picture where set, its angle (radians) and phase: the stroke's,
    // the bevel texture's; the pattern overlay's (its angle is pattern_overlay_at.y)
    pattern_stroke: vec4<f32>,
    pattern_bevel: vec4<f32>,
    pattern_overlay_more: vec4<f32>,
    // which contours read their own curve from the LUT: drop shadow, inner shadow, outer
    // glow, inner glow; bevel gloss, bevel contour, satin
    contour_custom: vec4<f32>,
    contour_custom_more: vec4<f32>,
    // advanced blending: 1 where the layer mask hides the effects, 1 where the layer has a
    // mask shown (binding 6, the mask as it shows, a stroke being drawn on it in it), 1
    // where the layer's transparency shapes the effects (else the whole canvas rectangle
    // is their shape)
    blending: vec4<f32>,
}

@group(0) @binding(0) var layer_tex: texture_2d<f32>;
// the stroke's distance field (distance.wgsl, jump-flooded before this pass where the
// stroke is on; an unread texture where it is off): binding 7 the nearest paint
// pixel's place, binding 1 the nearest empty one's, packed as there
@group(0) @binding(1) var dist_empty_tex: texture_2d<f32>;
@group(0) @binding(7) var dist_paint_tex: texture_2d<f32>;
@group(0) @binding(2) var clip_tex: texture_2d<f32>;
@group(0) @binding(3) var backdrop_tex: texture_2d<f32>;
@group(0) @binding(6) var mask_tex: texture_2d<f32>;
@group(0) @binding(8) var clip_mask_tex: texture_2d<f32>;
// the grains' sampler (binding 5, repeat and filtered) tiles the custom patterns and
// reads the contour LUT
@group(0) @binding(5) var pattern_sampler: sampler;
@group(0) @binding(10) var stroke_pattern_tex: texture_2d<f32>;
@group(0) @binding(11) var bevel_pattern_tex: texture_2d<f32>;
@group(0) @binding(12) var overlay_pattern_tex: texture_2d<f32>;
@group(0) @binding(13) var contour_tex: texture_2d<f32>;
@group(1) @binding(0) var<uniform> fx: FxUniform;

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

fn alpha_at(p: vec2<i32>) -> f32 {
    let dims = vec2<i32>(textureDimensions(layer_tex));
    let inside = all(p >= vec2<i32>(0)) && all(p < dims);
    var a = select(0.0, textureLoad(layer_tex, clamp(p, vec2<i32>(0), dims - 1), 0).a, inside);
    if (fx.blending.z < 0.5) {
        // transparency doesn't shape the layer: the whole canvas rectangle is its shape
        a = select(0.0, 1.0, inside);
    }
    return a;
}

// The paint's alpha blurred by `sigma`: a centre tap and ten gaussian rings round it at
// 0.3-sigma steps out to three sigma, twelve directions a ring for a narrow blur and
// twenty-four for a wide one (sigma past three), alternate rings turned half a step. Each
// ring's weight is the gaussian's mass in the annulus it stands for — the integral of
// exp(-r*r/2)*r across its band, the tail past the last ring folded into that ring
// instead of dropped — and the centre tap carries its own small disk's mass, so the
// blurred alpha out where a stroke or a precise glow ends sits at a true gaussian's and
// the distance read from it reaches the size asked instead of falling short with a ragged
// rim. The finer ring step (ten rings where six stood) keeps the distance read from
// stepping by ring as the rim crosses a pixel, which showed as teeth along a magnified
// stroke edge. Every tap is a whole-pixel textureLoad and the ring count is fixed, as
// the version that drew on phones had it: filtered reads in a data-dependent branch and
// loop left some phones with a dark, empty canvas on effect-bearing artwork. One return
// at the end, as everywhere in these shaders.
fn blurred_alpha(p: vec2<i32>, sigma: f32) -> f32 {
    // A wide blur (a thick stroke's) steps its rings coarser, six at half sigma where a
    // narrow one takes ten at 0.3 sigma: the rim teeth the finer step cured show when a
    // narrow rim is magnified, while a wide blur's distance field is already smooth at
    // the coarser step, and the taps a pixel pays fall from 240 to 144 — a thick stroke
    // over a lasso fill no longer hitches as the fill lands. The choice is by the
    // uniform sigma alone, every tap still a whole-pixel textureLoad, one return.
    let wide = sigma > 6.0;
    let centre_w = select(0.011187, 0.030767, wide);
    var sum = alpha_at(p) * centre_w;
    var weight = centre_w;
    if (sigma >= 0.35) {
        let count = select(12, 24, sigma > 3.0);
        let rings = select(10, 6, wide);
        let step = select(0.3, 0.5, wide);
        for (var ring = 0; ring < rings; ring++) {
            let at = step + step * f32(ring);
            let lo = at - step * 0.5;
            let hi = at + step * 0.5;
            let tail = select(exp(-0.5 * hi * hi), 0.0, ring == rings - 1);
            let w = (exp(-0.5 * lo * lo) - tail) / f32(count);
            let turn = 3.1415927 / f32(count) * f32(ring % 2);
            for (var i = 0; i < count; i++) {
                let ang = turn + f32(i) * 6.2831853 / f32(count);
                let o = vec2<i32>(round(vec2<f32>(cos(ang), sin(ang)) * sigma * at));
                sum += alpha_at(p + o) * w;
                weight += w;
            }
        }
    }
    return sum / weight;
}

// The standard normal CDF and its inverse: the engine's normal_cdf / normal_quantile, the same
// approximations, so a blurred edge reads as a distance the same way in both.
fn normal_cdf(x: f32) -> f32 {
    let t = 1.0 / (1.0 + 0.2316419 * abs(x));
    let poly = t * (0.31938153 + t * (-0.35656378 + t * (1.78147794 + t * (-1.82125598 + t * 1.33027443))));
    let tail = exp(-0.5 * x * x) / 2.5066283 * poly;
    return select(tail, 1.0 - tail, x >= 0.0);
}

fn normal_quantile(p_in: f32) -> f32 {
    let p = clamp(p_in, 0.000001, 0.999999);
    var q = 0.0;
    if (p < 0.02425) {
        let r = sqrt(-2.0 * log(p));
        q = (((((-0.00778489400243029 * r - 0.322396458041136) * r - 2.40075827716184) * r
            - 2.54973253934373) * r + 4.37466414146497) * r + 2.93816398269878)
            / ((((0.00778469570904146 * r + 0.32246712907004) * r + 2.44513413714396) * r
            + 3.75440866190742) * r + 1.0);
    } else if (p <= 0.97575) {
        let s = p - 0.5;
        let r = s * s;
        q = (((((-39.6968302866538 * r + 220.946098424521) * r - 275.928510446969) * r
            + 138.35775186727) * r - 30.6647980661472) * r + 2.50662827745924) * s
            / (((((-54.4760987982241 * r + 161.585836858041) * r - 155.698979859887) * r
            + 66.80131188772) * r - 13.2806815528857) * r + 1.0);
    } else {
        let r = sqrt(-2.0 * log(1.0 - p));
        q = -(((((-0.00778489400243029 * r - 0.322396458041136) * r - 2.40075827716184) * r
            - 2.54973253934373) * r + 4.37466414146497) * r + 2.93816398269878)
            / ((((0.00778469570904146 * r + 0.32246712907004) * r + 2.44513413714396) * r
            + 3.75440866190742) * r + 1.0);
    }
    return q;
}

// How far outside the paint `p` stands, in pixels (negative inside), read off alpha blurred by
// `sigma`: the engine's distance_from_alpha.
fn distance_from_alpha(a: f32, sigma: f32) -> f32 {
    return -max(sigma, 0.05) * normal_quantile(clamp(a, 0.0005, 0.9995));
}

// A blurred falloff with spread/choke applied as a distance shift: the engine's spread_alpha.
fn spread_alpha(a: f32, size: f32, gain_in: f32) -> f32 {
    let gain = clamp(gain_in, 0.0, 1.0);
    let sigma = max(size * 0.5, 0.05);
    let distance = distance_from_alpha(a, sigma) - gain * size;
    let left = max(sigma * (1.0 - gain), 0.35);
    let spread = clamp(normal_cdf(-distance / left), 0.0, 1.0);
    return select(spread, clamp(a, 0.0, 1.0), gain <= 0.0 || size <= 0.0);
}

fn hash21(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(12.9898, 78.233))) * 43758.547);
}

// A contour preset's curve over a falloff: the engine's contour_curve, the same curves.
fn contour_curve(preset: f32, t_in: f32) -> f32 {
    let t = clamp(t_in, 0.0, 1.0);
    var v = t;
    if (preset > 0.5 && preset < 1.5) {
        v = pow(t, 1.8);
    } else if (preset > 1.5 && preset < 2.5) {
        v = pow(t, 0.55);
    } else if (preset > 2.5 && preset < 3.5) {
        v = t + 0.35 * sin(6.2831853 * t) * (1.0 - t);
    } else if (preset > 3.5 && preset < 4.5) {
        v = t + 0.3 * sin(12.566371 * t) * (1.0 - t);
    } else if (preset > 4.5) {
        v = t * t * (3.0 - 2.0 * t) + 0.18 * sin(3.1415927 * t) * (1.0 - t);
    }
    return clamp(v, 0.0, 1.0);
}

// The contour curve with Photoshop's contour antialiasing: averaged over the falloff a step
// either side (the engine's contour_curve_aa), so a ring contour's crest does not band into
// steps, without flattening the curve towards the plain falloff as a mix would.
fn contour_curve_aa(preset: f32, t: f32, delta: f32) -> f32 {
    let d = clamp(delta, 0.0, 0.25);
    return (contour_curve(preset, t - d) + 2.0 * contour_curve(preset, t) + contour_curve(preset, t + d)) * 0.25;
}

// A contour's own curve (its points, as the LUT row `row` holds them) over a falloff.
fn contour_lut(row: f32, t: f32) -> f32 {
    let uv = vec2<f32>((clamp(t, 0.0, 1.0) * 255.0 + 0.5) / 256.0, (row + 0.5) / 7.0);
    return textureSampleLevel(contour_tex, pattern_sampler, uv, 0.0).r;
}

// A contour over a falloff: its own curve from the LUT where it has one (`custom`), its
// preset's curve otherwise; antialiased the same way either way.
fn contour_of(row: f32, preset: f32, custom: f32, t: f32) -> f32 {
    return select(contour_curve(preset, t), contour_lut(row, t), custom > 0.5);
}

fn contour_of_aa(row: f32, preset: f32, custom: f32, t: f32, delta: f32) -> f32 {
    let d = clamp(delta, 0.0, 0.25);
    return (contour_of(row, preset, custom, t - d) + 2.0 * contour_of(row, preset, custom, t)
        + contour_of(row, preset, custom, t + d)) * 0.25;
}

// A falloff of an effect `size` pixels across, shaped by its spread/choke (a distance shift,
// see spread_alpha), its contour (antialiased where set, over about a pixel of falloff) and
// its noise.
fn shaped(a: f32, gain: f32, contour: f32, row: f32, custom: f32, antialias: f32, noise: f32, p: vec2<i32>, size: f32) -> f32 {
    let v = spread_alpha(a, size, gain);
    var c = contour_of(row, contour, custom, v);
    if (antialias > 0.5) {
        c = contour_of_aa(row, contour, custom, v, clamp(0.75 / max(size, 1.0), 0.02, 0.2));
    }
    let grained = c * (1.0 - clamp(noise, 0.0, 1.0) * (1.0 - hash21(vec2<f32>(p))));
    return clamp(grained, 0.0, 1.0);
}

// A glow's falloff before its range, contour and noise. Softer: the paint's alpha blurred by
// half the radius (a gaussian falloff, its corners rounded by the blur), choke left for
// `shaped` to shift. Precise: the falloff run in pixels of distance from the edge — solid
// through the choked share of the radius, then easing to nothing at the radius — so it keeps
// the paint's shape far closer and ends where the size says. `inner` glows fall from the edge
// inwards (or, source centre, gather towards the middle instead); the choke is spent in the
// profile there, so `shaped` is given none of it (see glow_shaped).
fn glow_falloff(p: vec2<i32>, radius: f32, choke: f32, exact: bool, inner: bool, centre: bool) -> f32 {
    let size = max(radius, 0.0);
    let blurred = blurred_alpha(p, size * 0.5);
    let softer = select(blurred, select(1.0 - blurred, blurred, centre), inner);
    let sigma = max(size * 0.5, 0.75);
    // the distance reading's blur is the softer one's, except at a tiny radius where its
    // sigma is held up: blurred again only there, and only for the precise technique
    var dist_blurred = blurred;
    if (exact && sigma > size * 0.5) {
        dist_blurred = blurred_alpha(p, sigma);
    }
    let distance = distance_from_alpha(dist_blurred, sigma);
    let solid = clamp(choke, 0.0, 1.0) * size;
    let fade = max(size - solid, 1.0);
    var t = 0.0;
    if (!inner) {
        t = clamp(1.0 - max(distance - solid, 0.0) / fade, 0.0, 1.0);
    } else if (centre) {
        t = clamp((-distance - (size - solid)) / fade + 1.0, 0.0, 1.0);
        t = select(t, clamp(-distance / max(size, 1.0), 0.0, 1.0), choke <= 0.0);
    } else {
        t = clamp(1.0 - max(-distance - solid, 0.0) / fade, 0.0, 1.0);
    }
    // eased at both ends, as a falloff that meets the paint and the nothing beyond it
    return select(softer, t * t * (3.0 - 2.0 * t), exact);
}

// A glow's falloff whole: its range moves where the falloff sits, then contour and noise (and,
// softer only, its choke) shape it.
fn glow_shaped(
    p: vec2<i32>,
    radius: f32,
    choke: f32,
    contour: f32,
    row: f32,
    custom: f32,
    antialias: f32,
    noise: f32,
    range: f32,
    exact: bool,
    inner: bool,
    centre: bool,
) -> f32 {
    var a = glow_falloff(p, radius, choke, exact, inner, centre);
    a = pow(clamp(a, 0.0, 1.0), exp2(1.0 - 2.0 * clamp(range, 0.0, 1.0)));
    let gain = select(choke, 0.0, exact);
    return shaped(a, gain, contour, row, custom, antialias, noise, p, radius);
}

// A built-in procedural pattern's value at a canvas pixel: the engine's pattern_value.
fn pattern_value(id: f32, p: vec2<f32>, scale: f32, angle: f32) -> f32 {
    let tile = 24.0 * clamp(scale, 0.01, 10.0);
    let cs = cos(angle);
    let sn = sin(angle);
    let u = (p.x * cs + p.y * sn) / tile;
    let v = (-p.x * sn + p.y * cs) / tile;
    var value = 0.0;
    if (id > 0.5 && id < 1.5) {
        let f = fract(u + v);
        value = max(1.0 - smoothstep(0.44, 0.5, f), smoothstep(0.94, 1.0, f));
    } else if (id > 1.5 && id < 2.5) {
        let f = fract(u + v);
        let g = fract(u - v);
        let line_f = 1.0 - smoothstep(0.1, 0.16, min(f, 1.0 - f));
        let line_g = 1.0 - smoothstep(0.1, 0.16, min(g, 1.0 - g));
        value = max(line_f, line_g);
    } else if (id > 2.5 && id < 3.5) {
        value = select(0.0, 1.0, fract((floor(u) + floor(v)) * 0.5) < 0.5);
    } else if (id > 3.5 && id < 4.5) {
        let row = floor(v * 2.0);
        let offset = select(0.5, 0.0, fract(row * 0.5) < 0.5);
        let fu = fract(u + offset);
        let fv = fract(v * 2.0);
        let mortar = smoothstep(0.0, 0.06, min(fu, 1.0 - fu)) * smoothstep(0.0, 0.1, min(fv, 1.0 - fv));
        value = 0.25 + 0.75 * mortar;
    } else if (id > 4.5) {
        value = hash21(vec2<f32>(floor(u * 4.0), floor(v * 4.0)));
    } else {
        let fu = fract(u) - 0.5;
        let fv = fract(v) - 0.5;
        value = 1.0 - smoothstep(0.3, 0.36, sqrt(fu * fu + fv * fv));
    }
    return clamp(value, 0.0, 1.0);
}

fn pattern_colour(id: f32, p: vec2<f32>, scale: f32, angle: f32) -> vec3<f32> {
    let v = pattern_value(id, p, scale, angle);
    return select(vec3<f32>(v), vec3<f32>(v, v * 0.72, v * 0.6), id > 3.5 && id < 4.5);
}

// A custom pattern picture tiled at canvas pixel `p`: its own size at scale 1, turned by
// `angle` and shifted by `phase`, as straight colour and coverage. Minified, it reads the
// mip level its scale asks for, so a small tile does not shimmer.
fn custom_pattern(tex: texture_2d<f32>, p: vec2<f32>, scale: f32, angle: f32, phase: vec2<f32>) -> vec4<f32> {
    let dims = vec2<f32>(textureDimensions(tex, 0));
    let s = clamp(scale, 0.01, 10.0);
    let d = (p - phase) / s;
    let cs = cos(angle);
    let sn = sin(angle);
    let uv = vec2<f32>((d.x * cs + d.y * sn) / dims.x, (-d.x * sn + d.y * cs) / dims.y);
    let lod = clamp(-log2(s), 0.0, 12.0);
    let premultiplied = textureSampleLevel(tex, pattern_sampler, uv, lod);
    return vec4<f32>(unpremultiply(premultiplied), premultiplied.a);
}

// Where a gradient run stands at `p`: style 0 linear, 1 radial, 2 angle, 3 reflected,
// 4 diamond. Aligned with the layer, the run spans the box round the paint (`bounds`): a
// linear run from one side of the box to the other along its angle, the rest centred on the
// box and sized by it. Unaligned, the box is the canvas and a linear run is centred on it
// instead, as Photoshop centres an unaligned gradient. Scaled about the middle, reversed and
// dithered as set.
fn gradient_t(style: f32, p: vec2<f32>, angle: f32, scale: f32, reverse: f32, align: f32, dither: f32) -> f32 {
    let canvas_box = vec4<f32>(0.0, 0.0, fx.canvas.xy);
    let box = select(canvas_box, fx.bounds, align > 0.5);
    let size = max(box.zw - box.xy, vec2<f32>(1.0));
    let dir = vec2<f32>(cos(angle), -sin(angle));
    let rel = p - (box.xy + size * 0.5);
    var t = 0.0;
    if (style > 0.5 && style < 1.5) {
        t = length(rel) / max(0.5 * length(size), 1.0);
        t = t / max(scale, 0.01);
    } else if (style > 1.5 && style < 2.5) {
        t = fract((atan2(-rel.y, rel.x) - angle) / 6.2831853);
    } else if (style > 3.5) {
        let q = vec2<f32>(dot(rel, dir), dot(rel, vec2<f32>(-dir.y, dir.x)));
        t = (abs(q.x) + abs(q.y)) / max(0.5 * max(size.x, size.y), 1.0);
        t = t / max(scale, 0.01);
    } else {
        if (align > 0.5) {
            let along = dot(p - box.xy, dir);
            let least = min(0.0, min(size.x * dir.x, min(size.y * dir.y, size.x * dir.x + size.y * dir.y)));
            let span = max(size.x * abs(dir.x) + size.y * abs(dir.y), 1.0);
            t = (along - least) / span;
        } else {
            t = 0.5 + dot(rel, dir) / max(max(size.x, size.y), 1.0);
        }
        t = 0.5 + (t - 0.5) / max(scale, 0.01);
        if (style > 2.5 && style < 3.5) {
            t = abs(t - 0.5) * 2.0;
        }
    }
    t = select(t, 1.0 - t, reverse > 0.5);
    t = t + select(0.0, (hash21(p) - 0.5) * 0.004, dither > 0.5);
    return clamp(t, 0.0, 1.0);
}

// The stroke's fill at `p`, straight colour and coverage: its colour, its gradient
// (aligned with the layer, as Photoshop's stroke gradient is), or its pattern (a custom
// picture's own alpha thins the stroke where the picture is clear).
fn stroke_colour(p: vec2<i32>) -> vec4<f32> {
    var colour = vec4<f32>(fx.stroke.rgb, 1.0);
    if (fx.stroke_fill.x > 0.5 && fx.stroke_fill.x < 1.5) {
        let t = gradient_t(0.0, vec2<f32>(p), fx.stroke_fill.y, fx.stroke_fill.z, fx.stroke_fill.w, 1.0, 0.0);
        colour = vec4<f32>(mix(fx.stroke_gradient_a.rgb, fx.stroke_gradient_b.rgb, t), 1.0);
    } else if (fx.stroke_fill.x > 1.5) {
        if (fx.pattern_stroke.x > 0.5) {
            colour = custom_pattern(stroke_pattern_tex, vec2<f32>(p), fx.stroke_gradient_b.a,
                fx.pattern_stroke.y, fx.pattern_stroke.zw);
        } else {
            colour = vec4<f32>(pattern_colour(fx.stroke_gradient_a.a,
                vec2<f32>(p) - fx.pattern_stroke.zw, fx.stroke_gradient_b.a, fx.pattern_stroke.y), 1.0);
        }
    }
    return colour;
}

// The stroke's coverage `reach` pixels out from the paint's edge (outside), or that far in
// from it (inside, as a share of the paint there): the true distance from the edge (the
// jump-flooded field), so the band is the width asked and its rim antialiased on a smooth
// ramp a little over a pixel wide.
fn seed_at(tex: texture_2d<f32>, p: vec2<i32>) -> vec2<i32> {
    let b = vec4<i32>(round(textureLoad(tex, p / max(i32(fx.phase.y), 1), 0) * 255.0));
    return vec2<i32>(b.x + b.y * 256, b.z + b.w * 256);
}

// How far `p` stands from the paint's edge, signed (negative inside the paint), from
// the jump-flooded nearest paint and empty pixels: the true distance, where reading
// a blurred alpha back as one wobbled along the rim and notched convex tips. Half a
// pixel comes off, the seeds being pixel centres and the edge the alpha's halfway
// contour between them. No seed that way (a canvas all paint, or all empty) stands
// far off.
fn edge_distance(p: vec2<i32>) -> f32 {
    let paint_seed = seed_at(dist_paint_tex, p);
    let empty_seed = seed_at(dist_empty_tex, p);
    let to_paint = select(length(vec2<f32>(paint_seed - p)) - 0.5, 1.0e5, paint_seed.x >= 65535);
    let to_empty = select(length(vec2<f32>(empty_seed - p)) - 0.5, 1.0e5, empty_seed.x >= 65535);
    let a = alpha_at(p);
    let d = select(to_paint, -to_empty, a > 0.5);
    // within a pixel of the edge, the antialiased alpha itself says where the edge crosses
    // the pixel (0.5 - a for a straight edge): the seeds are binarised at alpha 0.5, so
    // without this the band's inner edge stair-stepped on the fringe and its visible width
    // varied by about a pixel with the edge's angle
    let w = clamp(1.0 - abs(d), 0.0, 1.0);
    return mix(d, 0.5 - a, w * 0.5);
}

fn stroke_coverage(p: vec2<i32>, reach: f32, inside: bool) -> f32 {
    let distance = edge_distance(p);
    let signed = select(distance, -distance, inside);
    let t = clamp((reach - signed) / 1.6 + 0.5, 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// The bevel's height at `q`. Smooth: the paint's alpha blurred by its size and soften.
// Chisel hard: a straight ramp in pixels of distance from the edge, flat-topped where it
// reaches the top a size in, as Photoshop's chisel cuts; chisel soft the same ramp eased.
// Pillow emboss (style 3) ridges the height at the edge, so it slopes down both into the
// paint and out of it. Stroke emboss (style 4) ridges it along the middle of the stroke's
// band instead. Then the contour sub-item remaps it and the texture sub-item grains it.
fn bevel_height(q: vec2<i32>) -> f32 {
    let size = max(fx.bevel_at.x, 1.0);
    let sigma = size * 0.5 + fx.bevel_more.w * 0.5;
    let a = blurred_alpha(q, sigma);
    var h = a;
    if (fx.bevel_more.x > 3.5) {
        let distance = distance_from_alpha(a, sigma);
        let half = fx.stroke_at.x * 0.5;
        var middle = 0.0;
        if (fx.stroke_at.w < 0.5) {
            middle = half;
        } else if (fx.stroke_at.w > 1.5) {
            middle = 0.0;
        } else {
            middle = -half;
        }
        let across = clamp((distance - middle) / size, -1.0, 1.0);
        h = 0.5 + 0.5 * cos(3.1415927 * across);
    } else if (fx.bevel_more.y > 0.5) {
        let ramp = clamp(0.5 - distance_from_alpha(a, sigma) / size, 0.0, 1.0);
        h = select(ramp * ramp * (3.0 - 2.0 * ramp), ramp, fx.bevel_more.y < 1.5);
    }
    if (fx.bevel_more.x > 2.5 && fx.bevel_more.x < 3.5) {
        h = 1.0 - abs(2.0 * h - 1.0);
    }
    if (fx.bevel_contour.y > 0.5) {
        h = mix(h, contour_of(5.0, fx.bevel_contour.z, fx.contour_custom_more.y, h),
            clamp(fx.bevel_contour.w, 0.0, 1.0));
    }
    if (fx.bevel_texture.x > 0.5) {
        var grain = 0.0;
        if (fx.pattern_bevel.x > 0.5) {
            // the picture's light grains the height, its clear parts leaving it alone
            let texel = custom_pattern(bevel_pattern_tex, vec2<f32>(q), fx.bevel_texture.z,
                fx.pattern_bevel.y, fx.pattern_bevel.zw);
            grain = (dot(texel.rgb, vec3<f32>(0.299, 0.587, 0.114)) - 0.5) * texel.a;
        } else {
            grain = pattern_value(fx.bevel_texture.y, vec2<f32>(q) - fx.pattern_bevel.zw,
                fx.bevel_texture.z, fx.pattern_bevel.y) - 0.5;
        }
        grain = grain * select(1.0, -1.0, fx.bevel_texture_more.x > 0.5);
        h = clamp(h + grain * fx.bevel_texture.w * 0.5, 0.0, 1.0);
    }
    return h;
}

// The bevel's shade at `p`: signed, its size the highlight's or shadow's strength before
// their opacities. The height's slope against the light, by the depth and the altitude (a
// low light rakes, a high one flattens), through the gloss contour.
fn bevel_shade(p: vec2<i32>) -> f32 {
    let gx = bevel_height(p + vec2<i32>(1, 0)) - bevel_height(p - vec2<i32>(1, 0));
    let gy = bevel_height(p + vec2<i32>(0, 1)) - bevel_height(p - vec2<i32>(0, 1));
    var light = vec2<f32>(cos(fx.bevel_at.z), -sin(fx.bevel_at.z));
    light = light * select(-1.0, 1.0, fx.bevel_more.z > 0.5);
    let altitude = cos(fx.bevel_light.x * 0.017453292) / 0.8660254;
    // a pillow's ridge slopes twice as steep as the height it ridges, a stroke emboss's
    // cosine ridge about pi/2 as steep: taken back out, so the depth means the same
    var steep = 1.0;
    if (fx.bevel_more.x > 2.5 && fx.bevel_more.x < 3.5) {
        steep = 0.5;
    } else if (fx.bevel_more.x > 3.5) {
        steep = 0.6366198;
    }
    let shade = -(gx * light.x + gy * light.y) * max(fx.bevel_at.x, 1.0) * fx.bevel_at.y * 2.0 * altitude * steep;
    var mag = contour_of(4.0, fx.bevel_light.y, fx.contour_custom_more.x, clamp(abs(shade), 0.0, 1.0));
    // the linear preset leaves the shade as it is; a custom curve is applied even so
    mag = select(mag, abs(shade), fx.bevel_light.y < 0.5 && fx.contour_custom_more.x < 0.5);
    if (fx.bevel_light.z > 0.5 && (fx.bevel_light.y > 0.5 || fx.contour_custom_more.x > 0.5)) {
        mag = contour_of_aa(4.0, fx.bevel_light.y, fx.contour_custom_more.x, clamp(abs(shade), 0.0, 1.0),
            clamp(1.0 / max(fx.bevel_at.x, 1.0), 0.02, 0.15));
    }
    return sign(shade) * mag;
}

// `under` with a flat colour of coverage `cover` laid over it by blend mode `mode`,
// premultiplied (blend is blend.wgsl's).
fn over_blended(under: vec4<f32>, colour: vec3<f32>, cover: f32, mode: f32) -> vec4<f32> {
    let a = clamp(cover, 0.0, 1.0);
    return blend(under, vec4<f32>(colour * a, a), u32(mode + 0.5));
}

// How much of the layer shows at `p` for the outer pass: its mask, and the base it is clipped
// to (through that base's own mask where set), as the composite's layer_color has them. Atop
// a base in a clipping group is the pass's own doing (the backdrop's alpha kept), not a scale.
fn outer_shown(p: vec2<i32>) -> f32 {
    let flags = fx.phase.w;
    var shown = 1.0;
    if (flags - floor(flags / 2.0) * 2.0 > 0.5) {
        shown = shown * clamp(dot(textureLoad(mask_tex, p, 0).rgb, vec3<f32>(0.299, 0.587, 0.114)), 0.0, 1.0);
    }
    if (floor(flags / 2.0) - floor(flags / 4.0) * 2.0 > 0.5) {
        var base = textureLoad(clip_tex, p, 0).a;
        if (flags >= 8.0) {
            base = base * clamp(dot(textureLoad(clip_mask_tex, p, 0).rgb, vec3<f32>(0.299, 0.587, 0.114)), 0.0, 1.0);
        }
        shown = shown * base;
    }
    return shown;
}

// The outer effects over what is below the layer, back to front, each by its own blend mode.
fn tinted(colour: vec3<f32>) -> vec3<f32> {
    return mix(colour, fx.tint.rgb, fx.tint.a);
}

fn outer_picture(p: vec2<i32>, cover: f32) -> vec4<f32> {
    let backdrop = textureLoad(backdrop_tex, p, 0);
    let atop = floor(fx.phase.w / 4.0) - floor(fx.phase.w / 8.0) * 2.0 > 0.5;
    var out = select(backdrop, vec4<f32>(unpremultiply(backdrop), 1.0), atop);
    let shown = outer_shown(p) * clamp(fx.phase.z, 0.0, 1.0);
    if (shown > 0.0 && fx.drop_shadow_at.w > 0.5) {
        let at = p - vec2<i32>(round(fx.drop_shadow_at.xy));
        let a = shaped(blurred_alpha(at, fx.drop_shadow_at.z * 0.5), fx.drop_shadow_more.y,
            fx.drop_shadow_more.z, 0.0, fx.contour_custom.x, fx.drop_shadow_more.w,
            fx.drop_shadow_noise.x, p, fx.drop_shadow_at.z);
        out = over_blended(out, tinted(fx.drop_shadow.rgb), a * fx.drop_shadow.a * shown, fx.drop_shadow_more.x);
    }
    if (shown > 0.0 && fx.outer_glow_at.y > 0.5) {
        let a = glow_shaped(p, fx.outer_glow_at.x, fx.outer_glow_at.w, fx.outer_glow_more.x,
            2.0, fx.contour_custom.z,
            fx.outer_glow_more.y, fx.outer_glow_more.z, fx.outer_glow_more.w,
            fx.outer_glow_fill.y > 0.5, false, false);
        var colour = fx.outer_glow.rgb;
        if (fx.outer_glow_fill.z > 0.5) {
            let t = clamp(1.0 - a + (hash21(vec2<f32>(p)) - 0.5) * fx.outer_glow_fill.x, 0.0, 1.0);
            colour = mix(fx.outer_glow.rgb, fx.outer_glow_b.rgb, t);
        }
        out = over_blended(out, tinted(colour), a * fx.outer_glow.a * shown, fx.outer_glow_at.z);
    }
    if (shown > 0.0 && cover < 0.999 && fx.bevel_at.w > 0.5
        && (fx.bevel_more.x < 0.5 || (fx.bevel_more.x > 1.5 && fx.bevel_more.x < 3.5))) {
        // outer bevel, emboss and pillow emboss show outside the paint too
        let shade = bevel_shade(p);
        if (shade > 0.0) {
            let a = shade * fx.bevel_highlight.a * (1.0 - cover) * shown;
            out = over_blended(out, tinted(fx.bevel_highlight.rgb), a, fx.bevel_light.w);
        } else {
            let a = -shade * fx.bevel_shadow.a * (1.0 - cover) * shown;
            out = over_blended(out, tinted(fx.bevel_shadow.rgb), a, fx.bevel_contour.x);
        }
    }
    if (shown > 0.0 && fx.stroke_at.y > 0.5 && fx.stroke_at.x > 0.0
        && (fx.stroke_at.w < 0.5 || fx.stroke_at.w > 1.5)) {
        // outside whole, or the outside half of a centred stroke (inside shows over the fill)
        let reach = select(fx.stroke_at.x, fx.stroke_at.x * 0.5, fx.stroke_at.w > 1.5);
        let fill = stroke_colour(p);
        let a = stroke_coverage(p, reach, false) * fx.stroke.a * fill.a * shown;
        out = over_blended(out, tinted(fill.rgb), a, fx.stroke_at.z);
    }
    if (atop) {
        out = vec4<f32>(out.rgb * backdrop.a, backdrop.a);
    }
    return out;
}

// The paint with its inner effects, premultiplied: the fill faded by the fill opacity, the
// effects at their own strength over it, clipped to the paint. The layer mask (binding 6,
// where blending.y says one shows): hiding the effects (blending.x), the paint is masked
// first and the effects are figured on the masked paint, the picture then showing through
// the mask already, so the composite lays it down unmasked; not hiding them, the effects
// are figured on the paint as it is and show through the mask, only the fill masked. Where
// transparency doesn't shape the layer (blending.z off), the effects' shape is the whole
// canvas rectangle (alpha_at, and shape_cover here) while the fill still shows only where
// the paint is.
fn inner_picture(p: vec2<i32>, paint_in: vec4<f32>) -> vec4<f32> {
    var mask = 1.0;
    if (fx.blending.y > 0.5) {
        mask = clamp(dot(textureLoad(mask_tex, p, 0).rgb, vec3<f32>(0.299, 0.587, 0.114)), 0.0, 1.0);
    }
    let hides = fx.blending.x > 0.5;
    var paint = paint_in;
    if (hides) {
        paint = paint * mask;
    }
    let cover = paint.a;
    var shape_cover = cover;
    if (fx.blending.z < 0.5) {
        shape_cover = select(1.0, mask, hides);
    }
    var straight = unpremultiply(paint_in);
    var effect_alpha = 0.0;
    if (shape_cover > 0.0) {
        if (fx.pattern_overlay.x > 0.5) {
            var colour = pattern_colour(fx.pattern_overlay.z,
                vec2<f32>(p) - fx.pattern_overlay_more.yz, fx.pattern_overlay.w, fx.pattern_overlay_at.y);
            var coverage = 1.0;
            if (fx.pattern_overlay_more.x > 0.5) {
                let texel = custom_pattern(overlay_pattern_tex, vec2<f32>(p), fx.pattern_overlay.w,
                    fx.pattern_overlay_at.y, fx.pattern_overlay_more.yz);
                colour = texel.rgb;
                coverage = texel.a;
            }
            let amount = fx.pattern_overlay_at.x * shape_cover * coverage;
            straight = mix(straight, blend_rgb(straight, colour, u32(fx.pattern_overlay.y + 0.5)), amount);
            effect_alpha = max(effect_alpha, amount);
        }
        if (fx.gradient_at.x > 0.5) {
            let t = gradient_t(fx.gradient_at.z, vec2<f32>(p), fx.gradient_b.a, fx.gradient_at.w, fx.gradient_more.x, fx.gradient_more.z, fx.gradient_more.y);
            let colour = mix(fx.gradient_a.rgb, fx.gradient_b.rgb, t);
            let amount = fx.gradient_a.a * shape_cover;
            straight = mix(straight, blend_rgb(straight, colour, u32(fx.gradient_at.y + 0.5)), amount);
            effect_alpha = max(effect_alpha, amount);
        }
        if (fx.colour_overlay.a > 0.0) {
            let amount = fx.colour_overlay.a * shape_cover;
            straight = mix(straight, blend_rgb(straight, fx.colour_overlay.rgb, u32(fx.colour_overlay_more.x + 0.5)), amount);
            effect_alpha = max(effect_alpha, amount);
        }
        if (fx.satin_at.x > 0.5) {
            let dir = vec2<f32>(cos(fx.satin_at.z), -sin(fx.satin_at.z)) * fx.satin_at.w;
            let off = vec2<i32>(round(dir));
            let b1 = blurred_alpha(p + off, fx.satin_more.x * 0.5);
            let b2 = blurred_alpha(p - off, fx.satin_more.x * 0.5);
            // where one offset copy of the paint covers and the other doesn't: the band
            // Photoshop's satin shows, saturating where the copies only half cover (a small
            // shape's middle) as a plain difference of the two does not
            var prof = clamp(2.0 * (b1 * (1.0 - b2) + b2 * (1.0 - b1)), 0.0, 1.0);
            prof = select(prof, 1.0 - prof, fx.satin_more.w > 0.5);
            var c = contour_of(6.0, fx.satin_more.y, fx.contour_custom_more.z, prof);
            if (fx.satin_more.z > 0.5) {
                c = contour_of_aa(6.0, fx.satin_more.y, fx.contour_custom_more.z, prof,
                    clamp(0.75 / max(fx.satin_more.x, 1.0), 0.02, 0.2));
            }
            let amount = fx.satin.a * c * shape_cover;
            straight = mix(straight, blend_rgb(straight, fx.satin.rgb, u32(fx.satin_at.y + 0.5)), amount);
            effect_alpha = max(effect_alpha, amount);
        }
        if (fx.bevel_at.w > 0.5 && fx.bevel_more.x > 0.5) {
            let shade = bevel_shade(p);
            if (shade > 0.0) {
                let amount = min(shade * fx.bevel_highlight.a, 1.0) * shape_cover;
                straight = mix(straight, blend_rgb(straight, fx.bevel_highlight.rgb, u32(fx.bevel_light.w + 0.5)), amount);
                effect_alpha = max(effect_alpha, amount);
            } else {
                let amount = min(-shade * fx.bevel_shadow.a, 1.0) * shape_cover;
                straight = mix(straight, blend_rgb(straight, fx.bevel_shadow.rgb, u32(fx.bevel_contour.x + 0.5)), amount);
                effect_alpha = max(effect_alpha, amount);
            }
        }
        if (fx.inner_glow_at.y > 0.5) {
            let a = glow_shaped(p, fx.inner_glow_at.x, fx.inner_glow_at.w, fx.inner_glow_more.x,
                3.0, fx.contour_custom.w,
                fx.inner_glow_more.y, fx.inner_glow_more.z, fx.inner_glow_more.w,
                fx.inner_glow_fill.y > 0.5, true, fx.inner_glow_fill.w > 0.5);
            var colour = fx.inner_glow.rgb;
            if (fx.inner_glow_fill.z > 0.5) {
                let t = clamp(1.0 - a + (hash21(vec2<f32>(p)) - 0.5) * fx.inner_glow_fill.x, 0.0, 1.0);
                colour = mix(fx.inner_glow.rgb, fx.inner_glow_b.rgb, t);
            }
            let amount = fx.inner_glow.a * a * shape_cover;
            straight = mix(straight, blend_rgb(straight, colour, u32(fx.inner_glow_at.z + 0.5)), amount);
            effect_alpha = max(effect_alpha, amount);
        }
        if (fx.inner_shadow_at.w > 0.5) {
            let at = p - vec2<i32>(round(fx.inner_shadow_at.xy));
            let a = shaped(1.0 - blurred_alpha(at, fx.inner_shadow_at.z * 0.5), fx.inner_shadow_more.y,
                fx.inner_shadow_more.z, 1.0, fx.contour_custom.y, fx.inner_shadow_more.w,
                fx.inner_shadow_noise.x, p, fx.inner_shadow_at.z);
            let amount = fx.inner_shadow.a * a * shape_cover;
            straight = mix(straight, blend_rgb(straight, fx.inner_shadow.rgb, u32(fx.inner_shadow_more.x + 0.5)), amount);
            effect_alpha = max(effect_alpha, amount);
        }
        if (fx.stroke_at.y > 0.5 && fx.stroke_at.x > 0.0 && fx.stroke_at.w > 0.5) {
            // inside whole, or the inside half of a centred stroke: the band within reach of
            // the edge, as much of the paint as stands there
            let reach = select(fx.stroke_at.x, fx.stroke_at.x * 0.5, fx.stroke_at.w > 1.5);
            let band = shape_cover * stroke_coverage(p, reach, true);
            let fill = stroke_colour(p);
            let amount = clamp(band * fx.stroke.a * fill.a, 0.0, 1.0);
            straight = mix(straight, blend_rgb(straight, fill.rgb, u32(fx.stroke_at.z + 0.5)), amount);
            effect_alpha = max(effect_alpha, amount);
        }
    }
    // the fill at its opacity (masked, unless the mask already masked the paint above),
    // or as much as the effects themselves cover where that is more: an effect keeps its
    // strength as the fill fades, and shows through the mask where the mask doesn't hide it
    let fill_mask = select(mask, 1.0, hides);
    let fill_alpha = max(cover * clamp(fx.canvas.z, 0.0, 1.0) * fill_mask,
        min(shape_cover, effect_alpha));
    return vec4<f32>(straight * fill_alpha, fill_alpha);
}

@fragment
fn fs_fx(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(pos.xy);
    let paint = textureLoad(layer_tex, p, 0);
    var out = vec4<f32>(0.0);
    if (fx.phase.x > 0.5) {
        out = outer_picture(p, select(paint.a, 1.0, fx.blending.z < 0.5));
    } else {
        out = inner_picture(p, paint);
    }
    return out;
}
