//! QuickShape's perfect form (#556): an ellipse drawn and held snaps, a second finger makes it a
//! circle and back and a circle again while the pen still holds it, the pen grows it, lifts, and a
//! tap keeps it; then undo takes it back to the stroke it was made of and to nothing. With every
//! kind of brush and tool, over paint already on the layer, and with a selection, alpha lock, a
//! clipping mask, a large canvas, and a tablet's pace with the stroke before it still being laid.
//! Looked at throughout: no frame black or with a value that isn't a number, no GPU error; the
//! layers unchanged where neither the stroke nor the shape reaches, and as they were after undo.

use procraft_engine::geom::Vec2;
use procraft_gpu::wgpu;

use crate::{CanvasSession, PenSample, PointerKind, TouchCommand};

/// The window's side: the touches are in its pixels.
const WINDOW: u32 = 1024;

fn pen(x: f32, y: f32, time_ms: f64) -> Vec<PenSample> {
    vec![PenSample { x, y, pressure: 0.6, tilt: 0.0, orientation: 0.0, time_ms, roll: 0.0 }]
}

fn finger(x: f32, y: f32, time_ms: f64) -> Vec<PenSample> {
    vec![PenSample { x, y, pressure: 1.0, tilt: 0.0, orientation: 0.0, time_ms, roll: 0.0 }]
}

/// The canvas drawn to a window as the render thread draws it, the touches' input taken first.
struct Window {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    started: std::time::Instant,
}

impl Window {
    fn new(s: &CanvasSession) -> Window {
        let gpu = s.shared.lock().gpu.clone().unwrap();
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("window"),
            size: wgpu::Extent3d { width: WINDOW, height: WINDOW, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        Window { texture, view, started: std::time::Instant::now() }
    }

    fn frame(&mut self, s: &CanvasSession) {
        let mut st = s.shared.lock();
        s.shared.take_queued_input(&mut st);
        st.draw_frame(
            &self.view,
            wgpu::TextureFormat::Rgba8Unorm,
            (WINDOW, WINDOW),
            procraft_engine::profile::Profile::Srgb,
            self.started,
        );
    }

    /// Frames drawn until nothing more is asked of them (3000 at most).
    fn settle(&mut self, s: &CanvasSession) {
        for _ in 0..3000 {
            let more = {
                let st = s.shared.lock();
                st.needs_frame
                    || s.shared.touch_input_kept()
                    || st.canvas.as_deref().is_some_and(procraft_gpu::Canvas::busy)
                    || st.shape.as_ref().is_some_and(|e| e.moves_behind() > 0)
            };
            if !more {
                return;
            }
            self.frame(s);
        }
    }

    fn shown(&self, s: &CanvasSession) -> Vec<u8> {
        let gpu = s.shared.lock().gpu.clone().unwrap();
        procraft_gpu::read_texture(&gpu, &self.texture, WINDOW, WINDOW).unwrap()
    }
}

/// What went wrong in the stories, each said once.
#[derive(Default)]
struct Wrong(Vec<String>);

impl Wrong {
    fn check(&mut self, ok: bool, what: impl FnOnce() -> String) {
        if !ok {
            let said = what();
            println!("  wrong: {said}");
            self.0.push(said);
        }
    }
}

/// Every layer's pixels, by id, the open stroke kept first.
fn layers(s: &CanvasSession) -> Vec<(procraft_engine::document::LayerId, Vec<u8>)> {
    let mut st = s.shared.lock();
    let ids: Vec<_> = st
        .doc
        .layers()
        .iter()
        .filter(|l| l.kind != procraft_engine::document::LayerKind::Group)
        .map(|l| l.id)
        .collect();
    ids.into_iter().filter_map(|id| Some((id, st.layer_pixels(id)?))).collect()
}

/// Where paint may go on a canvas `side` pixels square: within `reach` canvas pixels of any of
/// `paths`' points (canvas pixels).
fn reach_mask(side: u32, paths: &[&[Vec2]], reach: f32) -> Vec<bool> {
    let mut mask = vec![false; (side * side) as usize];
    let r = reach.ceil() as i32;
    for path in paths {
        for pair in path.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let n = a.distance(b).ceil().max(1.0) as usize;
            for i in (0..=n).step_by(2) {
                let p = a + (b - a) * (i as f32 / n as f32);
                let (cx, cy) = (p.x.round() as i32, p.y.round() as i32);
                for y in (cy - r).max(0)..=(cy + r).min(side as i32 - 1) {
                    for x in (cx - r).max(0)..=(cx + r).min(side as i32 - 1) {
                        if ((x - cx) * (x - cx) + (y - cy) * (y - cy)) as f32 <= reach * reach {
                            mask[(y as u32 * side + x as u32) as usize] = true;
                        }
                    }
                }
            }
        }
    }
    mask
}

