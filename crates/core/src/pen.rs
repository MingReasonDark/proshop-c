//! The pen tool: Bézier paths made anchor by anchor, kept with a layer in the document (see
//! `procraft_engine::penpath`), and what is done with one — stroked with the paint brush as it
//! stands, filled with the paint colour, or made the selection. The path itself is never paint:
//! stroking it on a vector layer keeps the stroke as that layer's item (its curve geometry with
//! it, as a snapped QuickShape curve's is kept), filling it there keeps a fill item, and on a
//! paint layer both lay pixels; either way the path stays to be edited and used again.
//!
//! The apps hold the path being made and hand it here to keep; a path kept is one undo step, and
//! stroking, filling and selecting are steps of their own.

use procraft_engine::document::{LayerId, LayerKind};
use procraft_engine::geom::Vec2;
use procraft_engine::input::{Pointer, Sample};
use procraft_engine::penpath::{PenAnchor, PenPath};
use procraft_engine::quickshape::Anchor;
use procraft_engine::selection::Mask;
use procraft_engine::stroke::StrokeBuilder;

use crate::{CanvasSession, PointerKind, State, ToolKind};

/// One anchor of a pen path as the apps hold it: where it is and its two Bézier controls (canvas
/// pixels), and how it sits (0 smooth, 1 broken, 2 a corner).
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct PenAnchorInfo {
    pub x: f32,
    pub y: f32,
    pub in_x: f32,
    pub in_y: f32,
    pub out_x: f32,
    pub out_y: f32,
    pub kind: u32,
}

/// A pen path kept with a layer: its id (unique in the artwork, 0 for one not kept yet), the
/// layer it is kept with, whether it closes back to its first anchor, and its anchors in order.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PenPathInfo {
    pub id: u64,
    pub layer: u64,
    pub name: String,
    pub closed: bool,
    pub anchors: Vec<PenAnchorInfo>,
}

impl From<&PenAnchor> for PenAnchorInfo {
    fn from(a: &PenAnchor) -> PenAnchorInfo {
        PenAnchorInfo {
            x: a.pos[0],
            y: a.pos[1],
            in_x: a.handle_in[0],
            in_y: a.handle_in[1],
            out_x: a.handle_out[0],
            out_y: a.handle_out[1],
            kind: match a.kind {
                Anchor::Smooth => 0,
                Anchor::Broken => 1,
                Anchor::Corner => 2,
            },
        }
    }
}

impl From<PenAnchorInfo> for PenAnchor {
    fn from(a: PenAnchorInfo) -> PenAnchor {
        PenAnchor {
            pos: [a.x, a.y],
            handle_in: [a.in_x, a.in_y],
            handle_out: [a.out_x, a.out_y],
            kind: match a.kind {
                0 => Anchor::Smooth,
                1 => Anchor::Broken,
                _ => Anchor::Corner,
            },
        }
    }
}

/// Points along `outline` this far apart (canvas pixels), as a stroke's samples: the brush lays
/// its stamps between them, so they only have to follow the curve, not space the stamps.
const SAMPLE_STEP: f32 = 2.0;

/// `outline` as stroke samples, full pressure, going at a pixel a millisecond (a brush's tapers
/// and speed settings read the pace as an ordinary stroke's).
fn samples_along(outline: &[Vec2]) -> Vec<Sample> {
    let mut samples = Vec::new();
    let mut time = 0.0_f64;
    let mut push = |samples: &mut Vec<Sample>, pos: Vec2, time: f64| {
        if samples.last().is_none_or(|s: &Sample| s.pos.distance(pos) > 0.01) {
            samples.push(Sample::at(pos, 1.0, time));
        }
    };
    for span in outline.windows(2) {
        let [a, b] = *span else { continue };
        let length = a.distance(b);
        let steps = (length / SAMPLE_STEP).ceil().max(1.0) as usize;
        for i in 0..steps {
            let t = i as f32 / steps as f32;
            push(&mut samples, a.lerp(b, t), time + f64::from(length * t));
        }
        time += f64::from(length);
    }
    if let Some(&last) = outline.last() {
        push(&mut samples, last, time);
    }
    samples
}

