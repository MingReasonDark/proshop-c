// Hue/Saturation, as a filter layer: Photoshop's merged adjustment — hue shift in
// degrees, saturation and lightness in percent, and Colorize, which lays one hue
// over the picture's own lightness. Worked in HSL, as Photoshop does.

fn fl_hsl(c: vec3<f32>) -> vec3<f32> {
    let hi = max(c.r, max(c.g, c.b));
    let lo = min(c.r, min(c.g, c.b));
    let d = hi - lo;
    let l = (hi + lo) * 0.5;
    var h = 0.0;
    var s = 0.0;
    if (d > 0.0) {
        if (hi == c.r) {
            h = (c.g - c.b) / d;
        } else if (hi == c.g) {
            h = 2.0 + (c.b - c.r) / d;
        } else {
            h = 4.0 + (c.r - c.g) / d;
        }
        h = fract(h / 6.0);
        s = select(d / (2.0 - hi - lo), d / (hi + lo), l < 0.5);
    }
    return vec3<f32>(h, s, l);
}

fn fl_from_hsl(hsl: vec3<f32>) -> vec3<f32> {
    let chroma = (1.0 - abs(2.0 * hsl.z - 1.0)) * hsl.y;
    let x = chroma * (1.0 - abs(fract(hsl.x * 6.0) * 2.0 - 1.0));
    let m = hsl.z - chroma * 0.5;
    let sector = i32(floor(fract(hsl.x) * 6.0)) % 6;
    var rgb = vec3<f32>(0.0);
    if (sector == 0) {
        rgb = vec3<f32>(chroma, x, 0.0);
    } else if (sector == 1) {
        rgb = vec3<f32>(x, chroma, 0.0);
    } else if (sector == 2) {
        rgb = vec3<f32>(0.0, chroma, x);
    } else if (sector == 3) {
        rgb = vec3<f32>(0.0, x, chroma);
    } else if (sector == 4) {
        rgb = vec3<f32>(x, 0.0, chroma);
    } else {
        rgb = vec3<f32>(chroma, 0.0, x);
    }
    return rgb + m;
}

fn fl_lightness(l: f32, amount: f32) -> f32 {
    // amount -1..1: toward black below, toward white above, as Photoshop's slider runs
    return clamp(select(l + amount * l, l + amount * (1.0 - l), amount > 0.0), 0.0, 1.0);
}

fn pixel(colour: vec4<f32>, at: vec2<f32>) -> vec4<f32> {
    var hsl = fl_hsl(colour.rgb);
    if (v.colorize > 0.5) {
        hsl.x = fract(v.hue / 360.0);
        hsl.y = clamp((v.saturation + 100.0) / 200.0, 0.0, 1.0);
    } else {
        hsl.x = fract(hsl.x + v.hue / 360.0);
        hsl.y = clamp(hsl.y * (1.0 + v.saturation / 100.0), 0.0, 1.0);
    }
    hsl.z = fl_lightness(hsl.z, v.lightness / 100.0);
    return vec4<f32>(fl_from_hsl(hsl), colour.a);
}
