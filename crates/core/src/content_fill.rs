//! Content-aware fill: the selection is filled with texture copied from around it, by a
//! PatchMatch-style search (propagation and random search over patch matches, voted back into
//! the hole, coarse to fine over a small pyramid). It is not AI generation: every pixel it lays
//! is copied or averaged from picture already there, so it continues texture, grain and simple
//! patterns well and invents nothing where a shape would have to be made up.
//!
//! The work runs on a thread of its own from a snapshot taken under the canvas lock, reporting
//! progress through atomics the app polls without taking the lock, and stops at the next check
//! when cancelled. Its result is written to the current layer as one undo step, and only if the
//! artwork is still as the snapshot found it (the revision, the current layer and the selection
//! unchanged): a fill that finishes over a changed canvas is dropped rather than laid over the
//! change. The search is bounded: it looks at the whole canvas only while the canvas is small
//! enough, otherwise at the selection and a margin round it, and a big region is searched at a
//! reduced resolution and scaled back up, so a huge selection fills softer rather than slower
//! without bound.
//!
//! Which of that picture may be copied from is the sampling area, as Photoshop's
//! Content-Aware Fill workspace has it (and PhotoCraft, whose workspace this follows in
//! outline): Auto keeps the parts of the picture that look like what stands round the
//! selection, Rectangular takes everything round it, and Custom takes only where the
//! user painted. The automatic area is a plainer likeness of PhotoCraft's: local colour
//! and contrast round the selection are clustered and picture near a cluster is kept,
//! without its graph cut, so its boundary follows the picture less closely.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;

use procraft_engine::document::{LayerId, LayerKind};
use procraft_engine::geom::IRect;
use procraft_engine::selection::Mask;

use crate::{CanvasSession, State};

/// Where a content-aware fill copies its texture from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ContentFillSample {
    /// The current layer's own pixels round the selection.
    CurrentLayer,
    /// Every visible layer composited (the background left out), as the picture shows; the
    /// result is still written to the current layer alone.
    AllLayers,
}

/// Which picture round the selection a content-aware fill may copy from: the sampling
/// area of Photoshop's Content-Aware Fill workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ContentFillArea {
    /// What looks like the picture round the selection, worked out from its local
    /// colour and contrast; picture unlike it is left out.
    Auto,
    /// Everything round the selection, as the fill always worked.
    Rectangular,
    /// Only where the user painted the sampling area (see [`ContentFillStroke`]).
    Custom,
}

/// One stroke painting a custom sampling area: its path in canvas pixels (x, y pairs),
/// the brush's radius in canvas pixels, and whether it adds to the area or takes away.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ContentFillStroke {
    pub points: Vec<f32>,
    pub radius: f32,
    pub add: bool,
}

/// How a content-aware fill stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ContentFillState {
    Idle,
    Running,
    Done,
    Cancelled,
    /// It could not fill: too little unselected picture round the selection to copy from, or
    /// the canvas changed while it worked and its result was dropped.
    Failed,
}

/// A content-aware fill as it stands, for the app's progress card: its state, and how far it
/// has come (0..1) while it runs.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct ContentFillStatus {
    pub state: ContentFillState,
    pub progress: f32,
}

// (0: idle, as a job starts)
const RUNNING: u8 = 1;
const DONE: u8 = 2;
const CANCELLED: u8 = 3;
const FAILED: u8 = 4;

/// The one content-aware fill a session may have under way, read and told without the canvas
/// lock (the app polls it for its card while the fill's thread works).
#[derive(Default)]
pub(crate) struct ContentFillJob {
    state: AtomicU8,
    /// How far it has come (0..1, an f32's bits).
    progress: AtomicU32,
    cancelled: AtomicBool,
    /// Which fill is under way, so a thread finishing late never speaks for a newer one.
    generation: AtomicU64,
}

impl ContentFillJob {
    /// A fill begins, if none is under way: its generation, or none.
    fn begin(&self) -> Option<u64> {
        loop {
            let state = self.state.load(Ordering::SeqCst);
            if state == RUNNING {
                return None;
            }
            if self
                .state
                .compare_exchange(state, RUNNING, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
            {
                self.cancelled.store(false, Ordering::SeqCst);
                self.progress.store(0f32.to_bits(), Ordering::SeqCst);
                return Some(self.generation.fetch_add(1, Ordering::SeqCst).saturating_add(1));
            }
        }
    }

    fn is_current(&self, generation: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == generation
    }

    fn set_progress(&self, generation: u64, progress: f32) {
        if self.is_current(generation) {
            self.progress
                .store(progress.clamp(0.0, 1.0).to_bits(), Ordering::SeqCst);
        }
    }

    fn finish(&self, generation: u64, state: u8) {
        if self.is_current(generation) {
            if state == DONE {
                self.progress.store(1f32.to_bits(), Ordering::SeqCst);
            }
            self.state.store(state, Ordering::SeqCst);
        }
    }

    fn cancel(&self) {
        if self.state.load(Ordering::SeqCst) == RUNNING {
            self.cancelled.store(true, Ordering::SeqCst);
        }
    }

    fn is_cancelled(&self, generation: u64) -> bool {
        self.is_current(generation) && self.cancelled.load(Ordering::SeqCst)
    }

    pub(crate) fn status(&self) -> ContentFillStatus {
        let state = match self.state.load(Ordering::SeqCst) {
            RUNNING => ContentFillState::Running,
            DONE => ContentFillState::Done,
            CANCELLED => ContentFillState::Cancelled,
            FAILED => ContentFillState::Failed,
            _ => ContentFillState::Idle,
        };
        ContentFillStatus {
            state,
            progress: f32::from_bits(self.progress.load(Ordering::SeqCst)).clamp(0.0, 1.0),
        }
    }
}

/// What a fill's thread works from: the picture round the selection and the selection itself,
/// as they were when it began.
struct Snapshot {
    /// The region read, canvas pixels: the selection's box with a margin round it, or the
    /// whole canvas while it is small enough to search whole.
    region: IRect,
    /// The selection's own box inside the region, where the result is written.
    write: IRect,
    /// The texture copied from (premultiplied RGBA8, the region's rows).
    source: Vec<u8>,
    /// The current layer as it was (the same shape), what the fill is blended into.
    target: Vec<u8>,
    /// The selection's coverage over the region, a byte a pixel.
    mask: Vec<u8>,
    /// The sampling area over the region for a custom area; empty for the others,
    /// whose area is worked out from the picture when the fill runs.
    sample_mask: Vec<bool>,
    area: ContentFillArea,
    alpha_lock: bool,
    layer: LayerId,
    revision: u64,
    selection: Mask,
}

/// The whole canvas is searched while it is at most this many pixels; a bigger canvas is
/// searched round the selection only.
const WHOLE_CANVAS_PIXELS: u64 = 2_600_000;
/// The margin of picture round the selection a fill on a big canvas copies from, at most.
const MARGIN_MOST: i32 = 256;

/// A custom sampling area painted by `strokes`, over `region`: a stroke stamps its
/// brush along its path, adding to the area or taking away, in the order painted.
fn painted_area(region: IRect, strokes: &[ContentFillStroke]) -> Vec<bool> {
    let (rw, rh) = (region.width() as usize, region.height() as usize);
    let mut area = vec![false; rw * rh];
    for stroke in strokes {
        let radius = stroke.radius.clamp(1.0, 4096.0);
        let points: Vec<(f32, f32)> = stroke
            .points
            .chunks_exact(2)
            .filter(|pair| pair[0].is_finite() && pair[1].is_finite())
            .map(|pair| (pair[0], pair[1]))
            .collect();
        // stamp along each stretch of the path, close enough that no gap shows
        let mut stamps: Vec<(f32, f32)> = Vec::new();
        for pair in points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let length = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
            let steps = (length / (radius * 0.5).max(1.0)).ceil() as usize;
            for step in 0..steps.max(1) {
                let t = step as f32 / steps.max(1) as f32;
                stamps.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
            }
        }
        if let Some(last) = points.last() {
            stamps.push(*last);
        }
        for (cx, cy) in stamps {
            let x0 = ((cx - radius).floor() as i32).max(region.x0);
            let x1 = ((cx + radius).ceil() as i32).min(region.x1 - 1);
            let y0 = ((cy - radius).floor() as i32).max(region.y0);
            let y1 = ((cy + radius).ceil() as i32).min(region.y1 - 1);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                    if dx * dx + dy * dy <= radius * radius {
                        area[(y - region.y0) as usize * rw + (x - region.x0) as usize] = stroke.add;
                    }
                }
            }
        }
    }
    area
}