impl State {
    /// Whether pen paint can be laid on `layer` now: a paint layer (a plugin's vector layer
    /// included, its items keeping what is laid), shown, unlocked, and not one whose pixels are
    /// drawn from something else (text, a filter, a smart picture). Not while a transform or an
    /// adjustment is open, nor on a model.
    fn pen_paintable(&self, layer: LayerId) -> bool {
        if self.transform.is_some() || self.adjusting || self.scene_shown() {
            return false;
        }
        !self.doc.image_locked(layer)
            && !self.plugin_layer_off(layer)
            && self.doc.unseen(layer).is_none()
            && self.doc.layer(layer).is_some_and(|l| {
                l.kind == LayerKind::Paint && l.text.is_none() && l.filter.is_none() && l.smart.is_none()
            })
    }

    /// Strokes `path` on `layer` with the paint brush, colour and size as they stand, laid along
    /// the path exactly (nothing smoothing it round its corners) as one undo step. On a plugin's
    /// layer the stroke is recorded as its item, its curve geometry kept with it. False, laying
    /// nothing, where the layer takes no paint or the path has too few anchors.
    fn pen_stroke(&mut self, layer: LayerId, path: &PenPath) -> bool {
        if !path.usable() || !self.pen_paintable(layer) || self.canvas.is_none() {
            return false;
        }
        self.finish_stroke();
        self.settle();
        let samples = samples_along(&path.outline());
        if samples.len() < 2 {
            return false;
        }
        let (brush, style, diameter) = self.stroke_brush(ToolKind::Paint, layer);
        let second = self.second_brush(ToolKind::Paint, layer, &brush, &style);
        let scale = self.brush_scale();
        self.strokes = self.strokes.wrapping_add(1);
        let seed = self.strokes.wrapping_mul(0x9e37_79b9);
        let make = |brush, diameter: f32, seed: u32| {
            StrokeBuilder::with_seed(brush, diameter * scale, Pointer::Mouse, seed).scaled(scale).exact_path()
        };
        let mut builder = make(brush, diameter, seed);
        let mut second_builder = second.as_ref().map(|(b, _, d)| make(b.clone(), *d, seed ^ 0x5eed_0002));
        // on a plugin's layer it is kept as an item: the curve it was drawn along, not only its
        // samples, so the layer redraws it exactly (kind 3 is a curve, as QuickShape tells it)
        self.begin_recording(layer, ToolKind::Paint, PointerKind::Mouse, seed, None, &samples);
        if let Some(recording) = self.recording.as_mut() {
            recording.made_shape(&samples, 3, &path.nodes(), seed);
        }
        let guide = self.doc.stroke_guide().into_owned();
        let Some(canvas) = self.canvas.as_mut() else { return false };
        match second {
            Some((_, stroke, _)) => canvas.begin_dual_stroke(layer, style, stroke),
            None => canvas.begin_stroke(layer, style),
        }
        canvas.brush_across(diameter * scale);
        crate::draw_samples(canvas, &mut builder, second_builder.as_mut(), &samples, &guide, false);
        match self.recording.take() {
            Some(recording) => self.end_recorded(recording, builder, second_builder),
            None => {
                if let Some(canvas) = self.canvas.as_mut() {
                    crate::close_stroke(canvas, builder, second_builder, &guide);
                }
                self.bake_painted_on();
            }
        }
        self.revision += 1;
        true
    }

