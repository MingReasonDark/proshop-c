//! Layer effects (the fx panel) on a real GPU (skipped where the machine has none): the outer
//! effects blended onto what is below the layer by their own modes, gradients aligned with
//! the layer's paint, and a stroke being drawn showing its effects as it goes.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use procraft_engine::document::{BlendMode, Document};
use procraft_engine::fx::LayerFx;
use procraft_engine::geom::Vec2;
use procraft_engine::stroke::Stamp;
use procraft_gpu::{Canvas, Gpu, StrokeStyle, StrokeTool};

const SIDE: u32 = 128;

fn gpu() -> Option<Gpu> {
    match Gpu::headless() {
        Ok(g) => Some(g),
        Err(e) => {
            eprintln!("skipped: {e}");
            None
        }
    }
}

/// Fails the test if the GPU reported validation errors by its end.
struct NoErrors<'a>(&'a Gpu);

impl Drop for NoErrors<'_> {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert_eq!(self.0.errors(), 0, "GPU validation errors");
        }
    }
}

fn pixel(px: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * SIDE + x) * 4) as usize;
    [px[i], px[i + 1], px[i + 2], px[i + 3]]
}

/// A square of `colour` from (x0, y0) to (x1, y1) over transparency, premultiplied.
fn square(x0: u32, y0: u32, x1: u32, y1: u32, colour: [u8; 4]) -> Vec<u8> {
    let mut px = vec![0u8; (SIDE * SIDE * 4) as usize];
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * SIDE + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&colour);
        }
    }
    px
}

/// A canvas over a background of [0.8, 0.4, 0.2] with a white square (44..84)² on its one
/// layer, carrying `fx`, composited.
fn shown(gpu: &Gpu, fx: LayerFx) -> Vec<u8> {
    shown_paint(gpu, fx, [255, 255, 255, 255])
}

/// As [`shown`], the square painted `colour` instead of white.
fn shown_paint(gpu: &Gpu, fx: LayerFx, colour: [u8; 4]) -> Vec<u8> {
    let mut doc = Document::new(SIDE, SIDE);
    doc.background = [0.8, 0.4, 0.2];
    let layer = doc.current();
    doc.set_layer_fx(layer, Some(fx));
    let mut canvas = Canvas::new(gpu, &doc).unwrap();
    canvas.put_layer(layer, square(44, 44, 84, 84, colour));
    canvas.render(gpu, &mut doc, None);
    // the box round the paint found exactly once nothing is queued, and composited again
    canvas.render(gpu, &mut doc, None);
    canvas.read_composite(gpu).unwrap()
}

/// A red drop shadow 16px to the right, multiply at full: over the background it multiplies
/// (red kept, green and blue gone), where drawn over transparency and laid over it would be
/// plain red.
fn red_shadow() -> LayerFx {
    let mut fx = LayerFx::default();
    fx.drop_shadow.on = true;
    fx.drop_shadow.color = [1.0, 0.0, 0.0];
    fx.drop_shadow.opacity = 1.0;
    fx.drop_shadow.blend = 1;
    fx.drop_shadow.angle = 180.0;
    fx.drop_shadow.distance = 16.0;
    fx.drop_shadow.blur = 2.0;
    fx
}

#[test]
fn a_multiply_shadow_multiplies_what_is_below() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    let px = shown(&gpu, red_shadow());
    // in the shadow, right of the square: the background multiplied by red
    let shadow = pixel(&px, 92, 64);
    assert!(shadow[0] > 180 && shadow[0] < 225, "red kept: {shadow:?}");
    assert!(shadow[1] < 25 && shadow[2] < 25, "green and blue multiplied away: {shadow:?}");
    // the square itself, and the background clear of the shadow
    assert_eq!(pixel(&px, 64, 64), [255, 255, 255, 255]);
    let bg = pixel(&px, 10, 64);
    assert!(bg[0] > 190 && bg[1] > 85 && bg[1] < 120, "background: {bg:?}");
}

#[test]
fn a_screen_glow_of_black_leaves_what_is_below() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    let mut fx = LayerFx::default();
    fx.outer_glow.on = true;
    fx.outer_glow.color = [0.0; 3];
    fx.outer_glow.opacity = 1.0;
    fx.outer_glow.blend = 7;
    fx.outer_glow.radius = 16.0;
    let px = shown(&gpu, fx);
    // just right of the square, in the glow: screen with black is the background as it was,
    // where the glow laid over it normally would darken it towards black
    let glow = pixel(&px, 88, 64);
    assert!(glow[0] > 190 && glow[1] > 85, "background through a black screen glow: {glow:?}");
}