impl State {
    /// Whether the current layer takes a content-aware fill's pixels: an ordinary paint layer,
    /// not locked, and not one whose pixels are drawn from what it holds (text, a plugin's
    /// items, a filter, a smart picture), which writing pixels into would fight.
    fn content_fill_layer(&self) -> Option<LayerId> {
        let current = self.doc.current();
        let layer = self.doc.layer(current)?;
        (layer.kind == LayerKind::Paint && !layer.drawn_from_data() && !self.doc.is_locked(current))
            .then_some(current)
    }

    /// The snapshot a fill sampling `sample` works from; none when there is no selection, the
    /// current layer can't take the result, a model is shown (the selection there is over its
    /// surfaces, not this layer's pixels), or the picture can't be read.
    fn content_fill_snapshot(
        &mut self,
        sample: ContentFillSample,
        area: ContentFillArea,
        strokes: &[ContentFillStroke],
    ) -> Option<Snapshot> {
        if self.scene_shown() {
            return None;
        }
        let layer = self.content_fill_layer()?;
        let selection = self.selection.clone().filter(|m| !m.is_empty())?;
        let bounds = crate::layer_ops::mask_rect(&selection)?;
        let (w, h) = (self.doc.width(), self.doc.height());
        let mut region = if u64::from(w) * u64::from(h) <= WHOLE_CANVAS_PIXELS {
            IRect::from_size(w, h)
        } else {
            let margin = (bounds.width().max(bounds.height()) as i32 / 2).clamp(48, MARGIN_MOST);
            IRect::new(bounds.x0 - margin, bounds.y0 - margin, bounds.x1 + margin, bounds.y1 + margin)
                .intersect(IRect::from_size(w, h))
        };
        // a painted sampling area may reach past that margin: the region takes it in
        if area == ContentFillArea::Custom {
            for stroke in strokes {
                let r = stroke.radius.clamp(1.0, 4096.0).ceil() as i32;
                for pair in stroke.points.chunks_exact(2) {
                    let (x, y) = (pair[0], pair[1]);
                    if x.is_finite() && y.is_finite() {
                        region = region.union(
                            IRect::new(x as i32 - r, y as i32 - r, x as i32 + r + 1, y as i32 + r + 1)
                                .intersect(IRect::from_size(w, h)),
                        );
                    }
                }
            }
        }
        if region.is_empty() {
            return None;
        }
        let target = self.layer_part(layer, region)?;
        let source = match sample {
            ContentFillSample::CurrentLayer => target.clone(),
            ContentFillSample::AllLayers => self.seen_layers_part(region)?,
        };
        let pixels = region.width() as usize * region.height() as usize;
        if target.len() != pixels * 4 || source.len() != pixels * 4 {
            return None;
        }
        Some(Snapshot {
            region,
            write: bounds,
            source,
            target,
            mask: crate::layer_ops::mask_part(&selection, region),
            sample_mask: if area == ContentFillArea::Custom {
                painted_area(region, strokes)
            } else {
                Vec::new()
            },
            area,
            alpha_lock: self.doc.layer(layer).is_some_and(|l| l.alpha_lock),
            layer,
            revision: self.revision,
            selection,
        })
    }

    /// A finished fill's `pixels` (the region's rows) laid into the current layer over the
    /// selection's box, as one undo step; false, laying nothing, if the artwork has changed
    /// since the snapshot (or the layer can no longer take it).
    fn lay_content_fill(&mut self, snapshot: &Snapshot, pixels: &[u8]) -> bool {
        if self.revision != snapshot.revision
            || self.doc.current() != snapshot.layer
            || self.selection.as_ref() != Some(&snapshot.selection)
            || self.content_fill_layer() != Some(snapshot.layer)
        {
            return false;
        }
        let (region, write) = (snapshot.region, snapshot.write);
        let (rw, ww) = (region.width() as usize, write.width() as usize);
        let mut part = Vec::with_capacity(ww * write.height() as usize * 4);
        for y in write.y0..write.y1 {
            let row = ((y - region.y0) as usize * rw + (write.x0 - region.x0) as usize) * 4;
            let Some(slice) = pixels.get(row..row + ww * 4) else { return false };
            part.extend_from_slice(slice);
        }
        let Some(canvas) = self.canvas.as_mut() else { return false };
        canvas.name_next_step(crate::message!("Content-Aware Fill"));
        canvas.write_layer_part(snapshot.layer, write, part);
        self.flush();
        self.revision += 1;
        true
    }
}

#[uniffi::export]
impl CanvasSession {
    /// Starts filling the selection with texture copied from round it (see the module's note:
    /// PatchMatch, not AI generation), sampling `sample`, on a thread of its own; the result
    /// goes to the current layer as one undo step. False when it can't start: no selection,
    /// the current layer can't take the result, a model is shown, or a fill is already under
    /// way. [`CanvasSession::content_aware_fill_status`] says how it stands;
    /// [`CanvasSession::cancel_content_aware_fill`] stops it.
    pub fn start_content_aware_fill(
        &self,
        sample: ContentFillSample,
        area: ContentFillArea,
        strokes: Vec<ContentFillStroke>,
    ) -> bool {
        if self.shared.content_fill.status().state == ContentFillState::Running {
            return false;
        }
        let snapshot = {
            let mut guard = self.shared.lock();
            let st = &mut *guard;
            st.finish_stroke();
            st.settle();
            let Some(snapshot) = st.content_fill_snapshot(sample, area, &strokes) else { return false };
            // the snapshot read the picture as it is; a stroke settling above may have been a
            // step of its own, and the fill's guard goes by the revision after it
            snapshot
        };
        let Some(generation) = self.shared.content_fill.begin() else { return false };
        let shared = Arc::clone(&self.shared);
        let spawned = std::thread::Builder::new()
            .name("procraft-content-fill".to_owned())
            .spawn(move || {
                let job = &shared.content_fill;
                let filled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    fill_region(
                        snapshot.region.width() as usize,
                        snapshot.region.height() as usize,
                        &snapshot.source,
                        &snapshot.target,
                        &snapshot.mask,
                        snapshot.area,
                        &snapshot.sample_mask,
                        snapshot.alpha_lock,
                        &|progress| job.set_progress(generation, 0.05 + 0.9 * progress),
                        &|| job.is_cancelled(generation),
                    )
                }));
                let state = match filled {
                    Ok(Some(pixels)) if !job.is_cancelled(generation) => {
                        let mut guard = shared.lock();
                        let st = &mut *guard;
                        if st.lay_content_fill(&snapshot, &pixels) {
                            shared.frame(st);
                            DONE
                        } else if job.is_cancelled(generation) {
                            CANCELLED
                        } else {
                            FAILED
                        }
                    }
                    Ok(_) if job.is_cancelled(generation) => CANCELLED,
                    _ => FAILED,
                };
                job.finish(generation, state);
            });
        if spawned.is_err() {
            self.shared.content_fill.finish(generation, FAILED);
            return false;
        }
        true
    }

    /// How the content-aware fill stands (see [`ContentFillStatus`]), read without waiting on
    /// the canvas: the app polls it while its progress card shows.
    pub fn content_aware_fill_status(&self) -> ContentFillStatus {
        self.shared.content_fill.status()
    }

    /// Stops the content-aware fill under way at its next check; nothing is laid.
    pub fn cancel_content_aware_fill(&self) {
        self.shared.content_fill.cancel();
    }
}

