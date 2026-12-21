//! Stroke diagnostics: the last frames drawn, kept in a ring so the interface can show them
//! live (Prefs' Stroke diagnostics overlay) and a shared log can say how a stroke actually
//! went, frame by frame in aggregate. Each frame records how long it took from taking its
//! input to being shown, the input-to-shown delay of the stroke samples it showed (their
//! arrival at the session to the frame being shown: an estimate, as the hardware before the
//! session and the compositor's scan-out after it aren't in it), the processor time making
//! the stroke's stamps since the frame before, and the CPU time recording the composite and
//! frosted-glass passes (see `procraft_gpu::Canvas::last_timings`: recording, not the GPU
//! executing them, which the frame's wait for the GPU covers).
//!
//! Recording is a few additions under a lock of its own once a frame, whether the overlay is
//! showing or not, so turning it on mid-stroke still has the frames before it; the ring is
//! bounded ([`KEPT`]).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The most frames kept: ten seconds at 60 Hz, five at 120 Hz.
pub(crate) const KEPT: usize = 600;

/// One frame drawn and shown.
#[derive(Clone, Copy)]
pub(crate) struct FrameSample {
    pub shown: Instant,
    /// Taking its input to being shown.
    pub frame_ms: f32,
    /// The median arrival-to-shown delay of the stroke samples it showed; none where it
    /// showed no stroke sample.
    pub delay_ms: Option<f32>,
    /// Processor time making stamps since the frame before.
    pub stamps_ms: f32,
    /// CPU time recording the main composite passes.
    pub composite_ms: f32,
    /// CPU time recording the frosted-glass passes.
    pub frost_ms: f32,
    /// How long drawing it waited for the GPU to get through work sent before.
    pub gpu_wait_ms: f32,
    /// Stroke samples still waiting for a frame after this one.
    pub waiting: u32,
    /// The view had moved since the frame before (a pan, pinch or turn), so the frame is
    /// the composite under a new map: told apart from a stroke's frames, as the two lag
    /// for different reasons.
    pub pan: bool,
    /// What it composited (see `procraft_gpu::Canvas::last_composite_stats`): layers drawn
    /// into a composite, of them fx and filter layers, the rectangle made again in
    /// thousands of pixels, and whether around the cached pictures. A pan frame's are
    /// zero where nothing but the view changed.
    pub comp_layers: u32,
    pub comp_fx: u32,
    pub comp_filter: u32,
    pub comp_smart: u32,
    pub comp_area_kpx: u32,
    pub comp_cached: bool,
}

/// The artwork's layers by kind, as last read: what a lag report tells layer count from
/// layer kind by (many plain layers composite around the cached pictures; fx, filter and
/// non-normal layers above the current one composite live, and a vector layer's pixels
/// are a texture like a paint layer's once laid).
#[derive(Clone, Copy, Default)]
pub(crate) struct LayerCounts {
    pub total: u32,
    pub paint: u32,
    /// A plugin's layers (a vector layer among them), and those whose kind is a vector one.
    pub plugin: u32,
    pub vector: u32,
    pub smart: u32,
    pub text: u32,
    pub group: u32,
    pub mask: u32,
    pub filter: u32,
    pub fx: u32,
    /// Shown, and blended by a mode other than Normal.
    pub visible: u32,
    pub blend: u32,
}

/// The current tool's brush as last read, for telling a stroke's cost apart by where the
/// brush came from and what draws it: a stock brush with a plugin merely switched on, an
/// imported brush's own data (its shape/grain images at their file's size, a dual second,
/// many stamps a step), and a brush a plugin's engine draws are three different costs.
#[derive(Clone, Default)]
pub(crate) struct BrushDiag {
    /// "stock", "copy" (of a stock brush), "imported" (brought in or made), or
    /// "plugin engine" where a plugin's engine draws it.
    pub source: String,
    /// The outside engine that draws it (its plugin's id, a dot, its key); empty where
    /// the app's own engine does.
    pub engine: String,
    /// Its shape image's side in pixels (its file's full image where it has one, else
    /// the 256 a source holds; 0 for the round tip or a stock shape).
    pub shape_side: u32,
    /// Its grain image's side, as `shape_side` (0 for no grain of its own).
    pub grain_side: u32,
    pub dual: bool,
    /// Stamps laid a step (its shape's count).
    pub count: u32,
    /// How far apart its stamps land, of its diameter.
    pub spacing: f32,
}