#[test]
fn the_layers_blend_mode_and_opacity_leave_the_shadow_to_its_own() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    // the layer screens, its shadow still multiplies
    let mut doc = Document::new(SIDE, SIDE);
    doc.background = [0.8, 0.4, 0.2];
    let layer = doc.current();
    doc.set_layer_fx(layer, Some(red_shadow()));
    doc.set_blend(layer, BlendMode::Screen);
    let mut canvas = Canvas::new(&gpu, &doc).unwrap();
    canvas.put_layer(layer, square(44, 44, 84, 84, [255, 255, 255, 255]));
    canvas.render(&gpu, &mut doc, None);
    canvas.render(&gpu, &mut doc, None);
    let px = canvas.read_composite(&gpu).unwrap();
    let shadow = pixel(&px, 92, 64);
    assert!(shadow[1] < 25, "shadow multiplied, not screened: {shadow:?}");
    assert_eq!(pixel(&px, 64, 64), [255, 255, 255, 255], "the paint screened");

    // half opacity fades the shadow with the layer
    let mut doc = Document::new(SIDE, SIDE);
    doc.background = [0.8, 0.4, 0.2];
    let layer = doc.current();
    doc.set_layer_fx(layer, Some(red_shadow()));
    doc.set_opacity(layer, 0.5);
    let mut canvas = Canvas::new(&gpu, &doc).unwrap();
    canvas.put_layer(layer, square(44, 44, 84, 84, [255, 255, 255, 255]));
    canvas.render(&gpu, &mut doc, None);
    canvas.render(&gpu, &mut doc, None);
    let px = canvas.read_composite(&gpu).unwrap();
    let shadow = pixel(&px, 92, 64);
    assert!(shadow[1] > 35 && shadow[1] < 70, "half-strength multiply: {shadow:?}");
}

#[test]
fn a_gradient_aligned_with_the_layer_runs_across_its_paint() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    let gradient = |align: bool| {
        let mut fx = LayerFx::default();
        fx.gradient_overlay.on = true;
        fx.gradient_overlay.color_a = [0.0; 3];
        fx.gradient_overlay.color_b = [1.0; 3];
        fx.gradient_overlay.angle = 0.0;
        fx.gradient_overlay.align_layer = align;
        fx
    };
    // a white square at the right (80..120): aligned, its left edge is the gradient's start
    let shown_at = |align: bool| {
        let mut doc = Document::new(SIDE, SIDE);
        doc.background = [0.8, 0.4, 0.2];
        let layer = doc.current();
        doc.set_layer_fx(layer, Some(gradient(align)));
        let mut canvas = Canvas::new(&gpu, &doc).unwrap();
        canvas.put_layer(layer, square(80, 44, 120, 84, [255, 255, 255, 255]));
        canvas.render(&gpu, &mut doc, None);
        canvas.render(&gpu, &mut doc, None);
        canvas.read_composite(&gpu).unwrap()
    };
    let aligned = shown_at(true);
    assert!(pixel(&aligned, 82, 64)[0] < 45, "left edge dark: {:?}", pixel(&aligned, 82, 64));
    assert!(pixel(&aligned, 118, 64)[0] > 210, "right edge bright: {:?}", pixel(&aligned, 118, 64));
    let unaligned = shown_at(false);
    assert!(
        pixel(&unaligned, 82, 64)[0] > 110,
        "unaligned runs across the canvas: {:?}",
        pixel(&unaligned, 82, 64)
    );
}

#[test]
fn a_stroke_being_drawn_shows_its_effects() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    let mut doc = Document::new(SIDE, SIDE);
    doc.background = [0.8, 0.4, 0.2];
    let layer = doc.current();
    doc.set_layer_fx(layer, Some(red_shadow()));
    let mut canvas = Canvas::new(&gpu, &doc).unwrap();
    canvas.render(&gpu, &mut doc, None);
    canvas.begin_stroke(layer, StrokeStyle::new(StrokeTool::Paint, [0.0; 3], 1.0));
    canvas.add_stamps(&[Stamp::round(Vec2::new(64.0, 64.0), 8.0, 1.0)]);
    canvas.render(&gpu, &mut doc, None);
    let px = canvas.read_composite(&gpu).unwrap();
    assert_eq!(pixel(&px, 64, 64), [0, 0, 0, 255], "the stroke itself");
    // its shadow, 16px right of the stroke, before the stroke has landed
    let shadow = pixel(&px, 84, 64);
    assert!(shadow[1] < 60, "the stroke's shadow while drawing: {shadow:?}");
    canvas.end_stroke();
    canvas.render(&gpu, &mut doc, None);
    let px = canvas.read_composite(&gpu).unwrap();
    assert!(pixel(&px, 84, 64)[1] < 60, "and after it lands: {:?}", pixel(&px, 84, 64));
}

#[test]
fn a_clipping_groups_base_shadow_is_not_clipped_by_itself() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    let mut doc = Document::new(SIDE, SIDE);
    doc.background = [0.8, 0.4, 0.2];
    let base = doc.current();
    doc.set_layer_fx(base, Some(red_shadow()));
    let clipped = doc.add_layer();
    doc.set_clipped(clipped, true);
    let mut canvas = Canvas::new(&gpu, &doc).unwrap();
    canvas.put_layer(base, square(44, 44, 84, 84, [255, 255, 255, 255]));
    // green over the whole canvas, clipped to the base's square
    canvas.put_layer(clipped, square(0, 0, SIDE, SIDE, [0, 255, 0, 255]));
    canvas.render(&gpu, &mut doc, None);
    canvas.render(&gpu, &mut doc, None);
    let px = canvas.read_composite(&gpu).unwrap();
    assert_eq!(pixel(&px, 64, 64), [0, 255, 0, 255], "clipped green over the base");
    // in the base's shadow, outside its square: the shadow multiplies the background, and
    // the clipped green does not show there
    let shadow = pixel(&px, 92, 64);
    assert!(shadow[0] > 180 && shadow[1] < 25, "shadow outside the base: {shadow:?}");
}