// The search itself, on plain buffers so it can be tested without a canvas.

/// The most pixels a fill searches at its finest resolution: a bigger region is searched
/// scaled down and the result scaled back up (softer, in bounded time and memory).
const WORK_PIXELS_MOST: usize = 900_000;
/// The most selected pixels searched at the finest resolution, likewise.
const HOLE_PIXELS_MOST: usize = 260_000;
/// The patch half-width: patches are 5×5 at every level, reaching further at coarse levels.
const PATCH: i32 = 2;

/// Fills where `mask` selects in a `width` × `height` picture, copying texture from the
/// sampling `area` of `source` (`painted` the custom area's pixels, for
/// [`ContentFillArea::Custom`]), blended into `target` by the mask's coverage (the
/// target's alpha kept where `alpha_lock`): the region's pixels to write, or none when
/// the sampling area holds too little picture to copy from, or `cancelled` said to stop.
/// `progress` is told 0..1 as the levels go.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fill_region(
    width: usize,
    height: usize,
    source: &[u8],
    target: &[u8],
    mask: &[u8],
    area: ContentFillArea,
    painted: &[bool],
    alpha_lock: bool,
    progress: &dyn Fn(f32),
    cancelled: &dyn Fn() -> bool,
) -> Option<Vec<u8>> {
    let pixels = width.checked_mul(height)?;
    if width == 0 || height == 0 || source.len() != pixels * 4 || target.len() != pixels * 4 || mask.len() != pixels {
        return None;
    }
    let most = *mask.iter().max()?;
    if most == 0 {
        return None;
    }
    // what counts as the hole to fill: the selection's stronger half (a feathered selection
    // whose coverage never reaches half still fills its middle, its edges blended)
    let threshold = if most >= 128 { 128 } else { most / 2 + 1 };
    let hole: Vec<bool> = mask.iter().map(|&m| m >= threshold).collect();
    let hole_count = hole.iter().filter(|&&h| h).count();
    // the sampling area: everything unselected, what was painted, or what looks like
    // the picture round the selection
    let sample: Vec<bool> = match area {
        ContentFillArea::Rectangular => hole.iter().map(|&h| !h).collect(),
        ContentFillArea::Custom => {
            if painted.len() != pixels {
                return None;
            }
            painted.iter().zip(&hole).map(|(&p, &h)| p && !h).collect()
        }
        ContentFillArea::Auto => auto_sampling(width, height, source, &hole),
    };
    let sample_count = sample.iter().filter(|&&p| p).count();
    if hole_count == 0 || sample_count < 32 {
        return None;
    }
    let strict = area != ContentFillArea::Rectangular;
    // the resolution searched: scaled down until region and hole are both bounded
    let mut scale = 1usize;
    while pixels / (scale * scale) > WORK_PIXELS_MOST || hole_count / (scale * scale) > HOLE_PIXELS_MOST {
        scale += 1;
    }
    let work = Level::scaled(width, height, source, &hole, &sample, strict, scale);
    if work.candidates().len() < 8 {
        return None;
    }
    // the pyramid, finest first, then worked coarsest first
    let mut levels = vec![work];
    while levels.len() < 6 {
        let last = levels.last().unwrap();
        if last.width.min(last.height) <= 48 || last.hole_count() <= 64 {
            break;
        }
        let coarser = last.halved();
        if coarser.candidates().len() < 8 || coarser.hole_count() == 0 {
            break;
        }
        levels.push(coarser);
    }
    let total: f64 = levels.iter().map(|l| l.work_units()).sum();
    let mut done = 0f64;
    let mut filled: Option<Level> = None;
    for level in levels.into_iter().rev() {
        if cancelled() {
            return None;
        }
        let mut level = level;
        match &filled {
            // the coarser level's fill, scaled up, is this level's starting picture and its
            // matches' starting places
            Some(coarse) => level.take_from(coarse),
            None => level.diffuse(),
        }
        let units = level.work_units();
        let base = done;
        level.search(
            &|fraction| progress(((base + units * f64::from(fraction)) / total) as f32),
            cancelled,
        )?;
        done += units;
        progress((done / total) as f32);
        filled = Some(level);
    }
    let filled = filled?;
    progress(1.0);
    Some(blend(width, height, &filled, scale, target, mask, alpha_lock))
}

/// The filled picture (at the searched resolution, `scale` region pixels to one of its own)
/// scaled back to the region and blended into `target` by `mask`.
fn blend(
    width: usize,
    height: usize,
    filled: &Level,
    scale: usize,
    target: &[u8],
    mask: &[u8],
    alpha_lock: bool,
) -> Vec<u8> {
    let mut out = target.to_vec();
    for y in 0..height {
        // the searched picture's row this region row falls in, and how far to the next
        let fy = (y as f32 + 0.5) / scale as f32 - 0.5;
        let y0 = fy.floor();
        let ty = fy - y0;
        let (ya, yb) = (clamp_index(y0, filled.height), clamp_index(y0 + 1.0, filled.height));
        for x in 0..width {
            let i = y * width + x;
            let k = f32::from(mask[i]) / 255.0;
            if k <= 0.0 {
                continue;
            }
            let fx = (x as f32 + 0.5) / scale as f32 - 0.5;
            let x0 = fx.floor();
            let tx = fx - x0;
            let (xa, xb) = (clamp_index(x0, filled.width), clamp_index(x0 + 1.0, filled.width));
            let mut fill = [0f32; 4];
            for c in 0..4 {
                let top = lerp(f32::from(filled.img[(ya * filled.width + xa) * 4 + c]),
                    f32::from(filled.img[(ya * filled.width + xb) * 4 + c]), tx);
                let bottom = lerp(f32::from(filled.img[(yb * filled.width + xa) * 4 + c]),
                    f32::from(filled.img[(yb * filled.width + xb) * 4 + c]), tx);
                fill[c] = lerp(top, bottom, ty);
            }
            let px = &mut out[i * 4..i * 4 + 4];
            if alpha_lock {
                // the target's alpha is kept; the fill's colour is brought to that alpha
                let a = f32::from(px[3]);
                let k = k * a / 255.0;
                for c in 0..3 {
                    let brought = if fill[3] > 0.5 { fill[c] * a / fill[3] } else { 0.0 };
                    px[c] = byte(lerp(f32::from(px[c]), brought.min(a), k));
                }
            } else {
                for c in 0..4 {
                    px[c] = byte(lerp(f32::from(px[c]), fill[c], k));
                }
                // premultiplied: no channel past the alpha
                for c in 0..3 {
                    px[c] = px[c].min(px[3]);
                }
            }
        }
    }
    out
}