    /// Fills what `path` encloses (an open path closed straight back to its first anchor) with
    /// the paint colour on `layer`, inside the selection where there is one, as one undo step.
    /// On a plugin's layer the fill is kept as its item, as a dropped colour's fill is. False,
    /// laying nothing, where the layer takes no paint or the path encloses nothing.
    fn pen_fill(&mut self, layer: LayerId, path: &PenPath) -> bool {
        if !path.usable() || !self.pen_paintable(layer) || self.canvas.is_none() {
            return false;
        }
        self.finish_stroke();
        self.settle();
        let outline = path.outline();
        if self.plugin_layer_kind(layer).is_some() {
            self.strokes = self.strokes.wrapping_add(1);
            let seed = self.strokes.wrapping_mul(0x9e37_79b9);
            self.begin_recording(layer, ToolKind::Paint, PointerKind::Mouse, seed, None, &[]);
            let Some(recording) = self.recording.take() else { return false };
            let done = self.fill_recorded(recording, &[outline], 1.0);
            if done {
                self.revision += 1;
            }
            return done;
        }
        let (width, height) = (self.doc.width(), self.doc.height());
        let mut mask = Mask::polygon(width, height, &outline);
        // painting keeps inside the selection, a path's fill as a stroke does
        if let Some(selection) = self.selection.as_ref().filter(|m| !m.is_empty() && m.data.len() == mask.data.len()) {
            for (m, s) in mask.data.iter_mut().zip(&selection.data) {
                *m = (*m).min(*s);
            }
        }
        let Some(rect) = crate::layer_ops::mask_rect(&mask) else { return false };
        let Some(mut pixels) = self.layer_part(layer, rect) else { return false };
        let [r, g, b] = self.color.map(|c| c.clamp(0.0, 1.0));
        let alpha_lock = self.doc.layer(layer).is_some_and(|l| l.alpha_lock);
        for (px, &m) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(&crate::layer_ops::mask_part(&mask, rect)) {
            let [pr, pg, pb, pa] = px;
            if m == 0 {
                continue;
            }
            // the colour over what is there, as much as the path covers it (only where there is
            // paint, with the alpha locked), as filling the selection lays it
            let k = f32::from(m) / 255.0;
            let a = f32::from(*pa) / 255.0;
            let (cover, out_a) = if alpha_lock { (k * a, a) } else { (k, k + a * (1.0 - k)) };
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            for (dst, src) in [(&mut *pr, r), (&mut *pg, g), (&mut *pb, b)] {
                *dst = byte(src * cover + f32::from(*dst) / 255.0 * (1.0 - k));
            }
            *pa = byte(out_a);
        }
        let Some(canvas) = self.canvas.as_mut() else { return false };
        canvas.name_next_step(crate::message!("fill path"));
        canvas.write_layer_part(layer, rect, pixels);
        self.flush();
        self.revision += 1;
        true
    }

    /// What `path` encloses (an open path closed straight) becomes the selection, replacing the
    /// one there is, as one undo step. False where it encloses nothing on the canvas.
    fn pen_select(&mut self, path: &PenPath) -> bool {
        if !path.usable() {
            return false;
        }
        let mask = Mask::polygon(self.doc.width(), self.doc.height(), &path.outline());
        if mask.is_empty() {
            return false;
        }
        self.finish_stroke();
        self.settle();
        let before = self.selection.clone();
        self.selection = Some(mask);
        self.record_selection(before, crate::message!("path selection"));
        true
    }
}

#[uniffi::export]
impl CanvasSession {
    /// Every pen path kept in the artwork, layer by layer from the bottom, each layer's in the
    /// order they were kept.
    pub fn pen_paths(&self) -> Vec<PenPathInfo> {
        let st = self.shared.lock();
        st.doc
            .layers()
            .iter()
            .flat_map(|layer| {
                layer.paths.iter().map(move |path| PenPathInfo {
                    id: path.id,
                    layer: layer.id.0,
                    name: path.name.clone(),
                    closed: path.closed,
                    anchors: path.anchors.iter().map(PenAnchorInfo::from).collect(),
                })
            })
            .collect()
    }