#[test]
fn a_precise_glow_ends_where_its_size_says() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    let mut fx = LayerFx::default();
    fx.outer_glow.on = true;
    fx.outer_glow.color = [1.0; 3];
    fx.outer_glow.opacity = 1.0;
    fx.outer_glow.blend = 0;
    fx.outer_glow.radius = 10.0;
    fx.outer_glow.technique = 1;
    let px = shown(&gpu, fx);
    assert!(pixel(&px, 86, 64)[0] > 235, "bright at the edge: {:?}", pixel(&px, 86, 64));
    let past = pixel(&px, 100, 64);
    assert!(past[0] < 225 && past[1] < 125, "gone past the radius: {past:?}");
}

#[test]
fn every_effect_at_once_draws() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    let mut fx = red_shadow();
    fx.stroke.on = true;
    fx.stroke.size = 6.0;
    fx.stroke.position = 2;
    fx.stroke.fill_type = 1;
    fx.inner_shadow.on = true;
    fx.outer_glow.on = true;
    fx.outer_glow.technique = 1;
    fx.inner_glow.on = true;
    fx.inner_glow.technique = 1;
    fx.bevel.on = true;
    fx.bevel.style = 3;
    fx.bevel.technique = 1;
    fx.satin.on = true;
    fx.color_overlay.on = true;
    fx.color_overlay.opacity = 0.25;
    fx.gradient_overlay.on = true;
    fx.gradient_overlay.opacity = 0.25;
    fx.pattern_overlay.on = true;
    fx.pattern_overlay.opacity = 0.25;
    fx.fill_opacity = 0.8;
    let px = shown(&gpu, fx);
    assert_eq!(pixel(&px, 64, 64)[3], 255, "the square's middle");
    assert_eq!(pixel(&px, 4, 4)[3], 255, "the background's corner");
}

/// The white square with `fx`, the document keeping a custom pattern picture (8x8, its
/// left half red, its right blue, opaque) for its effects to tile.
fn shown_with_pattern(gpu: &Gpu, fx: LayerFx) -> Vec<u8> {
    let mut doc = Document::new(SIDE, SIDE);
    doc.background = [0.8, 0.4, 0.2];
    let mut pixels = Vec::new();
    for _y in 0..8 {
        for x in 0..8 {
            pixels.extend(if x < 4 { [255, 0, 0, 255] } else { [0, 0, 255, 255] });
        }
    }
    let pattern =
        procraft_engine::document::FxPattern::new("Halves", 8, 8, pixels).unwrap();
    let id = doc.keep_fx_pattern(pattern).unwrap();
    let mut fx = fx;
    if fx.pattern_overlay.pattern_image == "custom" {
        fx.pattern_overlay.pattern_image = id.clone();
    }
    if fx.stroke.pattern_image == "custom" {
        fx.stroke.pattern_image = id;
    }
    let layer = doc.current();
    doc.set_layer_fx(layer, Some(fx));
    let mut canvas = Canvas::new(gpu, &doc).unwrap();
    canvas.put_layer(layer, square(44, 44, 84, 84, [255, 255, 255, 255]));
    canvas.render(gpu, &mut doc, None);
    canvas.render(gpu, &mut doc, None);
    canvas.read_composite(gpu).unwrap()
}

#[test]
fn a_custom_pattern_tiles_with_its_phase() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    let overlay = |phase_x: f32| {
        let mut fx = LayerFx::default();
        fx.pattern_overlay.on = true;
        fx.pattern_overlay.opacity = 1.0;
        fx.pattern_overlay.pattern_image = "custom".into();
        fx.pattern_overlay.phase_x = phase_x;
        fx
    };
    // at x 66 the tile stands at its third column (red); shifted 4px, at its seventh (blue)
    let px = shown_with_pattern(&gpu, overlay(0.0));
    let at = pixel(&px, 66, 64);
    assert!(at[0] > 200 && at[2] < 60, "the pattern's red half: {at:?}");
    let px = shown_with_pattern(&gpu, overlay(4.0));
    let at = pixel(&px, 66, 64);
    assert!(at[2] > 200 && at[0] < 60, "shifted by its phase to the blue half: {at:?}");
}

#[test]
fn a_custom_contour_curve_shapes_the_shadow() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    // the multiply shadow with a curve that is nothing everywhere: the background stands
    let mut fx = red_shadow();
    fx.drop_shadow.contour_points = vec![
        procraft_engine::fx::ContourPoint { x: 0.0, y: 0.0 },
        procraft_engine::fx::ContourPoint { x: 1.0, y: 0.0 },
    ];
    let px = shown(&gpu, fx);
    let shadow = pixel(&px, 92, 64);
    assert!(shadow[1] > 80, "no shadow through a flat curve: {shadow:?}");
}