fn clamp_index(v: f32, size: usize) -> usize {
    (v as i32).clamp(0, size.saturating_sub(1) as i32) as usize
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn byte(v: f32) -> u8 {
    v.clamp(0.0, 255.0).round() as u8
}

/// A deterministic small random source (xorshift), so a fill is the same fill every time.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0.max(1);
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// A value in `0..bound`.
    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound.max(1) as u64) as usize
    }

    /// A value in `-bound..=bound`.
    fn around(&mut self, bound: i32) -> i32 {
        self.below((2 * bound + 1) as usize) as i32 - bound
    }
}

/// The automatic sampling area: picture that looks like what stands round the hole.
/// Each pixel is described by its local mean colour and local contrast (a 7×7 window);
/// the ring of picture round the hole is clustered into a handful of likenesses, and
/// unselected picture near one of them is kept, picture unlike all of them left out.
/// The hole's own edge always stays, so the fill can continue what touches it, and an
/// area too small to fill from falls back to everything round the hole. Worked out on
/// a copy no wider than 640, as PhotoCraft's workspace segments a smaller copy, and
/// spread back over the region.
fn auto_sampling(width: usize, height: usize, source: &[u8], hole: &[bool]) -> Vec<bool> {
    let pixels = width * height;
    let everything = || hole.iter().map(|&h| !h).collect::<Vec<bool>>();
    let hole_count = hole.iter().filter(|&&h| h).count();
    if hole_count == 0 || hole_count >= pixels {
        return everything();
    }
    // the smaller copy the area is worked out on
    let scale = ((width.max(height) as f32 / 640.0).ceil() as usize).max(1);
    let (w, h) = (width.div_ceil(scale), height.div_ceil(scale));
    let mut img = vec![0f32; w * h * 4];
    let mut small_hole = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            let (mut sum, mut known, mut holes, mut covered) = ([0f32; 4], 0f32, 0usize, 0usize);
            for sy in y * scale..((y + 1) * scale).min(height) {
                for sx in x * scale..((x + 1) * scale).min(width) {
                    let i = sy * width + sx;
                    covered += 1;
                    if hole[i] {
                        holes += 1;
                    } else {
                        known += 1.0;
                        for c in 0..4 {
                            sum[c] += f32::from(source[i * 4 + c]);
                        }
                    }
                }
            }
            let i = y * w + x;
            small_hole[i] = holes * 2 > covered;
            if known > 0.0 {
                for c in 0..4 {
                    img[i * 4 + c] = sum[c] / known / 255.0;
                }
            }
        }
    }
    // how far each pixel stands from the hole, by walking out from it
    let mut distance = vec![u32::MAX; w * h];
    let mut queue = std::collections::VecDeque::new();
    for i in 0..w * h {
        if small_hole[i] {
            distance[i] = 0;
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        let (x, y) = (i % w, i / w);
        for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
            if nx >= w || ny >= h {
                continue;
            }
            let n = ny * w + nx;
            if distance[n] == u32::MAX {
                distance[n] = distance[i] + 1;
                queue.push_back(n);
            }
        }
    }
    // each pixel's local mean colour and contrast, over a 7×7 window, by summed tables
    let feature = |x: usize, y: usize, summed: &[f64], squared: &[f64]| -> [f32; 5] {
        let (x0, y0) = (x.saturating_sub(3), y.saturating_sub(3));
        let (x1, y1) = ((x + 4).min(w), (y + 4).min(h));
        let stride = w + 1;
        let rect = |table: &[f64], c: usize| {
            let at = |xx: usize, yy: usize| table[(yy * stride + xx) * 4 + c];
            at(x1, y1) - at(x0, y1) - at(x1, y0) + at(x0, y0)
        };
        let count = ((x1 - x0) * (y1 - y0)) as f64;
        let mut out = [0f32; 5];
        let mut contrast = 0f64;
        for c in 0..4 {
            let mean = rect(summed, c) / count;
            out[c] = mean as f32;
            contrast += (rect(squared, c) / count - mean * mean).max(0.0);
        }
        out[4] = (contrast.sqrt() / 2.0) as f32;
        out
    };
    let (mut summed, mut squared) = (vec![0f64; (w + 1) * (h + 1) * 4], vec![0f64; (w + 1) * (h + 1) * 4]);
    for y in 0..h {
        let (mut row, mut row_sq) = ([0f64; 4], [0f64; 4]);
        for x in 0..w {
            for c in 0..4 {
                let v = f64::from(img[(y * w + x) * 4 + c]);
                row[c] += v;
                row_sq[c] += v * v;
                summed[((y + 1) * (w + 1) + x + 1) * 4 + c] =
                    summed[(y * (w + 1) + x + 1) * 4 + c] + row[c];
                squared[((y + 1) * (w + 1) + x + 1) * 4 + c] =
                    squared[(y * (w + 1) + x + 1) * 4 + c] + row_sq[c];
            }
        }
    }
    let features: Vec<[f32; 5]> = (0..w * h).map(|i| feature(i % w, i / w, &summed, &squared)).collect();
    // the ring round the hole: what the fill has to continue
    let small_holes = small_hole.iter().filter(|&&p| p).count().max(1);
    let ring_width = ((small_holes as f32).sqrt() / 4.0).clamp(4.0, 32.0) as u32;
    let ring: Vec<usize> = (0..w * h)
        .filter(|&i| !small_hole[i] && distance[i] <= ring_width)
        .collect();
    if ring.len() < 32 {
        return everything();
    }
    // the ring clustered into likenesses (k-means, seeded evenly through the ring
    // sorted by brightness, so it comes out the same every time)
    let clusters = 6usize.min(ring.len());
    let mut sorted = ring.clone();
    sorted.sort_by(|&a, &b| {
        let bright = |i: usize| features[i][0] + features[i][1] + features[i][2];
        bright(a).total_cmp(&bright(b))
    });
    let mut centres: Vec<[f32; 5]> = (0..clusters)
        .map(|k| features[sorted[(2 * k + 1) * sorted.len() / (2 * clusters)]])
        .collect();
    let apart = |a: &[f32; 5], b: &[f32; 5]| -> f32 {
        (0..5).map(|c| (a[c] - b[c]) * (a[c] - b[c])).sum::<f32>().sqrt()
    };
    let stride = (ring.len() / 20_000).max(1);
    for _ in 0..12 {
        let (mut sums, mut counts) = (vec![[0f64; 5]; clusters], vec![0usize; clusters]);
        for &i in ring.iter().step_by(stride) {
            let nearest = (0..clusters)
                .min_by(|&a, &b| apart(&features[i], &centres[a]).total_cmp(&apart(&features[i], &centres[b])))
                .unwrap_or(0);
            counts[nearest] += 1;
            for c in 0..5 {
                sums[nearest][c] += f64::from(features[i][c]);
            }
        }
        for k in 0..clusters {
            if counts[k] > 0 {
                for c in 0..5 {
                    centres[k][c] = (sums[k][c] / counts[k] as f64) as f32;
                }
            }
        }
    }
    let nearest_centre = |i: usize| {
        centres.iter().map(|centre| apart(&features[i], centre)).fold(f32::INFINITY, f32::min)
    };
    // how far from a likeness the ring itself stands: picture no further than that
    // (with room to spare) is kept
    let mut ring_apart: Vec<f32> = ring.iter().step_by(stride).map(|&i| nearest_centre(i)).collect();
    ring_apart.sort_by(f32::total_cmp);
    let typical = ring_apart.get(ring_apart.len() * 4 / 5).copied().unwrap_or(0.0);
    let reach = (typical * 1.6).clamp(0.07, 0.30);
    let mut small: Vec<bool> = (0..w * h)
        .map(|i| !small_hole[i] && (distance[i] <= 2 || nearest_centre(i) <= reach))
        .collect();
    // one majority pass, so single stray pixels do not speckle the area
    let speckled = small.clone();
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if small_hole[i] || distance[i] <= 2 {
                continue;
            }
            let (mut kept, mut round) = (0usize, 0usize);
            for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    round += 1;
                    kept += usize::from(speckled[ny * w + nx]);
                }
            }
            small[i] = kept * 2 >= round;
        }
    }
    // spread back over the region; an area too small to fill from gives up to everything
    let mut area = vec![false; pixels];
    for y in 0..height {
        for x in 0..width {
            let i = y * width + x;
            area[i] = !hole[i] && small[(y / scale).min(h - 1) * w + (x / scale).min(w - 1)];
        }
    }
    if area.iter().filter(|&&p| p).count() < hole_count / 2 {
        return everything();
    }
    area
}