    /// Keeps a pen path: `id` 0 (or an id no path has) a new one on the current layer, else the
    /// path with that id as it now is, on the layer it is kept with. One undo step. The id it is
    /// kept under, or 0 where it couldn't be kept (fewer than one anchor, or the layer holding
    /// as many paths as one keeps).
    pub fn pen_save_path(&self, id: u64, closed: bool, anchors: Vec<PenAnchorInfo>) -> u64 {
        if anchors.is_empty() {
            return 0;
        }
        let anchors: Vec<PenAnchor> = anchors.into_iter().map(PenAnchor::from).collect();
        self.change(crate::message!("pen path"), |doc| {
            let name = doc
                .pen_path(id)
                .map(|(_, kept)| kept.name.clone())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| {
                    let count = doc.layers().iter().map(|l| l.paths.len()).sum::<usize>() + 1;
                    crate::trf("Path {0}", &[("0", &count)])
                });
            doc.keep_pen_path(doc.current(), PenPath { id, name, closed, anchors })
        })
        .map(|kept| {
            // a vector mask using this path is drawn again as the path is edited
            let mut guard = self.shared.lock();
            guard.vector_masks_follow(kept);
            self.shared.frame(&mut guard);
            kept
        })
        .unwrap_or(0)
    }

    /// Takes pen path `id` out of the artwork, as one undo step; false if there is none.
    pub fn pen_delete_path(&self, id: u64) -> bool {
        let done = self.change(crate::message!("delete path"), |doc| doc.remove_pen_path(id).then_some(true)).unwrap_or(false);
        if done {
            let mut guard = self.shared.lock();
            guard.vector_masks_follow(id);
            self.shared.frame(&mut guard);
        }
        done
    }

    /// Strokes pen path `id` on the layer it is kept with, with the paint brush, colour and size
    /// as they stand. False where there is no such path, or its layer takes no paint now.
    pub fn pen_stroke_path(&self, id: u64) -> bool {
        let mut guard = self.shared.lock();
        let st = &mut *guard;
        let Some((layer, path)) = st.doc.pen_path(id).map(|(layer, path)| (layer, path.clone())) else {
            return false;
        };
        let done = st.pen_stroke(layer, &path);
        if done {
            self.shared.frame(st);
        }
        done
    }

    /// Fills what pen path `id` encloses with the paint colour, on the layer it is kept with.
    /// False where there is no such path, or its layer takes no paint now.
    pub fn pen_fill_path(&self, id: u64) -> bool {
        let mut guard = self.shared.lock();
        let st = &mut *guard;
        let Some((layer, path)) = st.doc.pen_path(id).map(|(layer, path)| (layer, path.clone())) else {
            return false;
        };
        let done = st.pen_fill(layer, &path);
        if done {
            self.shared.frame(st);
        }
        done
    }

    /// Pen path `id` renamed, as one undo step; false where there is no such path or the
    /// name is empty once trimmed.
    pub fn pen_rename_path(&self, id: u64, name: String) -> bool {
        let name = name.trim().to_owned();
        if name.is_empty() {
            return false;
        }
        self.change(crate::message!("rename path"), |doc| {
            let (layer, kept) = doc.pen_path(id).map(|(layer, kept)| (layer, kept.clone()))?;
            doc.keep_pen_path(layer, PenPath { name, ..kept }).map(|_| true)
        })
        .unwrap_or(false)
    }

    /// The selection traced into a new closed pen path on the current layer, as one undo
    /// step: its largest outline, simplified so anchors stay editable. The id it is kept
    /// under, or 0 where there is no selection to trace.
    pub fn pen_path_from_selection(&self) -> u64 {
        let outline = {
            let st = self.shared.lock();
            let Some(mask) = st.selection.as_ref().filter(|m| !m.is_empty()) else { return 0 };
            selection_outline(mask)
        };
        let Some(outline) = outline else { return 0 };
        let anchors: Vec<PenAnchor> = outline.into_iter().map(PenAnchor::corner).collect();
        self.change(crate::message!("path from selection"), |doc| {
            let count = doc.layers().iter().map(|l| l.paths.len()).sum::<usize>() + 1;
            let name = crate::trf("Path {0}", &[("0", &count)]);
            doc.keep_pen_path(doc.current(), PenPath { id: 0, name, closed: true, anchors })
        })
        .unwrap_or(0)
    }

    /// What pen path `id` encloses becomes the selection. False where there is no such path, or
    /// it encloses nothing on the canvas.
    pub fn pen_select_path(&self, id: u64) -> bool {
        let mut guard = self.shared.lock();
        let st = &mut *guard;
        let Some(path) = st.doc.pen_path(id).map(|(_, path)| path.clone()) else { return false };
        let done = st.pen_select(&path);
        if done {
            self.shared.frame(st);
        }
        done
    }
}