/// How many of `now`'s pixels are changed from `before` (a channel off by more than 3), how many of
/// those lie outside `allowed`, and the most a channel is off.
fn changed_outside(now: &[u8], before: &[u8], allowed: Option<&[bool]>) -> (usize, usize, u8) {
    let (mut changed, mut outside, mut most) = (0, 0, 0u8);
    for (i, (a, b)) in now.chunks(4).zip(before.chunks(4)).enumerate() {
        let off = a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
        most = most.max(off);
        if off > 3 {
            changed += 1;
            if allowed.is_none_or(|m| !m.get(i).copied().unwrap_or(false)) {
                outside += 1;
            }
        }
    }
    (changed, outside, most)
}

/// The kinds of brush a shape is drawn with, by what each is: the tool it paints with and which of
/// the stock brushes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Dry,
    WetWithSecond,
    Glaze,
    InPlace,
    Dual,
    Smudge,
    Eraser,
}

impl Kind {
    const ALL: [Kind; 7] =
        [Kind::Dry, Kind::WetWithSecond, Kind::Glaze, Kind::InPlace, Kind::Dual, Kind::Smudge, Kind::Eraser];

    fn wants(self, b: &procraft_engine::brush::Brush) -> bool {
        use procraft_engine::brush::Rendering;
        let rule = matches!(b.rendering, Rendering::Gradual | Rendering::Capped);
        match self {
            Kind::Dry | Kind::Smudge | Kind::Eraser => {
                b.secondary.is_none() && !b.mixes_wet() && !b.laid_in_place() && !rule && b.engine.is_none()
            }
            Kind::WetWithSecond => b.mixes_wet() && b.secondary.is_some(),
            Kind::Glaze => !b.mixes_wet() && !b.laid_in_place() && rule && b.secondary.is_none(),
            Kind::InPlace => b.laid_in_place() && b.secondary.is_none(),
            Kind::Dual => b.secondary.is_some() && !b.mixes_wet() && !b.laid_in_place(),
        }
    }

    fn tool(self) -> crate::ToolKind {
        match self {
            Kind::Smudge => crate::ToolKind::Smudge,
            Kind::Eraser => crate::ToolKind::Erase,
            _ => crate::ToolKind::Paint,
        }
    }
}

/// What the layer is like as the shape is drawn on it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ground {
    /// Paint on it already, under where the shape goes.
    Painted,
    /// And a selection over part of the canvas.
    Selection,
    /// And its alpha locked.
    AlphaLock,
    /// The shape on a layer clipped to the painted one.
    Clipped,
    /// A canvas four times the window's side (the shape across many of its tiles' edges).
    Large,
    /// At a tablet's pace, the stroke before it (with the same brush) still being laid as it is drawn.
    TabletPace,
    /// At a slow tablet's pace, the stroke before it a heavy one across the whole canvas.
    SlowPace,
}

impl Ground {
    /// The work a millisecond the canvas lays its paint at (none: the PC's own pace).
    fn rate(self) -> Option<f64> {
        match self {
            Ground::TabletPace => Some(2e6),
            Ground::SlowPace => Some(2e5),
            _ => None,
        }
    }
}

/// The stock brush `kind` wants (for its tool), chosen; its name.
fn choose(s: &CanvasSession, kind: Kind) -> Option<String> {
    s.set_tool(kind.tool());
    let at = {
        let st = s.shared.lock();
        st.library.iter().enumerate().find_map(|(set, entry)| {
            let at = entry.brushes.iter().position(|b| kind.wants(b))?;
            Some((set as u32, at as u32, entry.brushes.get(at)?.name.clone()))
        })
    };
    let (set, index, name) = at?;
    s.select_brush(set, index).then_some(name)
}

/// A stroke drawn and lifted by the pen along `points` (window pixels) from `t`, a frame after
/// every few moves. When it ended.
fn stroke(s: &CanvasSession, w: &mut Window, points: &[(f32, f32)], t: f64) -> f64 {
    let Some(&(x0, y0)) = points.first() else { return t };
    s.touch_down(1, PointerKind::Stylus, pen(x0, y0, t));
    let mut at = t;
    for (k, &(x, y)) in points.iter().enumerate().skip(1) {
        at += 8.0;
        s.touch_move(1, pen(x, y, at));
        if k % 12 == 0 {
            w.frame(s);
        }
    }
    let &(x, y) = points.last().unwrap_or(&(x0, y0));
    at += 8.0;
    s.touch_up(1, pen(x, y, at));
    w.frame(s);
    at + 60.0
}