/// The frames kept (see the module's doc).
#[derive(Default)]
pub(crate) struct Diagnostics {
    frames: VecDeque<FrameSample>,
    /// The canvas as last read (width, height, its layers by kind), for a snapshot taken
    /// while a frame holds the canvas and it can't be read without waiting.
    canvas: (u32, u32, LayerCounts),
    /// The current brush as last read, likewise.
    brush: BrushDiag,
}

impl Diagnostics {
    pub(crate) fn record(&mut self, frame: FrameSample) {
        if self.frames.len() >= KEPT {
            self.frames.pop_front();
        }
        self.frames.push_back(frame);
    }

    /// The kept frames, oldest first.
    #[cfg(test)]
    pub(crate) fn frames(&self) -> &VecDeque<FrameSample> {
        &self.frames
    }

    /// A snapshot now; `canvas` as just read, or none while the canvas is held (the last
    /// read stands).
    pub(crate) fn snapshot(
        &mut self,
        now: Instant,
        canvas: Option<((u32, u32, LayerCounts), BrushDiag)>,
    ) -> StrokeDiagnostics {
        if let Some((canvas, brush)) = canvas {
            self.canvas = canvas;
            self.brush = brush;
        }
        let (w, h, layers) = self.canvas;
        StrokeDiagnostics::of(&self.frames, now, w, h, &layers, &self.brush)
    }
}

/// Median, 95th percentile and most of `values` (nearest-rank); all zero for none.
fn spread(values: &[f32]) -> (f32, f32, f32) {
    if values.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable_by(f32::total_cmp);
    (
        crate::stroke_lag::nearest_rank(&sorted, 0.5),
        crate::stroke_lag::nearest_rank(&sorted, 0.95),
        *sorted.last().unwrap_or(&0.0),
    )
}

fn mean(values: &[f32]) -> f32 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f32>() / values.len() as f32
    }
}

impl crate::Shared {
    /// A frame was shown at `shown`: kept in the diagnostics ring. `frame_ms` is taking its
    /// input to being shown where no stroke was watched (a stroke's own is in `lag`);
    /// `composite_ms`/`frost_ms` are the CPU recording times of the render that showed it.
    pub(crate) fn record_frame(
        &self,
        shown: Instant,
        frame_ms: f32,
        lag: Option<crate::stroke_lag::ShownLag>,
        composite_ms: f32,
        frost_ms: f32,
        gpu_wait: Duration,
        pan: bool,
        comp: (u32, u32, u32, u32, u32, bool),
    ) {
        self.diagnostics.lock().record(FrameSample {
            shown,
            frame_ms: lag.map_or(frame_ms, |l| l.frame_ms),
            delay_ms: lag.and_then(|l| l.delay_ms),
            stamps_ms: lag.map_or(0.0, |l| l.stamps_ms),
            composite_ms,
            frost_ms,
            gpu_wait_ms: gpu_wait.as_secs_f32() * 1000.0,
            waiting: lag.map_or(0, |l| l.waiting),
            pan,
            comp_layers: comp.0,
            comp_fx: comp.1,
            comp_filter: comp.2,
            comp_smart: comp.3,
            comp_area_kpx: comp.4,
            comp_cached: comp.5,
        });
    }
}