/// The largest outline of `mask` (cells at least half covered), its boundary edges chained
/// round and simplified (Douglas–Peucker, widening until anchors stay editable). None where
/// the mask covers nothing.
fn selection_outline(mask: &Mask) -> Option<Vec<Vec2>> {
    use std::collections::HashMap;
    let (w, h) = (mask.width as i32, mask.height as i32);
    let inside = |x: i32, y: i32| {
        x >= 0 && y >= 0 && x < w && y < h && mask.data.get((y * w + x) as usize).is_some_and(|&v| v >= 128)
    };
    // a directed edge along each side of a covered cell whose neighbour is not covered,
    // the covered side kept on the right so edges chain head to tail
    let mut edges: HashMap<(i32, i32), Vec<(i32, i32)>> = HashMap::new();
    let mut add = |edges: &mut HashMap<(i32, i32), Vec<(i32, i32)>>, from: (i32, i32), to: (i32, i32)| {
        edges.entry(from).or_default().push(to);
    };
    for y in 0..h {
        for x in 0..w {
            if !inside(x, y) {
                continue;
            }
            if !inside(x, y - 1) {
                add(&mut edges, (x, y), (x + 1, y));
            }
            if !inside(x + 1, y) {
                add(&mut edges, (x + 1, y), (x + 1, y + 1));
            }
            if !inside(x, y + 1) {
                add(&mut edges, (x + 1, y + 1), (x, y + 1));
            }
            if !inside(x - 1, y) {
                add(&mut edges, (x, y + 1), (x, y));
            }
        }
    }
    // chain the edges into loops, keeping the one enclosing the most area
    let mut best: Vec<Vec2> = Vec::new();
    let mut best_area = 0.0f32;
    while let Some((&start, _)) = edges.iter().find(|(_, tos)| !tos.is_empty()) {
        let mut loop_pts = vec![start];
        let mut at = start;
        loop {
            let Some(tos) = edges.get_mut(&at) else { break };
            let Some(next) = tos.pop() else { break };
            if next == start {
                break;
            }
            loop_pts.push(next);
            at = next;
            if loop_pts.len() > mask.data.len() + 4 {
                break;
            }
        }
        if loop_pts.len() < 3 {
            continue;
        }
        let area = loop_pts
            .iter()
            .zip(loop_pts.iter().cycle().skip(1))
            .map(|(a, b)| (a.0 * b.1 - b.0 * a.1) as f32)
            .sum::<f32>()
            .abs()
            / 2.0;
        if area > best_area {
            best_area = area;
            best = loop_pts.into_iter().map(|(x, y)| Vec2::new(x as f32, y as f32)).collect();
        }
    }
    if best.len() < 3 {
        return None;
    }
    // simplify, widening the tolerance until the anchor count is one a person can edit
    let mut tolerance = 1.5f32;
    loop {
        let kept = simplify_closed(&best, tolerance);
        if kept.len() <= 512 || tolerance > 64.0 {
            return (kept.len() >= 3).then_some(kept);
        }
        tolerance *= 2.0;
    }
}

/// `points` (a closed loop, first not repeated) simplified: collinear runs dropped, then
/// Douglas–Peucker from the point farthest from the first.
fn simplify_closed(points: &[Vec2], tolerance: f32) -> Vec<Vec2> {
    let mut straight: Vec<Vec2> = Vec::new();
    for (i, &p) in points.iter().enumerate() {
        let before = points[(i + points.len() - 1) % points.len()];
        let after = points[(i + 1) % points.len()];
        if (p - before).cross(after - p).abs() > 0.01 {
            straight.push(p);
        }
    }
    if straight.len() < 3 {
        return straight;
    }
    let far = straight
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| a.distance(straight[0]).total_cmp(&b.distance(straight[0])))
        .map(|(i, _)| i)
        .unwrap_or(0);
    let mut kept = vec![straight[0]];
    simplify_span(&straight[..=far], tolerance, &mut kept);
    let rest: Vec<Vec2> = straight[far..].iter().copied().chain([straight[0]]).collect();
    simplify_span(&rest, tolerance, &mut kept);
    kept.pop(); // the closing point is the first again
    kept
}