/// One pyramid level: the picture (known pixels as they are, the hole's filled in as the
/// search goes), which pixels are the hole, and each hole pixel's best-matching patch centre
/// among the known picture (the nearest-neighbour field PatchMatch keeps).
struct Level {
    width: usize,
    height: usize,
    img: Vec<u8>,
    hole: Vec<bool>,
    /// The sampling area at this level: pixels a match may copy from.
    sample: Vec<bool>,
    /// A chosen sampling area (auto or painted): a match's patch must lie almost
    /// wholly in it, where the rectangular area's patches need only be mostly known.
    strict: bool,
    /// Best match per pixel (only hole pixels' are kept up), as a pixel index.
    nnf: Vec<i32>,
    /// Its patch distance.
    dist: Vec<f32>,
}

impl Level {
    /// The region scaled down by `scale` (1: as it is): a searched pixel is the mean of the
    /// sampling-area pixels it covers (of the known ones where it covers none of the
    /// area, so the picture round the hole still reads true), is the hole when most of
    /// what it covers is, and is in the sampling area when most of its known pixels are.
    fn scaled(
        width: usize,
        height: usize,
        source: &[u8],
        hole: &[bool],
        sample: &[bool],
        strict: bool,
        scale: usize,
    ) -> Level {
        let w = width.div_ceil(scale);
        let h = height.div_ceil(scale);
        let mut img = vec![0u8; w * h * 4];
        let mut level_hole = vec![false; w * h];
        let mut level_sample = vec![false; w * h];
        for y in 0..h {
            for x in 0..w {
                let (mut sum, mut known_sum) = ([0u32; 4], [0u32; 4]);
                let (mut sampled, mut known, mut holes, mut covered) = (0u32, 0u32, 0u32, 0u32);
                for sy in y * scale..((y + 1) * scale).min(height) {
                    for sx in x * scale..((x + 1) * scale).min(width) {
                        let i = sy * width + sx;
                        covered += 1;
                        if hole[i] {
                            holes += 1;
                        } else {
                            known += 1;
                            for c in 0..4 {
                                known_sum[c] += u32::from(source[i * 4 + c]);
                            }
                            if sample.get(i).copied().unwrap_or(false) {
                                sampled += 1;
                                for c in 0..4 {
                                    sum[c] += u32::from(source[i * 4 + c]);
                                }
                            }
                        }
                    }
                }
                let i = y * w + x;
                level_hole[i] = holes * 2 > covered;
                level_sample[i] = !level_hole[i] && sampled * 2 >= known.max(1) && sampled > 0;
                let (sum, count) = if sampled > 0 { (sum, sampled) } else { (known_sum, known) };
                if count > 0 {
                    for c in 0..4 {
                        img[i * 4 + c] = ((sum[c] + count / 2) / count) as u8;
                    }
                }
            }
        }
        Level {
            width: w,
            height: h,
            img,
            hole: level_hole,
            sample: level_sample,
            strict,
            nnf: vec![-1; w * h],
            dist: vec![f32::INFINITY; w * h],
        }
    }

    /// Half this level's size, as [`Level::scaled`] makes it from this level's pixels.
    fn halved(&self) -> Level {
        Level::scaled(self.width, self.height, &self.img, &self.hole, &self.sample, self.strict, 2)
    }

    fn hole_count(&self) -> usize {
        self.hole.iter().filter(|&&h| h).count()
    }

    /// Patch centres a match may land on: sampling-area pixels whose whole patch is on
    /// the picture and mostly (a chosen area: almost wholly) in the sampling area, so a
    /// match copies the area's picture, not the hole's own filling or picture left out.
    fn candidates(&self) -> Vec<i32> {
        let (w, h) = (self.width as i32, self.height as i32);
        // known pixels summed over rectangles, for each patch's known share
        let mut summed = vec![0i32; (self.width + 1) * (self.height + 1)];
        for y in 0..self.height {
            let mut row = 0i32;
            for x in 0..self.width {
                row += i32::from(self.sample[y * self.width + x]);
                summed[(y + 1) * (self.width + 1) + x + 1] =
                    summed[y * (self.width + 1) + x + 1] + row;
            }
        }
        let known_in = |x0: i32, y0: i32, x1: i32, y1: i32| {
            let stride = self.width + 1;
            summed[y1 as usize * stride + x1 as usize] - summed[y0 as usize * stride + x1 as usize]
                - summed[y1 as usize * stride + x0 as usize]
                + summed[y0 as usize * stride + x0 as usize]
        };
        let patch = (2 * PATCH + 1) * (2 * PATCH + 1);
        let mut out = Vec::new();
        for y in PATCH..h - PATCH {
            for x in PATCH..w - PATCH {
                let i = y as usize * self.width + x as usize;
                if self.sample[i]
                    && known_in(x - PATCH, y - PATCH, x + PATCH + 1, y + PATCH + 1) * 20
                        >= patch * if self.strict { 18 } else { 11 }
                {
                    out.push(i as i32);
                }
            }
        }
        out
    }