/// A line from `a` to `b` (window pixels), its points 6 pixels apart.
fn line(a: (f32, f32), b: (f32, f32)) -> Vec<(f32, f32)> {
    let n = ((b.0 - a.0).hypot(b.1 - a.1) / 6.0).ceil().max(1.0) as usize;
    (0..=n).map(|i| (a.0 + (b.0 - a.0) * i as f32 / n as f32, a.1 + (b.1 - a.1) * i as f32 / n as f32)).collect()
}

/// The ellipse a hand draws round the window's middle, 300 by 190 pixels out, a little wobbly and
/// a little past where it began.
fn rough_ellipse() -> Vec<(f32, f32)> {
    (0..=330)
        .map(|k| {
            let a = k as f32 * 0.02;
            let wobble = 3.0 * (a * 7.0).sin();
            (512.0 + (300.0 + wobble) * a.cos(), 512.0 + (190.0 + wobble) * a.sin())
        })
        .collect()
}

/// The story with `kind` on `ground`: what went wrong (none without a GPU or such a brush).
fn story(kind: Kind, ground: Ground) -> Vec<String> {
    let mut wrong = Wrong::default();
    let side = if ground == Ground::Large { 4 * WINDOW } else { WINDOW };
    let Some(s) = crate::tests::session(side, WINDOW) else { return Vec::new() };
    s.set_display_scale(2.0);
    let gpu = s.shared.lock().gpu.clone().unwrap();
    let mut w = Window::new(&s);
    let to_canvas = |p: (f32, f32)| {
        let view = s.shared.lock().view.unwrap();
        view.screen_to_canvas(Vec2::new(p.0, p.1)).unwrap_or(Vec2::new(p.0, p.1))
    };
    let mut t = 0.0;
    // paint on the layer already, across where the shape goes
    if choose(&s, Kind::Dry).is_none() {
        return vec![format!("{kind:?}: no dry brush")];
    }
    s.set_brush_size(0.5);
    for (k, (a, b)) in
        [((100.0, 300.0), (920.0, 700.0)), ((100.0, 760.0), (920.0, 260.0)), ((80.0, 512.0), (950.0, 520.0))]
            .into_iter()
            .enumerate()
    {
        s.set_color(0.1 + 0.3 * k as f32, 0.5, 0.9 - 0.2 * k as f32);
        t = stroke(&s, &mut w, &line(a, b), t);
    }
    w.settle(&s);
    let painted = s.shared.lock().doc.current();
    match ground {
        Ground::Selection => s.select_shape(false, 150.0, 150.0, 700.0, 900.0, crate::SelectionJoin::Add),
        Ground::AlphaLock => {
            s.set_layer_alpha_lock(painted.0, true);
        }
        Ground::Clipped => {
            let clipped = s.add_layer();
            s.set_layer_clipped(clipped, true);
        }
        _ => {}
    }
    let Some(name) = choose(&s, kind) else {
        println!("{kind:?}: no such brush in the library");
        return Vec::new();
    };
    let what = format!("{kind:?} ({name}) on {ground:?}");
    println!("{what}");
    crate::big_pictures::wait_for_big_pictures(std::time::Duration::from_secs(60));
    s.set_brush_size(0.3);
    s.set_color(0.9, 0.3, 0.2);
    if let Some(rate) = ground.rate() {
        let mut st = s.shared.lock();
        if let Some(canvas) = st.canvas.as_mut() {
            canvas.set_in_place_rate(Some(rate));
            canvas.set_dry_paced(true, Some(rate));
        }
    }
    w.settle(&s);
    let before = layers(&s);
    // (the stroke before it, at a slow pace, is as big as the brush goes)
    if ground == Ground::SlowPace {
        s.set_brush_size(1.0);
    }
    let diameter = s.info().brush_diameter;
    s.set_brush_size(0.3);
    let look = |w: &Window, s: &CanvasSession, when: &str, wrong: &mut Wrong| {
        wrong.check(gpu.errors() == 0, || format!("{what}, {when}: GPU errors"));
        wrong.check(!gpu.is_lost(), || format!("{what}, {when}: the device lost"));
        let shown = w.shown(s);
        let dark = shown.chunks(4).filter(|p| p.iter().take(3).all(|&c| c < 6)).count();
        wrong.check(dark * 100 < shown.len() / 4, || format!("{what}, {when}: {dark} of the window's pixels black"));
        let floats = s.shared.lock().canvas.as_ref().unwrap().stroke_floats(&gpu).unwrap();
        for (k, f) in floats.iter().enumerate() {
            let bad = f.iter().filter(|v| !v.is_finite()).count();
            wrong.check(bad == 0, || format!("{what}, {when}: {bad} values not numbers in stroke texture {k}"));
        }
    };
    // the stroke before it, at a tablet's pace still being laid as the ellipse is drawn
    let mut drawn: Vec<Vec2> = Vec::new();
    if ground.rate().is_some() {
        let before_line = line((140.0, 860.0), (880.0, 150.0));
        drawn.extend(before_line.iter().map(|&p| to_canvas(p)));
        if ground == Ground::SlowPace {
            s.set_brush_size(1.0);
        }
        t = stroke(&s, &mut w, &before_line, t);
        s.set_brush_size(0.3);
    }
    // the ellipse drawn and held till it snaps
    let ellipse = rough_ellipse();
    drawn.extend(ellipse.iter().map(|&p| to_canvas(p)));
    s.touch_down(1, PointerKind::Stylus, pen(ellipse[0].0, ellipse[0].1, t));
    for (k, &(x, y)) in ellipse.iter().enumerate().skip(1) {
        t += 8.0;
        s.touch_move(1, pen(x, y, t));
        if k % 16 == 0 {
            w.frame(&s);
        }
    }
    let mut end = *ellipse.last().unwrap();
    for _ in 0..4 {
        t += 8.0;
        s.touch_move(1, pen(end.0, end.1, t));
    }
    w.frame(&s);
    t += 700.0;
    let snapped = s.touch_tick(t).contains(&TouchCommand::ShapeSnapped);
    wrong.check(snapped, || format!("{what}: the ellipse didn't snap"));
    if !snapped {
        return wrong.0;
    }
    w.frame(&s);
    look(&w, &s, "snapped", &mut wrong);
    // a second finger down: a circle; up, and down again: back to the ellipse; and again: a circle,
    // the pen growing it meanwhile
    let mut outlines: Vec<Vec<Vec2>> = Vec::new();
    let outline = |s: &CanvasSession| -> Vec<Vec2> {
        s.shared.lock().shape.as_ref().map(|e| e.samples().iter().map(|p| p.pos).collect()).unwrap_or_default()
    };
    for round in 0..3 {
        t += 30.0;
        s.touch_down(2, PointerKind::Finger, finger(900.0, 960.0, t));
        for k in 0..6 {
            t += 16.0;
            if round == 2 {
                end = (end.0 + 6.0, end.1 + 2.0);
            }
            s.touch_move(1, pen(end.0, end.1, t));
            w.frame(&s);
            look(&w, &s, &format!("perfect form {round}, frame {k}"), &mut wrong);
            outlines.push(outline(&s));
        }
        t += 30.0;
        s.touch_up(2, finger(900.0, 960.0, t));
        w.frame(&s);
        look(&w, &s, &format!("the finger up {round}"), &mut wrong);
        outlines.push(outline(&s));
    }
    t += 16.0;
    s.touch_up(1, pen(end.0, end.1, t));
    w.settle(&s);
    look(&w, &s, "the pen up", &mut wrong);
    outlines.push(outline(&s));
    // kept, as the app's Done keeps it
    s.quickshape_done();
    w.settle(&s);
    look(&w, &s, "kept", &mut wrong);
    let kept = layers(&s);
    // where the stroke and the shape may have painted: a brush's radius and a half, and a margin
    let reach = diameter * 0.75 + 8.0;
    let mut paths: Vec<&[Vec2]> = outlines.iter().map(Vec::as_slice).collect();
    paths.push(&drawn);
    let near = reach_mask(side, &paths, reach);
    for ((id, now), (_, was)) in kept.iter().zip(&before) {
        let (changed, outside, most) = changed_outside(now, was, Some(&near));
        wrong.check(outside == 0, || {
            format!(
                "{what}: kept, layer {}: {outside} of {changed} pixels changed where nothing reaches (most {most})",
                id.0
            )
        });
    }
    // undone: the stroke it was made of (a smudge's shape keeps none, and goes whole), then nothing
    s.undo();
    w.settle(&s);
    look(&w, &s, "undone once", &mut wrong);
    if kind != Kind::Smudge {
        let stroke_only = reach_mask(side, &[&drawn], reach);
        for ((id, now), (_, was)) in layers(&s).iter().zip(&before) {
            let (changed, outside, most) = changed_outside(now, was, Some(&stroke_only));
            wrong.check(outside == 0, || {
                format!(
                    "{what}: undone once, layer {}: {outside} of {changed} pixels changed where the stroke doesn't reach (most {most})",
                    id.0
                )
            });
        }
        s.undo();
        w.settle(&s);
    }
    if ground.rate().is_some() {
        // the stroke before it as it was laid: undone and redone, the same (none of it lost to
        // the shape shown meanwhile, where undo couldn't bring it back)
        let left = layers(&s);
        s.undo();
        w.settle(&s);
        s.redo();
        w.settle(&s);
        look(&w, &s, "the stroke before undone and redone", &mut wrong);
        for ((id, now), (_, was)) in layers(&s).iter().zip(&left) {
            let (changed, _, most) = changed_outside(now, was, None);
            wrong.check(changed == 0, || {
                format!(
                    "{what}: the stroke before, layer {}: {changed} pixels left by undo not as it was laid (most {most})",
                    id.0
                )
            });
        }
        s.undo();
        w.settle(&s);
    }
    look(&w, &s, "undone", &mut wrong);
    for ((id, now), (_, was)) in layers(&s).iter().zip(&before) {
        let (changed, _, most) = changed_outside(now, was, None);
        wrong.check(changed == 0, || {
            format!("{what}: undone, layer {}: {changed} pixels not as before (most {most})", id.0)
        });
    }
    wrong.0
}