fn simplify_span(points: &[Vec2], tolerance: f32, kept: &mut Vec<Vec2>) {
    if points.len() < 2 {
        return;
    }
    let (a, b) = (points[0], points[points.len() - 1]);
    let span = b - a;
    let length = span.length();
    let (mut far, mut far_at) = (0.0f32, 0usize);
    for (i, &p) in points.iter().enumerate().skip(1).take(points.len().saturating_sub(2)) {
        let d = if length < 0.01 { p.distance(a) } else { (p - a).cross(span).abs() / length };
        if d > far {
            far = d;
            far_at = i;
        }
    }
    if far > tolerance && far_at > 0 {
        simplify_span(&points[..=far_at], tolerance, kept);
        simplify_span(&points[far_at..], tolerance, kept);
    } else {
        kept.push(b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{pixel, session};

    fn corner(x: f32, y: f32) -> PenAnchorInfo {
        PenAnchorInfo { x, y, in_x: x, in_y: y, out_x: x, out_y: y, kind: 2 }
    }

    fn square() -> Vec<PenAnchorInfo> {
        vec![corner(50.0, 50.0), corner(150.0, 50.0), corner(150.0, 150.0), corner(50.0, 150.0)]
    }

    #[test]
    fn a_path_is_kept_listed_edited_and_deleted() {
        let s = CanvasSession::new(200, 200);
        assert_eq!(s.pen_save_path(0, true, Vec::new()), 0, "no anchors, nothing kept");
        let id = s.pen_save_path(0, true, square());
        assert_ne!(id, 0);
        let paths = s.pen_paths();
        assert_eq!(paths.len(), 1);
        assert_eq!((paths[0].id, paths[0].closed, paths[0].anchors.len()), (id, true, 4));
        // edited under the same id, its name kept
        let mut moved = square();
        moved[0] = corner(40.0, 40.0);
        assert_eq!(s.pen_save_path(id, false, moved), id);
        let paths = s.pen_paths();
        assert_eq!(paths.len(), 1);
        assert!(!paths[0].closed && paths[0].anchors[0].x == 40.0);
        assert!(s.pen_delete_path(id));
        assert!(s.pen_paths().is_empty() && !s.pen_delete_path(id));
        assert!(!s.pen_stroke_path(id) && !s.pen_fill_path(id) && !s.pen_select_path(id));
    }

    #[test]
    fn a_path_is_renamed_and_the_selection_traced_into_one() {
        let Some(s) = session(200, 200) else { return };
        assert_eq!(s.pen_path_from_selection(), 0, "no selection, no path");
        let id = s.pen_save_path(0, true, square());
        assert!(s.pen_rename_path(id, "  Outline  ".to_owned()));
        assert_eq!(s.pen_paths()[0].name, "Outline");
        assert!(!s.pen_rename_path(id, "   ".to_owned()) && !s.pen_rename_path(999, "x".to_owned()));
        // the square selection traces back to a closed four-anchor path
        assert!(s.pen_select_path(id));
        let traced = s.pen_path_from_selection();
        assert_ne!(traced, 0);
        let paths = s.pen_paths();
        assert_eq!(paths.len(), 2);
        let made = paths.iter().find(|p| p.id == traced).unwrap();
        assert!(made.closed && made.anchors.len() == 4, "{made:?}");
        assert!(made.anchors.iter().all(|a| (40.0..=160.0).contains(&a.x) && (40.0..=160.0).contains(&a.y)));
        s.undo();
        assert_eq!(s.pen_paths().len(), 1, "undo takes the traced path back");
    }

    #[test]
    fn a_path_fills_selects_and_strokes_and_undo_takes_each_back() {
        let Some(s) = session(200, 200) else { return };
        s.set_color(1.0, 0.0, 0.0);
        let id = s.pen_save_path(0, true, square());
        assert_ne!(id, 0);
        // made the selection
        assert!(s.pen_select_path(id) && s.has_selection());
        // filled red inside it
        assert!(s.pen_fill_path(id));
        let centre = pixel(&s, 100, 100);
        assert!(centre[0] > 200 && centre[1] < 60 && centre[3] == 255, "filled: {centre:?}");
        assert!(pixel(&s, 20, 20)[0] > 200 && pixel(&s, 20, 20)[1] > 200, "outside stays paper");
        // undo takes the fill back, the path still there
        s.undo();
        assert!(pixel(&s, 100, 100)[1] > 200, "fill undone");
        assert_eq!(s.pen_paths().len(), 1);
        // stroked along its edge with the paint brush
        s.select_none();
        s.set_color(0.0, 0.0, 0.0);
        assert!(s.pen_stroke_path(id));
        assert!(pixel(&s, 100, 50)[0] < 100, "the top edge stroked: {:?}", pixel(&s, 100, 50));
        s.undo();
        assert!(pixel(&s, 100, 50)[0] > 200, "stroke undone");
    }
}