/// What the stroke diagnostics overlay and its exported log show: the last frame drawn, and
/// the kept frames in aggregate. Times are milliseconds. A delay of -1 means the last frame
/// showed no stroke sample (or none has been drawn yet).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct StrokeDiagnostics {
    pub frame_ms: f32,
    pub frame_median_ms: f32,
    pub frame_p95_ms: f32,
    pub frame_max_ms: f32,
    /// Frames drawn a second over the last frames kept; 0 while none has been drawn lately
    /// (nothing changing draws nothing).
    pub fps: f32,
    /// Input to shown, estimated (see the module's doc): the last frame's median sample
    /// delay, and the kept frames'.
    pub input_delay_ms: f32,
    pub input_delay_median_ms: f32,
    pub input_delay_p95_ms: f32,
    pub input_delay_max_ms: f32,
    pub stamps_ms: f32,
    pub stamps_avg_ms: f32,
    pub stamps_max_ms: f32,
    pub composite_ms: f32,
    pub composite_avg_ms: f32,
    pub composite_max_ms: f32,
    pub frost_ms: f32,
    pub frost_avg_ms: f32,
    pub frost_max_ms: f32,
    pub gpu_wait_ms: f32,
    pub samples_waiting: u32,
    pub frames_kept: u32,
    pub canvas_width: u32,
    pub canvas_height: u32,
    pub layers: u32,
    /// Layers with an fx effect switched on.
    pub fx_layers: u32,
    /// The layers by kind (see [`LayerCounts`]).
    pub paint_layers: u32,
    pub plugin_layers: u32,
    pub vector_layers: u32,
    pub smart_layers: u32,
    pub text_layers: u32,
    pub group_layers: u32,
    pub mask_layers: u32,
    pub filter_layers: u32,
    pub visible_layers: u32,
    pub blend_layers: u32,
    /// The kept frames whose view had moved (pan, pinch, turn), and their frame times:
    /// a pan lagging while strokes don't, or the other way, says where the time goes.
    /// Their composite and frost recording times on average, too: a pan frame composites
    /// nothing where only the view changed, so a composite time there is a finding.
    pub pan_frames: u32,
    pub pan_frame_median_ms: f32,
    pub pan_frame_p95_ms: f32,
    pub pan_frame_max_ms: f32,
    pub pan_composite_avg_ms: f32,
    pub pan_frost_avg_ms: f32,
    /// The last frame drawn: whether its view had moved, and what it composited (layers,
    /// of them fx and filter, thousands of pixels made again, around the cached pictures).
    pub last_is_pan: bool,
    pub comp_layers: u32,
    pub comp_fx_layers: u32,
    pub comp_filter_layers: u32,
    pub comp_smart_layers: u32,
    pub comp_area_kpx: u32,
    pub comp_cached: bool,
    /// Where the current brush came from: "stock", "copy", "imported" or "plugin engine"
    /// (see [`BrushDiag`]).
    pub brush_source: String,
    /// The outside engine drawing it; empty for the app's own.
    pub brush_engine: String,
    /// Its shape/grain images' sides in pixels (0: none of its own).
    pub brush_shape_side: u32,
    pub brush_grain_side: u32,
    pub brush_dual: bool,
    /// Stamps a step, and how far apart they land (of its diameter).
    pub brush_count: u32,
    pub brush_spacing: f32,
}