/// The heavy kinds of brush and the tools over paint on the layer, and paint laid in place at a
/// slow tablet's pace with the stroke before still being laid.
#[test]
fn perfect_form_with_heavy_brushes_and_the_tools_never_shows_black_or_erases_the_layer() {
    let mut wrong = Vec::new();
    for (kind, ground) in [
        (Kind::InPlace, Ground::Painted),
        (Kind::WetWithSecond, Ground::Painted),
        (Kind::Smudge, Ground::Painted),
        (Kind::Eraser, Ground::Painted),
        (Kind::InPlace, Ground::SlowPace),
    ] {
        wrong.extend(story(kind, ground));
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// Every kind of brush and tool over paint on the layer, and at a tablet's pace and a slow one's with
/// the stroke before still being laid.
#[test]
#[ignore = "21 stories: run alone"]
fn perfect_form_with_every_brush_never_shows_black_or_erases_the_layer() {
    let mut wrong = Vec::new();
    for kind in Kind::ALL {
        for ground in [Ground::Painted, Ground::TabletPace, Ground::SlowPace] {
            wrong.extend(story(kind, ground));
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// Dry brushes, those laid in place, wet ones with a second and the eraser, under a selection,
/// with alpha lock, on a clipping mask and on a large canvas.
#[test]
#[ignore = "16 stories: run alone"]
fn perfect_form_on_a_selection_alpha_lock_clipping_mask_or_large_canvas_never_erases_the_layer() {
    let mut wrong = Vec::new();
    for kind in [Kind::Dry, Kind::InPlace, Kind::WetWithSecond, Kind::Eraser] {
        for ground in [Ground::Selection, Ground::AlphaLock, Ground::Clipped, Ground::Large] {
            wrong.extend(story(kind, ground));
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// What showing a moving shape's stroke from a smaller canvas takes of the GPU's memory where a
/// canvas pixel is about a screen pixel or more (k = 1: the "smaller" canvas the canvas's size),
/// beside the canvas's own: for a reporter's log to be read against.
/// `cargo test -p procraft-core --lib a_moving_shape_s_canvas_memory -- --ignored --nocapture`
#[test]
#[ignore = "a measure: run alone"]
fn a_moving_shape_s_canvas_memory() {
    let Ok(gpu) = procraft_gpu::Gpu::headless() else { return };
    for (w, h) in [(2048, 2732), (3000, 4000), (4096, 4096)] {
        let mut doc = procraft_engine::document::Document::new(w, h);
        let Ok(mut small) = procraft_gpu::Canvas::new(&gpu, &doc) else { continue };
        small.render(&gpu, &mut doc, None);
        let layer = u64::from(w) * u64::from(h) * 4;
        // its canvas, and the layer as it was at the canvas's size and the small canvas's
        let whole = small.texture_bytes() + 2 * layer;
        println!("{w}x{h} at k = 1: {} MB ({} MB a layer)", whole >> 20, layer >> 20);
    }
}
