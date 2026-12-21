// Levels, as a filter layer: Photoshop's input shadow/midtone/highlight and output
// shadow/highlight, on the whole picture (channel 0) or one colour channel (1 red,
// 2 green, 3 blue). Values are in Photoshop's own units: 0..255 and gamma.

fn fl_level(x: f32, in_shadow: f32, in_highlight: f32, gamma: f32, out_shadow: f32, out_highlight: f32) -> f32 {
    let span = max(in_highlight - in_shadow, 1.0 / 255.0);
    var t = clamp((x - in_shadow) / span, 0.0, 1.0);
    t = pow(t, 1.0 / max(gamma, 0.01));
    return clamp(out_shadow + (out_highlight - out_shadow) * t, 0.0, 1.0);
}

fn pixel(colour: vec4<f32>, at: vec2<f32>) -> vec4<f32> {
    let in_shadow = v.input_shadow / 255.0;
    let in_highlight = v.input_highlight / 255.0;
    let out_shadow = v.output_shadow / 255.0;
    let out_highlight = v.output_highlight / 255.0;
    var c = colour.rgb;
    let channel = i32(round(v.channel));
    if (channel == 0 || channel == 1) {
        c.r = fl_level(c.r, in_shadow, in_highlight, v.midtone, out_shadow, out_highlight);
    }
    if (channel == 0 || channel == 2) {
        c.g = fl_level(c.g, in_shadow, in_highlight, v.midtone, out_shadow, out_highlight);
    }
    if (channel == 0 || channel == 3) {
        c.b = fl_level(c.b, in_shadow, in_highlight, v.midtone, out_shadow, out_highlight);
    }
    return vec4<f32>(c, colour.a);
}