#[test]
fn a_pattern_the_document_doesnt_hold_draws_the_procedural_one() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    let mut fx = LayerFx::default();
    fx.pattern_overlay.on = true;
    fx.pattern_overlay.opacity = 1.0;
    fx.pattern_overlay.pattern_image = "pat-not-here".into();
    let px = shown(&gpu, fx);
    assert_eq!(pixel(&px, 64, 64)[3], 255, "the square still draws");
}

/// The white square on a layer of a plugin's kind (a vector layer, as the vector-layers
/// plugin makes it) with `fx`, composited as [`shown`] does.
fn shown_on_plugin_layer(gpu: &Gpu, fx: LayerFx) -> Vec<u8> {
    let mut doc = Document::new(SIDE, SIDE);
    doc.background = [0.8, 0.4, 0.2];
    let layer = doc.add_plugin_layer(
        "io.github.artcraftandroid.vector-layers.vector".to_owned(),
        "Vector layer",
    );
    doc.set_layer_fx(layer, Some(fx));
    let mut canvas = Canvas::new(gpu, &doc).unwrap();
    canvas.put_layer(layer, square(44, 44, 84, 84, [255, 255, 255, 255]));
    canvas.render(gpu, &mut doc, None);
    canvas.render(gpu, &mut doc, None);
    canvas.read_composite(gpu).unwrap()
}

/// How far apart two pictures are at their most different pixel.
fn most_apart(a: &[u8], b: &[u8]) -> u8 {
    a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0)
}

#[test]
fn every_effect_shows_and_the_layer_stays() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    let plain = shown(&gpu, LayerFx::default());
    assert_eq!(pixel(&plain, 64, 64), [255, 255, 255, 255], "the square as it was");
    let mut cases: Vec<(&str, LayerFx)> = Vec::new();
    let mut fx = LayerFx::default();
    fx.stroke.on = true;
    fx.stroke.size = 8.0;
    cases.push(("stroke", fx));
    cases.push(("drop shadow", red_shadow()));
    let mut fx = LayerFx::default();
    fx.inner_shadow.on = true;
    fx.inner_shadow.opacity = 1.0;
    fx.inner_shadow.color = [1.0, 0.0, 0.0];
    fx.inner_shadow.blend = 0;
    fx.inner_shadow.angle = 180.0;
    fx.inner_shadow.distance = 10.0;
    fx.inner_shadow.blur = 2.0;
    cases.push(("inner shadow", fx));
    let mut fx = LayerFx::default();
    fx.outer_glow.on = true;
    fx.outer_glow.color = [0.0, 1.0, 0.0];
    fx.outer_glow.opacity = 1.0;
    fx.outer_glow.blend = 0;
    fx.outer_glow.radius = 12.0;
    cases.push(("outer glow", fx));
    let mut fx = LayerFx::default();
    fx.inner_glow.on = true;
    fx.inner_glow.color = [1.0, 0.0, 0.0];
    fx.inner_glow.opacity = 1.0;
    fx.inner_glow.blend = 0;
    fx.inner_glow.radius = 12.0;
    cases.push(("inner glow", fx));
    let mut fx = LayerFx::default();
    fx.bevel.on = true;
    fx.bevel.size = 8.0;
    fx.bevel.depth = 1.0;
    cases.push(("bevel", fx));
    let mut fx = LayerFx::default();
    fx.satin.on = true;
    fx.satin.opacity = 1.0;
    fx.satin.blend = 0;
    cases.push(("satin", fx));
    let mut fx = LayerFx::default();
    fx.color_overlay.on = true;
    cases.push(("colour overlay", fx));
    let mut fx = LayerFx::default();
    fx.gradient_overlay.on = true;
    cases.push(("gradient overlay", fx));
    let mut fx = LayerFx::default();
    fx.pattern_overlay.on = true;
    cases.push(("pattern overlay", fx));
    let mut fx = LayerFx::default();
    fx.fill_opacity = 0.5;
    cases.push(("fill opacity", fx));
    for (name, fx) in cases {
        let px = shown(&gpu, fx);
        // the layer's own paint is still there (not eaten by its effects pass), and the
        // effect changed the picture somewhere
        let body = pixel(&px, 64, 64);
        assert_eq!(body[3], 255, "{name}: the square's middle still shows: {body:?}");
        assert_ne!(body, pixel(&px, 4, 4), "{name}: the square is not the background: {body:?}");
        assert!(most_apart(&px, &plain) > 40, "{name}: the effect shows");
    }
}