impl StrokeDiagnostics {
    pub(crate) fn of(
        frames: &VecDeque<FrameSample>,
        now: Instant,
        canvas_width: u32,
        canvas_height: u32,
        layers: &LayerCounts,
        brush: &BrushDiag,
    ) -> Self {
        let last = frames.back().copied();
        let pick = |f: &dyn Fn(&FrameSample) -> f32| frames.iter().map(f).collect::<Vec<_>>();
        let frame_times = pick(&|f| f.frame_ms);
        let (frame_median_ms, frame_p95_ms, frame_max_ms) = spread(&frame_times);
        let delays: Vec<f32> = frames.iter().filter_map(|f| f.delay_ms).collect();
        let (input_delay_median_ms, input_delay_p95_ms, input_delay_max_ms) = spread(&delays);
        let pan: Vec<&FrameSample> = frames.iter().filter(|f| f.pan).collect();
        let pan_times: Vec<f32> = pan.iter().map(|f| f.frame_ms).collect();
        let (pan_frame_median_ms, pan_frame_p95_ms, pan_frame_max_ms) = spread(&pan_times);
        let stamps = pick(&|f| f.stamps_ms);
        let composite = pick(&|f| f.composite_ms);
        let frost = pick(&|f| f.frost_ms);
        // frames a second over the last two seconds of frames, while they are still coming
        let fps = match last {
            Some(last) if now.saturating_duration_since(last.shown) <= Duration::from_secs(1) => {
                let recent: Vec<&FrameSample> = frames
                    .iter()
                    .filter(|f| last.shown.saturating_duration_since(f.shown) <= Duration::from_secs(2))
                    .collect();
                match (recent.first(), recent.len()) {
                    (Some(first), n) if n > 1 => {
                        let span = last.shown.saturating_duration_since(first.shown).as_secs_f32();
                        if span > 0.0 { (n - 1) as f32 / span } else { 0.0 }
                    }
                    _ => 0.0,
                }
            }
            _ => 0.0,
        };
        StrokeDiagnostics {
            frame_ms: last.map_or(0.0, |f| f.frame_ms),
            frame_median_ms,
            frame_p95_ms,
            frame_max_ms,
            fps,
            input_delay_ms: last.and_then(|f| f.delay_ms).unwrap_or(-1.0),
            input_delay_median_ms,
            input_delay_p95_ms,
            input_delay_max_ms,
            stamps_ms: last.map_or(0.0, |f| f.stamps_ms),
            stamps_avg_ms: mean(&stamps),
            stamps_max_ms: spread(&stamps).2,
            composite_ms: last.map_or(0.0, |f| f.composite_ms),
            composite_avg_ms: mean(&composite),
            composite_max_ms: spread(&composite).2,
            frost_ms: last.map_or(0.0, |f| f.frost_ms),
            frost_avg_ms: mean(&frost),
            frost_max_ms: spread(&frost).2,
            gpu_wait_ms: last.map_or(0.0, |f| f.gpu_wait_ms),
            samples_waiting: last.map_or(0, |f| f.waiting),
            frames_kept: frames.len() as u32,
            canvas_width,
            canvas_height,
            layers: layers.total,
            fx_layers: layers.fx,
            paint_layers: layers.paint,
            plugin_layers: layers.plugin,
            vector_layers: layers.vector,
            smart_layers: layers.smart,
            text_layers: layers.text,
            group_layers: layers.group,
            mask_layers: layers.mask,
            filter_layers: layers.filter,
            visible_layers: layers.visible,
            blend_layers: layers.blend,
            pan_frames: pan.len() as u32,
            pan_frame_median_ms,
            pan_frame_p95_ms,
            pan_frame_max_ms,
            pan_composite_avg_ms: mean(&pan.iter().map(|f| f.composite_ms).collect::<Vec<_>>()),
            pan_frost_avg_ms: mean(&pan.iter().map(|f| f.frost_ms).collect::<Vec<_>>()),
            last_is_pan: last.is_some_and(|f| f.pan),
            comp_layers: last.map_or(0, |f| f.comp_layers),
            comp_fx_layers: last.map_or(0, |f| f.comp_fx),
            comp_filter_layers: last.map_or(0, |f| f.comp_filter),
            comp_smart_layers: last.map_or(0, |f| f.comp_smart),
            comp_area_kpx: last.map_or(0, |f| f.comp_area_kpx),
            comp_cached: last.is_some_and(|f| f.comp_cached),
            brush_source: brush.source.clone(),
            brush_engine: brush.engine.clone(),
            brush_shape_side: brush.shape_side,
            brush_grain_side: brush.grain_side,
            brush_dual: brush.dual,
            brush_count: brush.count,
            brush_spacing: brush.spacing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(shown: Instant, frame_ms: f32, delay_ms: Option<f32>) -> FrameSample {
        FrameSample {
            shown,
            frame_ms,
            delay_ms,
            stamps_ms: 1.0,
            composite_ms: 2.0,
            frost_ms: 0.5,
            gpu_wait_ms: 0.0,
            waiting: 3,
            pan: false,
            comp_layers: 0,
            comp_fx: 0,
            comp_filter: 0,
            comp_smart: 0,
            comp_area_kpx: 0,
            comp_cached: false,
        }
    }

    /// The snapshot: the last frame, medians over the ring, fps from the shown times while
    /// frames still come and 0 once they stop, and -1 delay where no sample was shown.
    #[test]
    fn a_snapshot_says_the_last_frame_and_the_ring() {
        let t0 = Instant::now();
        let mut diag = Diagnostics::default();
        for i in 0..11u64 {
            diag.record(frame(
                t0 + Duration::from_millis(i * 10),
                i as f32,
                (i > 0).then_some(i as f32 * 2.0),
            ));
        }
        let now = t0 + Duration::from_millis(100);
        let counts = LayerCounts { total: 7, paint: 5, vector: 1, plugin: 1, fx: 2, ..Default::default() };
        let s = StrokeDiagnostics::of(diag.frames(), now, 2048, 1536, &counts, &BrushDiag { source: "imported".into(), shape_side: 1024, dual: true, count: 4, ..Default::default() });
        assert_eq!((s.frame_ms, s.frame_median_ms, s.frame_max_ms), (10.0, 5.0, 10.0));
        assert_eq!((s.input_delay_ms, s.input_delay_median_ms), (20.0, 12.0));
        assert!((s.fps - 100.0).abs() < 0.1, "{}", s.fps);
        assert_eq!((s.frames_kept, s.canvas_width, s.fx_layers), (11, 2048, 2));
        assert_eq!((s.brush_source.as_str(), s.brush_shape_side, s.brush_dual, s.brush_count), ("imported", 1024, true, 4));
        // frames stopped: fps falls to 0, the last frame still said
        let later = StrokeDiagnostics::of(diag.frames(), now + Duration::from_secs(2), 0, 0, &LayerCounts::default(), &BrushDiag::default());
        assert_eq!((later.fps, later.frame_ms), (0.0, 10.0));
        // nothing drawn yet
        let empty = StrokeDiagnostics::of(&VecDeque::new(), now, 0, 0, &LayerCounts::default(), &BrushDiag::default());
        assert_eq!((empty.frame_ms, empty.input_delay_ms, empty.frames_kept), (0.0, -1.0, 0));
        // the ring stays bounded
        for i in 0..KEPT as u64 {
            diag.record(frame(t0 + Duration::from_millis(200 + i), 1.0, None));
        }
        assert_eq!(diag.frames().len(), KEPT);
    }

    /// Pan frames are told apart from the rest: their count and frame times, their
    /// composite time on average (nothing, where only the view moved), and the last
    /// frame's kind and what it composited.
    #[test]
    fn pan_frames_are_told_apart() {
        let t0 = Instant::now();
        let mut diag = Diagnostics::default();
        for i in 0..5u64 {
            let mut f = frame(t0 + Duration::from_millis(i * 10), 8.0 + i as f32, None);
            f.pan = i % 2 == 0;
            f.composite_ms = if f.pan { 0.0 } else { 4.0 };
            f.comp_layers = if f.pan { 0 } else { 9 };
            f.comp_area_kpx = if f.pan { 0 } else { 120 };
            diag.record(f);
        }
        let s = StrokeDiagnostics::of(
            diag.frames(),
            t0 + Duration::from_millis(40),
            0,
            0,
            &LayerCounts::default(),
            &BrushDiag::default(),
        );
        assert_eq!(s.pan_frames, 3);
        assert_eq!((s.pan_frame_median_ms, s.pan_frame_max_ms), (10.0, 12.0));
        assert_eq!(s.pan_composite_avg_ms, 0.0);
        assert!(s.last_is_pan);
        assert_eq!((s.comp_layers, s.comp_area_kpx), (0, 0));
    }
}