    /// Whether `centre` (a pixel index) may be matched to, as [`Level::candidates`] has it.
    fn candidate_ok(&self, centre: i32, summed: &[i32]) -> bool {
        let (x, y) = (centre % self.width as i32, centre / self.width as i32);
        if x < PATCH || y < PATCH || x >= self.width as i32 - PATCH || y >= self.height as i32 - PATCH {
            return false;
        }
        if !self.sample[centre as usize] {
            return false;
        }
        let stride = self.width + 1;
        let (x0, y0, x1, y1) = (
            (x - PATCH) as usize,
            (y - PATCH) as usize,
            (x + PATCH + 1) as usize,
            (y + PATCH + 1) as usize,
        );
        let known = summed[y1 * stride + x1] - summed[y0 * stride + x1] - summed[y1 * stride + x0]
            + summed[y0 * stride + x0];
        let patch = (2 * PATCH + 1) * (2 * PATCH + 1);
        known * 20 >= patch * if self.strict { 18 } else { 11 }
    }

    /// The sampling-area rectangle sums [`Level::candidate_ok`] reads.
    fn known_sums(&self) -> Vec<i32> {
        let mut summed = vec![0i32; (self.width + 1) * (self.height + 1)];
        for y in 0..self.height {
            let mut row = 0i32;
            for x in 0..self.width {
                row += i32::from(self.sample[y * self.width + x]);
                summed[(y + 1) * (self.width + 1) + x + 1] =
                    summed[y * (self.width + 1) + x + 1] + row;
            }
        }
        summed
    }

    /// The hole filled from the nearest sampling-area pixel each, as the coarsest level
    /// starts: a smooth-enough picture for the search to improve on, copied from the
    /// sampling area alone (picture left out of the area is walked through, not copied).
    fn diffuse(&mut self) {
        use std::collections::VecDeque;
        // each reached pixel with the sampling-area pixel its colour comes from
        let mut queue: VecDeque<(usize, usize)> = VecDeque::new();
        let mut reached = vec![false; self.width * self.height];
        for i in 0..self.hole.len() {
            if self.sample[i] {
                reached[i] = true;
                queue.push_back((i, i));
            }
        }
        while let Some((i, from)) = queue.pop_front() {
            let (x, y) = (i % self.width, i / self.width);
            for (nx, ny) in [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ] {
                if nx >= self.width || ny >= self.height {
                    continue;
                }
                let n = ny * self.width + nx;
                if !reached[n] {
                    reached[n] = true;
                    if self.hole[n] {
                        self.img.copy_within(from * 4..from * 4 + 4, n * 4);
                    }
                    queue.push_back((n, from));
                }
            }
        }
    }

    /// This level starts from the coarser level's fill: the hole's pixels scaled up from it,
    /// and each hole pixel's match starting where the coarser level's match for it scales to.
    fn take_from(&mut self, coarse: &Level) {
        for y in 0..self.height {
            for x in 0..self.width {
                let i = y * self.width + x;
                if !self.hole[i] {
                    continue;
                }
                let cx = (x / 2).min(coarse.width - 1);
                let cy = (y / 2).min(coarse.height - 1);
                let ci = cy * coarse.width + cx;
                let from: [u8; 4] = coarse.img[ci * 4..ci * 4 + 4].try_into().unwrap();
                self.img[i * 4..i * 4 + 4].copy_from_slice(&from);
                let matched = coarse.nnf[ci];
                if matched >= 0 {
                    let (mx, my) = (matched as usize % coarse.width, matched as usize / coarse.width);
                    let nx = (mx * 2 + x % 2).min(self.width - 1);
                    let ny = (my * 2 + y % 2).min(self.height - 1);
                    self.nnf[i] = (ny * self.width + nx) as i32;
                }
            }
        }
    }

    /// Roughly the search's cost at this level, for progress: hole pixels by rounds and passes.
    fn work_units(&self) -> f64 {
        let (rounds, passes) = self.rounds_passes();
        (self.hole_count() as f64 * (rounds * passes) as f64).max(1.0)
    }

    /// Search-and-vote rounds and PatchMatch passes a round at this level: the coarsest level
    /// (the smallest picture, where the fill's structure is decided) works hardest.
    fn rounds_passes(&self) -> (usize, usize) {
        if self.width.min(self.height) <= 64 {
            (3, 5)
        } else if self.width.min(self.height) <= 160 {
            (2, 4)
        } else {
            (2, 3)
        }
    }