#[test]
fn effects_show_on_a_plugin_layer_and_it_stays() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    let plain = shown_on_plugin_layer(&gpu, LayerFx::default());
    let mut fx = red_shadow();
    fx.stroke.on = true;
    fx.stroke.size = 6.0;
    fx.color_overlay.on = true;
    fx.color_overlay.opacity = 0.5;
    let px = shown_on_plugin_layer(&gpu, fx);
    let body = pixel(&px, 64, 64);
    assert_eq!(body[3], 255, "the vector layer's paint still shows: {body:?}");
    assert!(body[0] > 200 && body[1] < 180, "its colour overlay over it: {body:?}");
    assert!(most_apart(&px, &plain) > 40, "its effects show");
    let shadow = pixel(&px, 96, 64);
    assert!(shadow[1] < 60, "its shadow past the stroke: {shadow:?}");
}

#[test]
fn hiding_and_showing_a_layer_with_effects_keeps_it_and_them() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    let mut doc = Document::new(SIDE, SIDE);
    doc.background = [0.8, 0.4, 0.2];
    let layer = doc.current();
    let mut fx = red_shadow();
    fx.color_overlay.on = true;
    fx.color_overlay.opacity = 0.5;
    doc.set_layer_fx(layer, Some(fx));
    let mut canvas = Canvas::new(&gpu, &doc).unwrap();
    canvas.put_layer(layer, square(44, 44, 84, 84, [255, 255, 255, 255]));
    canvas.render(&gpu, &mut doc, None);
    canvas.render(&gpu, &mut doc, None);
    let before = canvas.read_composite(&gpu).unwrap();
    assert_eq!(pixel(&before, 64, 64)[3], 255, "shown with its effects");
    // hidden: the square and its shadow go, the background stands
    doc.set_visible(layer, false);
    canvas.invalidate();
    canvas.render(&gpu, &mut doc, None);
    let hidden = canvas.read_composite(&gpu).unwrap();
    assert_eq!(pixel(&hidden, 64, 64), pixel(&hidden, 4, 4), "hidden whole");
    // shown again: the paint and its effects are back, as they were
    doc.set_visible(layer, true);
    canvas.invalidate();
    canvas.render(&gpu, &mut doc, None);
    canvas.render(&gpu, &mut doc, None);
    let after = canvas.read_composite(&gpu).unwrap();
    assert_eq!(pixel(&after, 64, 64), pixel(&before, 64, 64), "the paint back");
    assert!(pixel(&after, 92, 64)[1] < 25, "its shadow back: {:?}", pixel(&after, 92, 64));
}

#[test]
fn an_effect_changed_after_compositing_shows_at_once() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    let mut doc = Document::new(SIDE, SIDE);
    doc.background = [0.8, 0.4, 0.2];
    let layer = doc.current();
    let mut canvas = Canvas::new(&gpu, &doc).unwrap();
    canvas.put_layer(layer, square(44, 44, 84, 84, [255, 255, 255, 255]));
    canvas.render(&gpu, &mut doc, None);
    assert_eq!(pixel(&canvas.read_composite(&gpu).unwrap(), 64, 64), [255, 255, 255, 255]);
    // the panel's change, told to the canvas as a setting dragged: the next render (no
    // move of the canvas) composites it
    let mut fx = LayerFx::default();
    fx.color_overlay.on = true;
    doc.set_layer_fx(layer, Some(fx));
    canvas.settings_dragged(Some(layer));
    canvas.render(&gpu, &mut doc, None);
    let px = canvas.read_composite(&gpu).unwrap();
    let body = pixel(&px, 64, 64);
    assert!(body[0] > 200 && body[1] < 60 && body[3] == 255, "red at once, paint kept: {body:?}");
}

#[test]
fn an_unwritten_channel_keeps_what_is_below() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    // the white square with green unwritten, Normal: red and blue from the square,
    // green from the background under it
    let mut fx = LayerFx::default();
    fx.blending.channels = [true, false, true];
    let px = shown(&gpu, fx);
    let at = pixel(&px, 64, 64);
    assert_eq!(at[0], 255, "red written: {at:?}");
    assert!(at[1] > 85 && at[1] < 120, "green kept from below: {at:?}");
    assert_eq!(at[2], 255, "blue written: {at:?}");
    assert_eq!(at[3], 255);
    // and under a blend mode: multiply by white, red unwritten keeps the background's
    let mut doc = Document::new(SIDE, SIDE);
    doc.background = [0.8, 0.4, 0.2];
    let layer = doc.current();
    let mut fx = LayerFx::default();
    fx.blending.channels = [false, true, true];
    doc.set_layer_fx(layer, Some(fx));
    doc.set_blend(layer, BlendMode::Multiply);
    let mut canvas = Canvas::new(&gpu, &doc).unwrap();
    canvas.put_layer(layer, square(44, 44, 84, 84, [0, 255, 255, 255]));
    canvas.render(&gpu, &mut doc, None);
    canvas.render(&gpu, &mut doc, None);
    let at = pixel(&canvas.read_composite(&gpu).unwrap(), 64, 64);
    assert!(at[0] > 190, "red kept from below, not multiplied away: {at:?}");
    assert!(at[1] > 85 && at[1] < 120, "green multiplied by full green: {at:?}");
    assert!(at[2] > 35 && at[2] < 70, "blue multiplied by full blue: {at:?}");
}