    /// The PatchMatch search and voting at this level, from the picture and matches it starts
    /// with; none when cancelled.
    fn search(&mut self, progress: &dyn Fn(f32), cancelled: &dyn Fn() -> bool) -> Option<()> {
        let candidates = self.candidates();
        if candidates.is_empty() {
            return None;
        }
        let summed = self.known_sums();
        let hole: Vec<usize> = (0..self.hole.len()).filter(|&i| self.hole[i]).collect();
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ (self.width as u64) << 32 ^ self.height as u64
            ^ hole.len() as u64);
        // matches starting nowhere (the coarsest level, or scaled to somewhere unusable) start
        // at a candidate picked at random, as PatchMatch begins
        for &i in &hole {
            if self.nnf[i] < 0 || !self.candidate_ok(self.nnf[i], &summed) {
                self.nnf[i] = candidates[rng.below(candidates.len())];
            }
            self.dist[i] = self.patch_distance(i, self.nnf[i] as usize, f32::INFINITY);
        }
        let (rounds, passes) = self.rounds_passes();
        let steps = (rounds * passes).max(1) as f32;
        let mut step = 0f32;
        for _round in 0..rounds {
            for pass in 0..passes {
                if cancelled() {
                    return None;
                }
                self.pass(&hole, pass % 2 == 0, &summed, &mut rng, cancelled)?;
                step += 1.0;
                progress(step / steps);
            }
            self.vote(&hole);
            // the picture changed under the matches: their distances are measured again
            for &i in &hole {
                self.dist[i] = self.patch_distance(i, self.nnf[i] as usize, f32::INFINITY);
            }
        }
        Some(())
    }

    /// One PatchMatch pass over the hole (`forward`: top-left to bottom-right, propagating
    /// matches from the left and above; else the other way): each hole pixel tries its
    /// neighbours' matches shifted to it, then random places ever nearer its best match.
    fn pass(
        &mut self,
        hole: &[usize],
        forward: bool,
        summed: &[i32],
        rng: &mut Rng,
        cancelled: &dyn Fn() -> bool,
    ) -> Option<()> {
        let order: Vec<usize> = if forward { hole.to_vec() } else { hole.iter().rev().copied().collect() };
        let (w, h) = (self.width as i32, self.height as i32);
        // random search starts this far from the best match and halves: wide at a small level,
        // where a match may still be far off, narrower once the pyramid has placed it
        let reach = if w.min(h) <= 64 {
            (w.max(h) / 2).max(4)
        } else if w.min(h) <= 160 {
            (w.max(h) / 4).max(4)
        } else {
            // the pyramid has placed the matches by now: a nearer random search is enough,
            // and keeps a big hole's passes bounded
            32
        };
        for (n, &i) in order.iter().enumerate() {
            if n % 4096 == 0 && cancelled() {
                return None;
            }
            let (x, y) = ((i % self.width) as i32, (i / self.width) as i32);
            let neighbours: [(i32, i32); 2] =
                if forward { [(x - 1, y), (x, y - 1)] } else { [(x + 1, y), (x, y + 1)] };
            for (nx, ny) in neighbours {
                if nx < 0 || ny < 0 || nx >= w || ny >= h {
                    continue;
                }
                let neighbour = ny as usize * self.width + nx as usize;
                if !self.hole[neighbour] || self.nnf[neighbour] < 0 {
                    continue;
                }
                let matched = self.nnf[neighbour];
                let (mx, my) = (matched % w + (x - nx), matched / w + (y - ny));
                if mx >= 0 && my >= 0 && mx < w && my < h {
                    self.try_match(i, my * w + mx, summed);
                }
            }
            // random search round the best match so far, ever nearer
            let mut radius = reach;
            while radius >= 1 {
                let matched = self.nnf[i];
                let (mx, my) = (matched % w + rng.around(radius), matched / w + rng.around(radius));
                if mx >= 0 && my >= 0 && mx < w && my < h {
                    self.try_match(i, my * w + mx, summed);
                }
                radius /= 2;
            }
        }
        Some(())
    }

    /// `centre` as hole pixel `i`'s match, kept if its patch is the nearer.
    fn try_match(&mut self, i: usize, centre: i32, summed: &[i32]) {
        if centre == self.nnf[i] || !self.candidate_ok(centre, summed) {
            return;
        }
        let distance = self.patch_distance(i, centre as usize, self.dist[i]);
        if distance < self.dist[i] {
            self.nnf[i] = centre;
            self.dist[i] = distance;
        }
    }

    /// How unlike the patch at hole pixel `i` and the patch at `centre` are: the weighted mean
    /// squared difference of their premultiplied channels, known pixels counting in full and
    /// the hole's own filling at a quarter (it is what is being decided), nearer patch pixels
    /// counting more. Stops early past `worse_than`, returning more than it.
    fn patch_distance(&self, i: usize, centre: usize, worse_than: f32) -> f32 {
        let (w, h) = (self.width as i32, self.height as i32);
        let (x, y) = ((i % self.width) as i32, (i / self.width) as i32);
        let (cx, cy) = ((centre % self.width) as i32, (centre / self.width) as i32);
        let (mut sum, mut weights) = (0f32, 0f32);
        for dy in -PATCH..=PATCH {
            for dx in -PATCH..=PATCH {
                let (tx, ty) = (x + dx, y + dy);
                if tx < 0 || ty < 0 || tx >= w || ty >= h {
                    continue;
                }
                let t = ty as usize * self.width + tx as usize;
                let s = (cy + dy) as usize * self.width + (cx + dx) as usize;
                let spatial = 1.0 / (1.0 + (dx * dx + dy * dy) as f32);
                let weight = spatial * if self.hole[t] { 0.25 } else { 1.0 };
                let mut diff = 0f32;
                for c in 0..4 {
                    let d = f32::from(self.img[t * 4 + c]) - f32::from(self.img[s * 4 + c]);
                    diff += d * d;
                }
                sum += weight * diff / 4.0;
                weights += weight;
            }
            if weights > 0.0 && sum > worse_than * weights * 2.0 {
                return sum / weights;
            }
        }
        if weights > 0.0 { sum / weights } else { f32::INFINITY }
    }

    /// The hole's pixels made again from their matches: every hole patch votes its matched
    /// patch's pixels into the hole pixels it covers, nearer matches voting stronger, and each
    /// hole pixel takes the weighted mean of the votes it got.
    fn vote(&mut self, hole: &[usize]) {
        let mut sum = vec![0f32; self.width * self.height * 4];
        let mut weights = vec![0f32; self.width * self.height];
        let (w, h) = (self.width as i32, self.height as i32);
        for &i in hole {
            let centre = self.nnf[i];
            if centre < 0 {
                continue;
            }
            let (x, y) = ((i % self.width) as i32, (i / self.width) as i32);
            let (cx, cy) = (centre % w, centre / w);
            // a match whose patch differs by about 12 levels a channel votes half as strongly
            // as a perfect one
            let strength = 1.0 / (1.0 + self.dist[i] / 144.0);
            for dy in -PATCH..=PATCH {
                for dx in -PATCH..=PATCH {
                    let (tx, ty) = (x + dx, y + dy);
                    if tx < 0 || ty < 0 || tx >= w || ty >= h {
                        continue;
                    }
                    let t = ty as usize * self.width + tx as usize;
                    if !self.hole[t] {
                        continue;
                    }
                    let s = (cy + dy) as usize * self.width + (cx + dx) as usize;
                    let weight = strength / (1.0 + (dx * dx + dy * dy) as f32);
                    for c in 0..4 {
                        sum[t * 4 + c] += weight * f32::from(self.img[s * 4 + c]);
                    }
                    weights[t] += weight;
                }
            }
        }
        for &i in hole {
            if weights[i] > 0.0 {
                for c in 0..4 {
                    self.img[i * 4 + c] = byte(sum[i * 4 + c] / weights[i]);
                }
                for c in 0..3 {
                    self.img[i * 4 + c] = self.img[i * 4 + c].min(self.img[i * 4 + 3]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `side` × `side` picture of a repeating texture (checks and stripes, so a fill has
    /// something definite to continue), premultiplied and opaque.
    fn texture(side: usize) -> Vec<u8> {
        let mut img = vec![0u8; side * side * 4];
        for y in 0..side {
            for x in 0..side {
                let i = (y * side + x) * 4;
                let check = ((x / 4) + (y / 4)) % 2 == 0;
                img[i] = if check { 210 } else { 60 };
                img[i + 1] = ((x * 255) / side.max(1)) as u8;
                img[i + 2] = ((y * 255) / side.max(1)) as u8;
                img[i + 3] = 255;
            }
        }
        img
    }

    fn mean_abs_diff(a: &[u8], b: &[u8], mask: &[u8]) -> f32 {
        let (mut sum, mut count) = (0f64, 0usize);
        for (i, &m) in mask.iter().enumerate() {
            if m == 0 {
                continue;
            }
            for c in 0..3 {
                sum += f64::from(a[i * 4 + c].abs_diff(b[i * 4 + c]));
                count += 1;
            }
        }
        (sum / count.max(1) as f64) as f32
    }

    #[test]
    fn a_hole_in_a_texture_is_filled_from_round_it() {
        let side = 96usize;
        let original = texture(side);
        // the middle taken out of the source, as an object over the texture would be
        let mut source = original.clone();
        let mut mask = vec![0u8; side * side];
        for y in 36..60 {
            for x in 36..60 {
                let i = y * side + x;
                mask[i] = 255;
                source[i * 4..i * 4 + 4].copy_from_slice(&[255, 0, 0, 255]);
            }
        }
        let filled = fill_region(side, side, &source, &source, &mask, ContentFillArea::Rectangular, &[], false, &|_| {}, &|| false)
            .expect("the texture round the hole is there to copy");
        // the red is gone, and what replaced it is near the texture that was there: far nearer
        // than the red was, and nearer than a flat colour would be
        let red_gone = (36..60).all(|y| (36..60).all(|x| filled[(y * side + x) * 4 + 1] > 10));
        assert!(red_gone, "the object is still showing in the fill");
        let filled_diff = mean_abs_diff(&filled, &original, &mask);
        let object_diff = mean_abs_diff(&source, &original, &mask);
        eprintln!("content fill: mean difference from the texture {filled_diff:.1}, the object was {object_diff:.1}");
        assert!(filled_diff < object_diff / 2.0, "fill {filled_diff} against object {object_diff}");
        assert!(filled_diff < 45.0, "fill {filled_diff} is not close to the surrounding texture");
        // outside the selection nothing moved
        for i in 0..side * side {
            if mask[i] == 0 {
                assert_eq!(&filled[i * 4..i * 4 + 4], &source[i * 4..i * 4 + 4]);
            }
        }
    }

    #[test]
    fn a_flat_picture_fills_flat_and_a_whole_selection_cannot_fill() {
        let side = 64usize;
        let flat: Vec<u8> = [40, 120, 200, 255].repeat(side * side);
        let mut mask = vec![0u8; side * side];
        for y in 20..44 {
            for x in 20..44 {
                mask[y * side + x] = 255;
            }
        }
        let filled = fill_region(side, side, &flat, &flat, &mask, ContentFillArea::Rectangular, &[], false, &|_| {}, &|| false).unwrap();
        assert!(filled.chunks(4).all(|p| p == [40, 120, 200, 255]), "a flat picture fills flat");
        // nothing unselected to copy from
        let whole = vec![255u8; side * side];
        assert!(fill_region(side, side, &flat, &flat, &whole, ContentFillArea::Rectangular, &[], false, &|_| {}, &|| false).is_none());
        // and a cancelled fill lays nothing
        assert!(fill_region(side, side, &flat, &flat, &mask, ContentFillArea::Rectangular, &[], false, &|_| {}, &|| true).is_none());
    }

    #[test]
    fn progress_is_reported_and_the_alpha_lock_keeps_the_alpha() {
        let side = 80usize;
        let original = texture(side);
        let mut mask = vec![0u8; side * side];
        for y in 30..50 {
            for x in 30..50 {
                mask[y * side + x] = 255;
            }
        }
        // a target only half painted where selected: the lock keeps that alpha
        let mut target = original.clone();
        for (i, &m) in mask.iter().enumerate() {
            if m > 0 {
                target[i * 4 + 3] = 128;
                for c in 0..3 {
                    target[i * 4 + c] /= 2;
                }
            }
        }
        let seen = std::sync::Mutex::new(Vec::new());
        let filled = fill_region(
            side,
            side,
            &original,
            &target,
            &mask,
            ContentFillArea::Rectangular,
            &[],
            true,
            &|p| seen.lock().unwrap().push(p),
            &|| false,
        )
        .unwrap();
        let seen = seen.lock().unwrap();
        assert!(seen.len() > 2 && seen.iter().all(|p| (0.0..=1.0).contains(p)), "progress {seen:?}");
        assert_eq!(seen.last(), Some(&1.0));
        for (i, &m) in mask.iter().enumerate() {
            if m > 0 {
                assert_eq!(filled[i * 4 + 3], 128, "the alpha lock's alpha moved");
                assert!(filled[i * 4..i * 4 + 3].iter().all(|&c| c <= 128));
            }
        }
    }

    #[test]
    fn the_sampling_area_says_where_the_fill_copies_from() {
        // red texture on the left, blue on the right, a hole in the red
        let side = 128usize;
        let mut img = vec![0u8; side * side * 4];
        for y in 0..side {
            for x in 0..side {
                let i = (y * side + x) * 4;
                let grain = ((x * 7 + y * 13) % 40) as u8;
                if x < side / 2 {
                    img[i] = 190 + grain;
                    img[i + 2] = 30;
                } else {
                    img[i] = 30;
                    img[i + 2] = 190 + grain;
                }
                img[i + 3] = 255;
            }
        }
        let mut mask = vec![0u8; side * side];
        for y in 56..72 {
            for x in 40..56 {
                mask[y * side + x] = 255;
            }
        }
        let hole: Vec<bool> = mask.iter().map(|&m| m > 0).collect();
        // Auto keeps the red round the hole and leaves the blue out
        let auto = auto_sampling(side, side, &img, &hole);
        let share = |x0: usize, x1: usize| {
            let (mut kept, mut all) = (0usize, 0usize);
            for y in 0..side {
                for x in x0..x1 {
                    all += 1;
                    kept += usize::from(auto[y * side + x]);
                }
            }
            kept as f32 / all as f32
        };
        assert!(share(4, 36) > 0.8, "auto keeps the red: {}", share(4, 36));
        assert!(share(80, 124) < 0.2, "auto leaves the blue: {}", share(80, 124));
        // a painted area down the red side fills the hole red; nothing painted cannot fill
        let strokes = [ContentFillStroke { points: vec![16.0, 8.0, 16.0, 120.0], radius: 14.0, add: true }];
        let painted = painted_area(IRect::from_size(side as u32, side as u32), &strokes);
        assert!(painted[64 * side + 16] && !painted[64 * side + 100]);
        let filled = fill_region(
            side, side, &img, &img, &mask, ContentFillArea::Custom, &painted, false, &|_| {}, &|| false,
        )
        .expect("the painted area fills");
        let centre = (64 * side + 48) * 4;
        assert!(filled[centre] > 150 && filled[centre + 2] < 100, "filled from the painted red");
        assert!(fill_region(
            side, side, &img, &img, &mask, ContentFillArea::Custom, &vec![false; side * side], false, &|_| {}, &|| false,
        )
        .is_none());
        // Auto fills the same hole red too
        let filled = fill_region(
            side, side, &img, &img, &mask, ContentFillArea::Auto, &[], false, &|_| {}, &|| false,
        )
        .expect("the automatic area fills");
        assert!(filled[centre] > 150 && filled[centre + 2] < 100, "filled from the automatic area");
    }

    #[test]
    fn a_fill_lays_as_one_step_undo_takes_back() {
        let Some(s) = crate::tests::session(96, 96) else { return };
        let side = 96usize;
        let mut picture = texture(side);
        let mut mask = Mask::empty(96, 96);
        for y in 36..60 {
            for x in 36..60 {
                mask.data[y * side + x] = 255;
                picture[(y * side + x) * 4..(y * side + x) * 4 + 4].copy_from_slice(&[255, 0, 0, 255]);
            }
        }
        {
            let mut guard = s.shared.lock();
            let st = &mut *guard;
            let current = st.doc.current();
            st.canvas.as_mut().unwrap().write_layer_part(current, IRect::from_size(96, 96), picture);
            st.selection = Some(mask);
            st.flush();
        }
        assert!(
            s.start_content_aware_fill(ContentFillSample::CurrentLayer, ContentFillArea::Rectangular, Vec::new()),
            "the fill starts"
        );
        let began = std::time::Instant::now();
        while s.content_aware_fill_status().state == ContentFillState::Running {
            assert!(began.elapsed() < std::time::Duration::from_secs(20), "the fill never finished");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(s.content_aware_fill_status().state, ContentFillState::Done);
        let centre = |s: &CanvasSession| {
            let mut guard = s.shared.lock();
            let st = &mut *guard;
            let current = st.doc.current();
            st.layer_part(current, IRect::new(48, 48, 49, 49)).unwrap()
        };
        assert_ne!(centre(&s), vec![255, 0, 0, 255], "the red object is filled over");
        s.undo();
        assert_eq!(centre(&s), vec![255, 0, 0, 255], "one undo takes the whole fill back");
        s.redo();
        assert_ne!(centre(&s), vec![255, 0, 0, 255], "redo lays it again");
    }
}