#[test]
fn blend_if_holds_back_by_this_layer_and_the_one_below() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    // This Layer, light side held at 128: the white square is past it and doesn't show
    let mut fx = LayerFx::default();
    fx.blending.blend_if_this = [0, 0, 128, 128];
    let px = shown(&gpu, fx);
    let at = pixel(&px, 64, 64);
    assert!(at[0] > 190 && at[0] < 225 && at[1] < 120, "held back whole: {at:?}");
    // a split slider fades it: grey paint against a light range split the whole way
    // shows about half over the background
    let mut fx = LayerFx::default();
    fx.blending.blend_if_this = [0, 0, 0, 255];
    let px = shown_paint(&gpu, fx, [128, 128, 128, 255]);
    let at = pixel(&px, 64, 64);
    assert!(at[0] > 145 && at[0] < 185, "about half shown: {at:?}");
    // Underlying Layer: the background's grey is about 127, held below a dark range
    // starting at 160 the square doesn't show; against a range it is inside, it does
    let mut fx = LayerFx::default();
    fx.blending.blend_if_under = [160, 160, 255, 255];
    let px = shown(&gpu, fx);
    let at = pixel(&px, 64, 64);
    assert!(at[1] < 120, "held back by what is below: {at:?}");
    let mut fx = LayerFx::default();
    fx.blending.blend_if_under = [0, 0, 200, 255];
    let px = shown(&gpu, fx);
    assert_eq!(pixel(&px, 64, 64), [255, 255, 255, 255], "shown over a background inside the range");
    // the channel read: red paint passes a dark range on red, not on blue
    let mut fx = LayerFx::default();
    fx.blending.blend_if_channel = 1;
    fx.blending.blend_if_this = [200, 200, 255, 255];
    let px = shown_paint(&gpu, fx.clone(), [255, 0, 0, 255]);
    assert_eq!(pixel(&px, 64, 64), [255, 0, 0, 255], "red read, red paint shows");
    fx.blending.blend_if_channel = 3;
    let px = shown_paint(&gpu, fx, [255, 0, 0, 255]);
    let at = pixel(&px, 64, 64);
    assert!(at[1] > 85 && at[1] < 120, "blue read, red paint held back: {at:?}");
}

#[test]
fn knockout_erases_below_as_the_fill_fades() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    // fill gone and knockout on: the square's shape is a hole through the background
    let mut fx = LayerFx::default();
    fx.fill_opacity = 0.0;
    fx.blending.knockout = 1;
    let px = shown(&gpu, fx);
    assert_eq!(pixel(&px, 64, 64)[3], 0, "knocked out: {:?}", pixel(&px, 64, 64));
    assert_eq!(pixel(&px, 10, 64)[3], 255, "the background round it stands");
    // deep the same here (the stack as it stands is erased either way)
    let mut fx = LayerFx::default();
    fx.fill_opacity = 0.0;
    fx.blending.knockout = 2;
    let px = shown(&gpu, fx);
    assert_eq!(pixel(&px, 64, 64)[3], 0, "deep knockout: {:?}", pixel(&px, 64, 64));
    // fill at full, knockout has nothing to erase: the square as it was
    let mut fx = LayerFx::default();
    fx.blending.knockout = 1;
    let px = shown(&gpu, fx);
    assert_eq!(pixel(&px, 64, 64), [255, 255, 255, 255], "full fill, no hole");
    // no knockout, fill gone: the background shows through the square
    let mut fx = LayerFx::default();
    fx.fill_opacity = 0.0;
    let px = shown(&gpu, fx);
    let at = pixel(&px, 64, 64);
    assert_eq!(at[3], 255, "no knockout, background stands: {at:?}");
    assert!(at[0] > 190 && at[1] < 120, "the background itself: {at:?}");
}

/// The white square with a red colour overlay, its mask white on the left half of the
/// canvas and black on the right, composited with `hides` as "layer mask hides effects".
fn shown_masked_overlay(gpu: &Gpu, hides: bool) -> Vec<u8> {
    let mut doc = Document::new(SIDE, SIDE);
    doc.background = [0.8, 0.4, 0.2];
    let layer = doc.current();
    let mut fx = LayerFx::default();
    fx.color_overlay.on = true;
    fx.color_overlay.color = [1.0, 0.0, 0.0];
    fx.color_overlay.opacity = 1.0;
    fx.blending.layer_mask_hides_effects = hides;
    doc.set_layer_fx(layer, Some(fx));
    let mask = doc.add_mask(layer).unwrap();
    let mut canvas = Canvas::new(gpu, &doc).unwrap();
    canvas.put_layer(layer, square(44, 44, 84, 84, [255, 255, 255, 255]));
    canvas.put_layer(mask, square(0, 0, 64, SIDE, [255, 255, 255, 255]));
    canvas.render(gpu, &mut doc, None);
    canvas.render(gpu, &mut doc, None);
    canvas.read_composite(gpu).unwrap()
}

#[test]
fn the_mask_hides_effects_only_where_set_to() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    // not hiding: the overlay shows through the black half of the mask
    let px = shown_masked_overlay(&gpu, false);
    assert_eq!(pixel(&px, 54, 64), [255, 0, 0, 255], "the shown half, overlaid");
    assert_eq!(pixel(&px, 74, 64), [255, 0, 0, 255], "the masked half, the effect through it");
    // hiding: the masked half is the background
    let px = shown_masked_overlay(&gpu, true);
    assert_eq!(pixel(&px, 54, 64), [255, 0, 0, 255], "the shown half, overlaid");
    let at = pixel(&px, 74, 64);
    assert!(at[1] > 85 && at[1] < 120, "the masked half hidden whole: {at:?}");
    // an outer effect likewise: the shadow to the right, the mask black there
    let shadowed = |hides: bool| {
        let mut doc = Document::new(SIDE, SIDE);
        doc.background = [0.8, 0.4, 0.2];
        let layer = doc.current();
        let mut fx = red_shadow();
        fx.blending.layer_mask_hides_effects = hides;
        doc.set_layer_fx(layer, Some(fx));
        let mask = doc.add_mask(layer).unwrap();
        let mut canvas = Canvas::new(&gpu, &doc).unwrap();
        canvas.put_layer(layer, square(44, 44, 84, 84, [255, 255, 255, 255]));
        canvas.put_layer(mask, square(0, 0, 64, SIDE, [255, 255, 255, 255]));
        canvas.render(&gpu, &mut doc, None);
        canvas.render(&gpu, &mut doc, None);
        canvas.read_composite(&gpu).unwrap()
    };
    let px = shadowed(false);
    assert!(pixel(&px, 92, 64)[1] < 25, "shadow through the mask: {:?}", pixel(&px, 92, 64));
    let px = shadowed(true);
    assert!(pixel(&px, 92, 64)[1] > 85, "shadow hidden by the mask: {:?}", pixel(&px, 92, 64));
}

#[test]
fn transparency_not_shaping_the_layer_rectangles_its_effects() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    let overlay = |shapes: bool| {
        let mut fx = LayerFx::default();
        fx.color_overlay.on = true;
        fx.color_overlay.color = [1.0, 0.0, 0.0];
        fx.color_overlay.opacity = 1.0;
        fx.blending.transparency_shapes_layer = shapes;
        shown(&gpu, fx)
    };
    let px = overlay(true);
    let at = pixel(&px, 4, 4);
    assert!(at[1] > 85, "shaped by the paint, the corner is background: {at:?}");
    let px = overlay(false);
    assert_eq!(pixel(&px, 4, 4), [255, 0, 0, 255], "the whole rectangle overlaid");
    assert_eq!(pixel(&px, 64, 64), [255, 0, 0, 255], "and the square");
}

#[test]
fn interior_effects_blend_as_a_group_only_where_set_to() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    // a grey square multiplying, a white overlay at full: as a group the picture is
    // white and multiplies to the background; apart, the grey multiplies first and the
    // white overlay lays over it Normal
    let shown_grouped = |grouped: bool| {
        let mut doc = Document::new(SIDE, SIDE);
        doc.background = [0.8, 0.4, 0.2];
        let layer = doc.current();
        let mut fx = LayerFx::default();
        fx.color_overlay.on = true;
        fx.color_overlay.color = [1.0; 3];
        fx.color_overlay.opacity = 1.0;
        fx.blending.blend_interior_as_group = grouped;
        doc.set_layer_fx(layer, Some(fx));
        doc.set_blend(layer, BlendMode::Multiply);
        let mut canvas = Canvas::new(&gpu, &doc).unwrap();
        canvas.put_layer(layer, square(44, 44, 84, 84, [128, 128, 128, 255]));
        canvas.render(&gpu, &mut doc, None);
        canvas.render(&gpu, &mut doc, None);
        canvas.read_composite(&gpu).unwrap()
    };
    let px = shown_grouped(true);
    let at = pixel(&px, 64, 64);
    assert!(at[0] > 190 && at[1] < 120, "as a group, white multiplied: {at:?}");
    let px = shown_grouped(false);
    assert_eq!(pixel(&px, 64, 64), [255, 255, 255, 255], "apart, the overlay Normal over it");
}

#[test]
fn clipped_layers_blend_as_a_group_only_where_set_to() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    // a white base multiplying, green clipped to it: as a group the green picture
    // multiplies the background; apart, the base multiplies first and the green lays
    // over it through the base's alpha, Normal
    let shown_grouped = |grouped: bool| {
        let mut doc = Document::new(SIDE, SIDE);
        doc.background = [0.8, 0.4, 0.2];
        let base = doc.current();
        let mut fx = LayerFx::default();
        fx.blending.blend_clipped_as_group = grouped;
        doc.set_layer_fx(base, Some(fx));
        doc.set_blend(base, BlendMode::Multiply);
        let clipped = doc.add_layer();
        doc.set_clipped(clipped, true);
        let mut canvas = Canvas::new(&gpu, &doc).unwrap();
        canvas.put_layer(base, square(44, 44, 84, 84, [255, 255, 255, 255]));
        canvas.put_layer(clipped, square(0, 0, SIDE, SIDE, [0, 255, 0, 255]));
        canvas.render(&gpu, &mut doc, None);
        canvas.render(&gpu, &mut doc, None);
        canvas.read_composite(&gpu).unwrap()
    };
    let px = shown_grouped(true);
    let at = pixel(&px, 64, 64);
    assert!(at[0] < 25 && at[1] > 85 && at[1] < 120, "as a group, green multiplied: {at:?}");
    let px = shown_grouped(false);
    assert_eq!(pixel(&px, 64, 64), [0, 255, 0, 255], "apart, green over the base");
    assert!(pixel(&px, 10, 64)[1] < 120, "and clipped to the base still");
    // the base's channels apply to the group as it blends, not to the base in it
    let mut doc = Document::new(SIDE, SIDE);
    doc.background = [0.8, 0.4, 0.2];
    let base = doc.current();
    let mut fx = LayerFx::default();
    fx.blending.channels = [true, false, true];
    doc.set_layer_fx(base, Some(fx));
    let clipped = doc.add_layer();
    doc.set_clipped(clipped, true);
    let mut canvas = Canvas::new(&gpu, &doc).unwrap();
    canvas.put_layer(base, square(44, 44, 84, 84, [255, 255, 255, 255]));
    canvas.put_layer(clipped, square(0, 0, SIDE, SIDE, [0, 255, 0, 255]));
    canvas.render(&gpu, &mut doc, None);
    canvas.render(&gpu, &mut doc, None);
    let at = pixel(&canvas.read_composite(&gpu).unwrap(), 64, 64);
    assert!(at[0] < 25 && at[1] > 85 && at[1] < 120 && at[2] < 25, "green unwritten by the group: {at:?}");
}

/// A bevel with an orange highlight (or shadow) at full opacity, the other at none,
/// blended by `mode`, in `style` (1 inner, 0 outer), over a grey square.
fn bevel_mode(gpu: &Gpu, style: u8, highlight: bool, mode: u32) -> Vec<u8> {
    let mut fx = LayerFx::default();
    fx.bevel.on = true;
    fx.bevel.style = style;
    fx.bevel.size = 8.0;
    fx.bevel.depth = 1.0;
    fx.bevel.highlight_color = [1.0, 0.5, 0.0];
    fx.bevel.highlight_opacity = if highlight { 1.0 } else { 0.0 };
    fx.bevel.highlight_blend = mode;
    fx.bevel.shadow_color = [0.0, 0.5, 1.0];
    fx.bevel.shadow_opacity = if highlight { 0.0 } else { 1.0 };
    fx.bevel.shadow_blend = mode;
    shown_paint(gpu, fx, [128, 128, 128, 255])
}

#[test]
fn the_bevel_highlight_and_shadow_modes_change_the_picture() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    // Normal, Multiply, Screen, Linear Dodge: each pair of pictures apart somewhere
    // by a plain margin, inner bevel and outer, highlight and shadow alike
    for style in [1u8, 0] {
        for highlight in [true, false] {
            let pictures: Vec<Vec<u8>> =
                [0u32, 1, 7, 9].iter().map(|&mode| bevel_mode(&gpu, style, highlight, mode)).collect();
            for (i, a) in pictures.iter().enumerate() {
                for b in &pictures[i + 1..] {
                    assert!(
                        most_apart(a, b) > 30,
                        "style {style}, highlight {highlight}: modes {i} apart by {}",
                        most_apart(a, b)
                    );
                }
            }
        }
    }
}

#[test]
fn an_fx_setting_dragged_composites_where_the_layer_shows() {
    let Some(gpu) = gpu() else { return };
    let _check = NoErrors(&gpu);
    let mut doc = Document::new(SIDE, SIDE);
    doc.background = [0.8, 0.4, 0.2];
    let layer = doc.current();
    let mut fx = LayerFx::default();
    fx.color_overlay.on = true;
    fx.color_overlay.color = [1.0, 0.0, 0.0];
    fx.color_overlay.opacity = 1.0;
    doc.set_layer_fx(layer, Some(fx.clone()));
    let mut canvas = Canvas::new(&gpu, &doc).unwrap();
    canvas.put_layer(layer, square(44, 44, 84, 84, [255, 255, 255, 255]));
    canvas.render(&gpu, &mut doc, None);
    canvas.render(&gpu, &mut doc, None);
    assert_eq!(pixel(&canvas.read_composite(&gpu).unwrap(), 64, 64), [255, 0, 0, 255]);
    // the panel's next tick: green now, composited again only round the square
    fx.color_overlay.color = [0.0, 1.0, 0.0];
    doc.set_layer_fx(layer, Some(fx));
    canvas.settings_dragged(Some(layer));
    canvas.render(&gpu, &mut doc, None);
    let rect = canvas.last_composited();
    let area = (rect.x1 - rect.x0) * (rect.y1 - rect.y0);
    assert!(area < (SIDE * SIDE / 4) as i32, "composited {rect:?}, not the whole canvas");
    assert_eq!(pixel(&canvas.read_composite(&gpu).unwrap(), 64, 64), [0, 255, 0, 255], "and it took");
}
