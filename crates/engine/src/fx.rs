//! Photoshop-style layer effects (the fx panel): stroke, drop shadow, inner shadow, outer
//! glow, inner glow, bevel and emboss, satin, colour overlay, gradient overlay and pattern
//! overlay, each with its own switch and Photoshop's detailed settings, kept with the layer and
//! saved with the artwork, plus the blending options Photoshop keeps beside them (fill opacity,
//! the global light angle, and the advanced blending of [`BlendingOptions`]: channels,
//! knockout, Blend If and kin). Sizes and offsets are canvas pixels; colours and opacities are
//! 0..1 in the document's profile, as [`TextEffects`](crate::document::TextEffects) keeps them;
//! scales are ratios (1 is 100%); blend modes are [`BlendMode::id`](crate::document::BlendMode::id)
//! numbers.
//!
//! A text layer's stroke, drop shadow and outer glow are the very settings its text already
//! carries per stretch ([`TextEffects`](crate::document::TextEffects)): the fx panel reads and
//! writes those through [`LayerFx::from_text_effects`] / [`LayerFx::into_text_effects`] so the
//! two panels never hold rival copies. The other effects live here alone. On a layer that
//! isn't text all of them live here; PSD import maps a file's layer styles into the same shape.
//!
//! Compatibility: every detailed field is `serde(default)`, so a file written before a field
//! existed still reads. A missing blend mode reads as Normal (0) — the way the old renderer
//! drew every effect — rather than Photoshop's per-effect default (multiply shadows, screen
//! glows and so on), so an old file keeps its look; the per-effect Photoshop defaults live in
//! each struct's `Default`, which is what a newly made effect (and the panel's fresh
//! `LayerFxInfo`) starts from. A shadow's `angle`/`distance` are `-1` when a file predates
//! them, and [`LayerFx::sanitized`] derives them from the `dx`/`dy` such a file does carry
//! (the shadow falls opposite the light: `dx = -distance·cos(angle)`,
//! `dy = distance·sin(angle)`), then keeps `dx`/`dy` synced to them.

use crate::document::TextEffects;

fn one() -> f32 {
    1.0
}
fn minus_one() -> f32 {
    -1.0
}
fn global_light() -> f32 {
    120.0
}
fn altitude() -> f32 {
    30.0
}
fn half() -> f32 {
    0.5
}
fn yes() -> bool {
    true
}
fn all_channels() -> [bool; 3] {
    [true; 3]
}
fn full_range() -> [u8; 4] {
    [0, 0, 255, 255]
}

/// One point of a custom contour curve: `x` along the falloff and `y` the strength it gives
/// there, both 0..1. A contour with points of its own (the panel's curve editor, or a PSD's
/// curve points) is drawn by them instead of its preset; no points is the preset alone, as
/// files from before custom contours read.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ContourPoint {
    pub x: f32,
    pub y: f32,
}

impl Default for ContourPoint {
    fn default() -> Self {
        ContourPoint { x: 0.0, y: 0.0 }
    }
}

/// The most points a custom contour keeps (Photoshop's editor allows a handful; a file with
/// more is cut to this many, spread over its run).
pub const MOST_CONTOUR_POINTS: usize = 32;

/// A custom contour's points brought into range: finite, 0..1, in `x` order, no two at the
/// same `x` (the later wins, as dragging a point onto another leaves one there), at most
/// [`MOST_CONTOUR_POINTS`]. Fewer than two points is no custom curve at all.
pub fn sanitized_contour_points(points: &[ContourPoint]) -> Vec<ContourPoint> {
    let mut kept: Vec<ContourPoint> = points
        .iter()
        .filter(|p| p.x.is_finite() && p.y.is_finite())
        .map(|p| ContourPoint { x: p.x.clamp(0.0, 1.0), y: p.y.clamp(0.0, 1.0) })
        .collect();
    kept.sort_by(|a, b| a.x.total_cmp(&b.x));
    kept.dedup_by(|later, earlier| {
        if (later.x - earlier.x).abs() < 1e-4 {
            earlier.y = later.y;
            true
        } else {
            false
        }
    });
    if kept.len() > MOST_CONTOUR_POINTS {
        // spread over the run, the ends kept
        let last = kept.len() - 1;
        kept = (0..MOST_CONTOUR_POINTS)
            .map(|i| kept[i * last / (MOST_CONTOUR_POINTS - 1)])
            .collect();
    }
    if kept.len() < 2 { Vec::new() } else { kept }
}

/// A custom contour curve over a falloff `t` (0..1): straight runs between its points (as
/// Photoshop's contour editor draws them), flat past its ends. None for fewer than two
/// points, where the preset stands instead.
pub fn contour_points_curve(points: &[ContourPoint], t: f32) -> Option<f32> {
    if points.len() < 2 {
        return None;
    }
    let t = t.clamp(0.0, 1.0);
    let first = points.first()?;
    let last = points.last()?;
    if t <= first.x {
        return Some(first.y.clamp(0.0, 1.0));
    }
    if t >= last.x {
        return Some(last.y.clamp(0.0, 1.0));
    }
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if t <= b.x {
            let span = (b.x - a.x).max(1e-6);
            return Some((a.y + (b.y - a.y) * (t - a.x) / span).clamp(0.0, 1.0));
        }
    }
    Some(last.y.clamp(0.0, 1.0))
}

/// A contour as it is drawn: its custom points where it has them, else its preset.
pub fn contour_curve_of(preset: u8, points: &[ContourPoint], t: f32) -> f32 {
    contour_points_curve(points, t).unwrap_or_else(|| contour_curve(preset, t))
}

/// [`contour_curve_of`] with contour antialiasing (see [`contour_curve_aa`]).
pub fn contour_curve_of_aa(preset: u8, points: &[ContourPoint], t: f32, delta: f32) -> f32 {
    let d = delta.clamp(0.0, 0.25);
    (contour_curve_of(preset, points, t - d)
        + 2.0 * contour_curve_of(preset, points, t)
        + contour_curve_of(preset, points, t + d))
        * 0.25
}

/// How many entries a contour LUT holds (the GPU samples it, the CPU reads the same values).
pub const CONTOUR_LUT_SIZE: usize = 256;

/// A contour's curve as a 256-entry LUT over the falloff, custom points where it has them:
/// what the GPU shader samples for a custom contour, so both draw the same curve.
pub fn contour_lut(preset: u8, points: &[ContourPoint]) -> [u8; CONTOUR_LUT_SIZE] {
    let mut lut = [0u8; CONTOUR_LUT_SIZE];
    for (i, v) in lut.iter_mut().enumerate() {
        let t = i as f32 / (CONTOUR_LUT_SIZE - 1) as f32;
        *v = (contour_curve_of(preset, points, t).clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    lut
}

fn empty_string(s: &String) -> bool {
    s.is_empty()
}
fn no_points(p: &Vec<ContourPoint>) -> bool {
    p.is_empty()
}
fn phase(v: f32) -> f32 {
    if v.is_finite() { v.clamp(-100_000.0, 100_000.0) } else { 0.0 }
}
fn pattern_id(s: String) -> String {
    // a stable id as the document keeps it (see document::FxPattern): short, plain characters
    s.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).take(128).collect()
}

/// A stroke round the layer's paint: its width in canvas pixels, drawn outside the paint, inside
/// it, or centred on its edge (`position` 0/1/2), filled with a colour, a gradient or a pattern
/// (`fill_type` 0/1/2).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct StrokeFx {
    pub on: bool,
    pub size: f32,
    pub color: [f32; 3],
    pub opacity: f32,
    /// Blend mode id; a file without one reads Normal (see the module note).
    #[serde(default)]
    pub blend: u32,
    /// 0 outside, 1 inside, 2 centre.
    pub position: u8,
    /// 0 colour, 1 gradient, 2 pattern.
    pub fill_type: u8,
    pub gradient_a: [f32; 3],
    pub gradient_b: [f32; 3],
    pub gradient_angle: f32,
    #[serde(default = "one")]
    pub gradient_scale: f32,
    pub gradient_reverse: bool,
    /// One of the built-in procedural patterns (see [`pattern_value`]).
    pub pattern_id: u8,
    #[serde(default = "one")]
    pub pattern_scale: f32,
    /// A custom pattern picture's id in the document (see `document::FxPattern`), tiled
    /// instead of the procedural pattern; empty (as old files read) is the procedural one.
    #[serde(default, skip_serializing_if = "empty_string")]
    pub pattern_image: String,
    /// The pattern turned by this many degrees, and shifted by the phase in canvas pixels
    /// (Photoshop's pattern phase), procedural and custom alike.
    #[serde(default)]
    pub pattern_angle: f32,
    #[serde(default)]
    pub pattern_phase_x: f32,
    #[serde(default)]
    pub pattern_phase_y: f32,
}

impl Default for StrokeFx {
    fn default() -> Self {
        StrokeFx {
            on: false,
            size: 3.0,
            color: [0.0; 3],
            opacity: 1.0,
            blend: 0,
            position: 0,
            fill_type: 0,
            gradient_a: [0.0; 3],
            gradient_b: [1.0; 3],
            gradient_angle: 90.0,
            gradient_scale: 1.0,
            gradient_reverse: false,
            pattern_id: 0,
            pattern_scale: 1.0,
            pattern_image: String::new(),
            pattern_angle: 0.0,
            pattern_phase_x: 0.0,
            pattern_phase_y: 0.0,
        }
    }
}

/// A shadow: dropped behind the paint, or cast inside it (inner). Offset and blur in canvas
/// pixels. `angle` is the light's angle in degrees (Photoshop's: 120 is from the upper left)
/// and `distance` how far the shadow falls; `-1` for either means an old file that only kept
/// `dx`/`dy`, from which [`LayerFx::sanitized`] derives them. `spread` (drop) / choke (inner)
/// 0..1 hardens and grows the shadow before its blur; `contour` shapes its falloff (see
/// [`contour_curve`]); `noise` 0..1 grains it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ShadowFx {
    pub on: bool,
    pub opacity: f32,
    pub color: [f32; 3],
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    #[serde(default)]
    pub blend: u32,
    #[serde(default = "minus_one")]
    pub angle: f32,
    #[serde(default = "minus_one")]
    pub distance: f32,
    pub use_global_light: bool,
    pub spread: f32,
    pub contour: u8,
    /// The contour's own curve points, where it has them (see [`ContourPoint`]).
    #[serde(default, skip_serializing_if = "no_points")]
    pub contour_points: Vec<ContourPoint>,
    pub antialias: bool,
    pub noise: f32,
}

impl Default for ShadowFx {
    fn default() -> Self {
        // Photoshop's shadow: multiply, light at 135° falling 5px (dx/dy kept in sync)
        let (angle, distance) = (135.0_f32, 5.0_f32);
        ShadowFx {
            on: false,
            opacity: 0.5,
            color: [0.0; 3],
            dx: -distance * angle.to_radians().cos(),
            dy: distance * angle.to_radians().sin(),
            blur: 4.0,
            blend: 1,
            angle,
            distance,
            use_global_light: false,
            spread: 0.0,
            contour: 0,
            contour_points: Vec::new(),
            antialias: false,
            noise: 0.0,
        }
    }
}

/// A glow: spread outside the paint, or inside its edges (inner). Radius in canvas pixels.
/// `choke` 0..1 hardens it, `range` 0..1 where its falloff sits (0.5 is even), `jitter` 0..1
/// grains a gradient fill's run, `technique` 0 softer / 1 precise, `fill_type` 0 colour /
/// 1 gradient (`color` to `color_b` across the falloff), and an inner glow's `source` 0 edge /
/// 1 centre.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct GlowFx {
    pub on: bool,
    pub opacity: f32,
    pub color: [f32; 3],
    pub radius: f32,
    #[serde(default)]
    pub blend: u32,
    pub choke: f32,
    pub contour: u8,
    #[serde(default, skip_serializing_if = "no_points")]
    pub contour_points: Vec<ContourPoint>,
    pub antialias: bool,
    pub noise: f32,
    #[serde(default = "half")]
    pub range: f32,
    pub jitter: f32,
    /// 0 softer, 1 precise.
    pub technique: u8,
    /// 0 colour, 1 gradient.
    pub fill_type: u8,
    pub color_b: [f32; 3],
    /// Inner glow only: 0 edge, 1 centre.
    pub source: u8,
}

impl Default for GlowFx {
    fn default() -> Self {
        GlowFx {
            on: false,
            opacity: 0.75,
            color: [1.0, 1.0, 0.0],
            radius: 8.0,
            blend: 7,
            choke: 0.0,
            contour: 0,
            contour_points: Vec::new(),
            antialias: false,
            noise: 0.0,
            range: 0.5,
            jitter: 0.0,
            technique: 0,
            fill_type: 0,
            color_b: [1.0; 3],
            source: 0,
        }
    }
}

/// Bevel and emboss: the paint's edges lit from `angle` degrees (Photoshop's light angle: 120
/// is from the upper left) at `altitude` degrees of elevation, over `size` canvas pixels,
/// `depth` how strongly (1 is Photoshop's 100%, up to 10). `style`: 0 outer bevel, 1 inner
/// bevel, 2 emboss, 3 pillow emboss, 4 stroke emboss. `technique`: 0 smooth, 1 chisel hard,
/// 2 chisel soft. The contour sub-item remaps the bevel's height by a contour preset, the
/// texture sub-item grains it with a procedural pattern.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BevelFx {
    pub on: bool,
    pub size: f32,
    pub depth: f32,
    pub angle: f32,
    pub highlight_color: [f32; 3],
    pub highlight_opacity: f32,
    pub shadow_color: [f32; 3],
    pub shadow_opacity: f32,
    pub style: u8,
    pub technique: u8,
    #[serde(default = "yes")]
    pub direction_up: bool,
    pub soften: f32,
    #[serde(default = "altitude")]
    pub altitude: f32,
    pub use_global_light: bool,
    pub gloss_contour: u8,
    #[serde(default, skip_serializing_if = "no_points")]
    pub gloss_contour_points: Vec<ContourPoint>,
    pub antialias: bool,
    #[serde(default)]
    pub highlight_blend: u32,
    #[serde(default)]
    pub shadow_blend: u32,
    pub contour_on: bool,
    pub contour_preset: u8,
    #[serde(default, skip_serializing_if = "no_points")]
    pub contour_points: Vec<ContourPoint>,
    #[serde(default = "half")]
    pub contour_range: f32,
    pub texture_on: bool,
    pub texture_pattern: u8,
    #[serde(default = "one")]
    pub texture_scale: f32,
    /// -1..1: how deep the texture cuts (negative raises it instead).
    pub texture_depth: f32,
    pub texture_invert: bool,
    /// A custom pattern picture's id for the texture (see [`StrokeFx::pattern_image`]),
    /// turned and shifted as the stroke's pattern is.
    #[serde(default, skip_serializing_if = "empty_string")]
    pub texture_image: String,
    #[serde(default)]
    pub texture_angle: f32,
    #[serde(default)]
    pub texture_phase_x: f32,
    #[serde(default)]
    pub texture_phase_y: f32,
}

impl Default for BevelFx {
    fn default() -> Self {
        BevelFx {
            on: false,
            size: 5.0,
            depth: 0.5,
            angle: 120.0,
            highlight_color: [1.0; 3],
            highlight_opacity: 0.75,
            shadow_color: [0.0; 3],
            shadow_opacity: 0.75,
            style: 1,
            technique: 0,
            direction_up: true,
            soften: 0.0,
            altitude: 30.0,
            use_global_light: false,
            gloss_contour: 0,
            gloss_contour_points: Vec::new(),
            antialias: false,
            highlight_blend: 7,
            shadow_blend: 1,
            contour_on: false,
            contour_preset: 0,
            contour_points: Vec::new(),
            contour_range: 0.5,
            texture_on: false,
            texture_pattern: 0,
            texture_scale: 1.0,
            texture_depth: 0.0,
            texture_invert: false,
            texture_image: String::new(),
            texture_angle: 0.0,
            texture_phase_x: 0.0,
            texture_phase_y: 0.0,
        }
    }
}

/// Satin: a sheen banded inside the paint, from the paint's shape blurred by `size` and offset
/// `distance` pixels either way along `angle`, the two copies' difference showing.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SatinFx {
    pub on: bool,
    #[serde(default)]
    pub blend: u32,
    pub color: [f32; 3],
    pub opacity: f32,
    pub angle: f32,
    pub distance: f32,
    pub size: f32,
    pub contour: u8,
    #[serde(default, skip_serializing_if = "no_points")]
    pub contour_points: Vec<ContourPoint>,
    pub antialias: bool,
    pub invert: bool,
}

impl Default for SatinFx {
    fn default() -> Self {
        SatinFx {
            on: false,
            blend: 1,
            color: [0.0; 3],
            opacity: 0.5,
            angle: 19.0,
            distance: 11.0,
            size: 14.0,
            contour: 0,
            contour_points: Vec::new(),
            antialias: false,
            invert: false,
        }
    }
}

/// A flat colour laid over the paint, clipped to it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ColorOverlayFx {
    pub on: bool,
    pub color: [f32; 3],
    pub opacity: f32,
    #[serde(default)]
    pub blend: u32,
}

impl Default for ColorOverlayFx {
    fn default() -> Self {
        ColorOverlayFx { on: false, color: [1.0, 0.0, 0.0], opacity: 1.0, blend: 0 }
    }
}

/// A two-colour gradient laid over the paint, clipped to it: `color_a` to `color_b` along
/// `angle` degrees (90 is bottom to top, as Photoshop counts). `style`: 0 linear, 1 radial,
/// 2 angle, 3 reflected, 4 diamond.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct GradientOverlayFx {
    pub on: bool,
    pub color_a: [f32; 3],
    pub color_b: [f32; 3],
    pub opacity: f32,
    pub angle: f32,
    #[serde(default)]
    pub blend: u32,
    pub style: u8,
    #[serde(default = "one")]
    pub scale: f32,
    pub reverse: bool,
    #[serde(default = "yes")]
    pub dither: bool,
    #[serde(default = "yes")]
    pub align_layer: bool,
}

impl Default for GradientOverlayFx {
    fn default() -> Self {
        GradientOverlayFx {
            on: false,
            color_a: [0.0; 3],
            color_b: [1.0; 3],
            opacity: 1.0,
            angle: 90.0,
            blend: 0,
            style: 0,
            scale: 1.0,
            reverse: false,
            dither: true,
            align_layer: true,
        }
    }
}

/// A procedural pattern laid over the paint, clipped to it, turned by `angle` degrees.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PatternOverlayFx {
    pub on: bool,
    #[serde(default)]
    pub blend: u32,
    pub pattern_id: u8,
    #[serde(default = "one")]
    pub scale: f32,
    pub opacity: f32,
    pub angle: f32,
    /// A custom pattern picture's id (see [`StrokeFx::pattern_image`]), shifted by the
    /// phase in canvas pixels.
    #[serde(default, skip_serializing_if = "empty_string")]
    pub pattern_image: String,
    #[serde(default)]
    pub phase_x: f32,
    #[serde(default)]
    pub phase_y: f32,
}

impl Default for PatternOverlayFx {
    fn default() -> Self {
        PatternOverlayFx {
            on: false,
            blend: 0,
            pattern_id: 0,
            scale: 1.0,
            opacity: 1.0,
            angle: 0.0,
            pattern_image: String::new(),
            phase_x: 0.0,
            phase_y: 0.0,
        }
    }
}

/// Photoshop's advanced blending options for a layer, beside its effects: which colour
/// channels blend (`channels`, red/green/blue), the `knockout` (0 none, 1 shallow, 2 deep),
/// whether interior effects and clipped layers blend as a group, whether the layer's
/// transparency shapes its effects, whether its layer mask hides its effects, and the
/// Blend If sliders: `blend_if_channel` picks what they read (0 grey, 1 red, 2 green,
/// 3 blue) and `blend_if_this` / `blend_if_under` are the This Layer / Underlying Layer
/// ranges, each `[dark outer, dark inner, light inner, light outer]` in 0..255 (a split
/// slider's two handles; the whole range, nothing held back, is `[0, 0, 255, 255]`).
/// Every field is `serde(default)`, so a file written before any of them existed (or with
/// only some set) reads the rest at their defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BlendingOptions {
    #[serde(default = "all_channels")]
    pub channels: [bool; 3],
    /// 0 none, 1 shallow, 2 deep.
    #[serde(default)]
    pub knockout: u8,
    #[serde(default = "yes")]
    pub blend_interior_as_group: bool,
    #[serde(default = "yes")]
    pub blend_clipped_as_group: bool,
    #[serde(default = "yes")]
    pub transparency_shapes_layer: bool,
    #[serde(default)]
    pub layer_mask_hides_effects: bool,
    /// 0 grey, 1 red, 2 green, 3 blue.
    #[serde(default)]
    pub blend_if_channel: u8,
    /// This Layer, `[dark outer, dark inner, light inner, light outer]`.
    #[serde(default = "full_range")]
    pub blend_if_this: [u8; 4],
    /// Underlying Layer, in the same order as `blend_if_this`.
    #[serde(default = "full_range")]
    pub blend_if_under: [u8; 4],
}

impl Default for BlendingOptions {
    fn default() -> Self {
        BlendingOptions {
            channels: [true; 3],
            knockout: 0,
            blend_interior_as_group: true,
            blend_clipped_as_group: true,
            transparency_shapes_layer: true,
            layer_mask_hides_effects: false,
            blend_if_channel: 0,
            blend_if_this: [0, 0, 255, 255],
            blend_if_under: [0, 0, 255, 255],
        }
    }
}

impl BlendingOptions {
    /// Whether these are exactly the defaults, so the layer blends as it always has.
    pub fn is_default(&self) -> bool {
        *self == BlendingOptions::default()
    }

    /// Whether any option is set away from its default, so a renderer must take the
    /// blending options into account for this layer.
    pub fn is_active(&self) -> bool {
        !self.is_default()
    }

    /// The same options with every number in range: the knockout and Blend If channel
    /// clamped to the choices there are, and each Blend If range's handles brought into
    /// order (`[0] <= [1] <= [2] <= [3]`, each raised to the one before it where a file
    /// has them crossed).
    pub fn sanitized(mut self) -> BlendingOptions {
        self.knockout = self.knockout.min(2);
        self.blend_if_channel = self.blend_if_channel.min(3);
        for range in [&mut self.blend_if_this, &mut self.blend_if_under] {
            for i in 1..range.len() {
                range[i] = range[i].max(range[i - 1]);
            }
        }
        self
    }
}

/// Every effect a layer can carry, each switched and set on its own, with the blending options
/// beside them: `fill_opacity` fades the paint itself while the effects keep their strength,
/// `global_light_angle` is the light every effect set to use it shares, and `blending` is
/// Photoshop's advanced blending (channels, knockout, Blend If and kin). All off (and fill
/// at full, blending at its defaults) is the default, and a layer with none keeps no
/// `LayerFx` at all, so files written before fx existed and layers that never had any stay
/// as they were.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LayerFx {
    #[serde(default = "one")]
    pub fill_opacity: f32,
    #[serde(default = "global_light")]
    pub global_light_angle: f32,
    /// The advanced blending options; a file written before them reads the defaults.
    #[serde(default)]
    pub blending: BlendingOptions,
    pub stroke: StrokeFx,
    pub drop_shadow: ShadowFx,
    pub inner_shadow: ShadowFx,
    pub outer_glow: GlowFx,
    pub inner_glow: GlowFx,
    pub bevel: BevelFx,
    pub satin: SatinFx,
    pub color_overlay: ColorOverlayFx,
    pub gradient_overlay: GradientOverlayFx,
    pub pattern_overlay: PatternOverlayFx,
}

impl Default for LayerFx {
    fn default() -> Self {
        LayerFx {
            fill_opacity: 1.0,
            global_light_angle: 120.0,
            blending: BlendingOptions::default(),
            stroke: StrokeFx::default(),
            drop_shadow: ShadowFx::default(),
            inner_shadow: ShadowFx::default(),
            outer_glow: GlowFx::default(),
            inner_glow: GlowFx::default(),
            bevel: BevelFx::default(),
            satin: SatinFx::default(),
            color_overlay: ColorOverlayFx::default(),
            gradient_overlay: GradientOverlayFx::default(),
            pattern_overlay: PatternOverlayFx::default(),
        }
    }
}

fn alpha(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}
fn px(v: f32, most: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, most) } else { 0.0 }
}
fn off(v: f32) -> f32 {
    if v.is_finite() { v.clamp(-1000.0, 1000.0) } else { 0.0 }
}
fn colour(c: [f32; 3]) -> [f32; 3] {
    c.map(|v| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 })
}
fn angle(v: f32) -> f32 {
    if v.is_finite() { v.rem_euclid(360.0) } else { 0.0 }
}
fn scale(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.01, 10.0) } else { 1.0 }
}
fn blend(v: u32) -> u32 {
    v.min(crate::document::BlendMode::MAX_ID)
}

/// A contour preset's curve over a falloff `t` (0..1): 0 linear, 1 cone, 2 reverse cone,
/// 3 ring, 4 double ring, 5 rolling slope. The GPU shader's `contour_curve` is the same
/// curves; keep the two in step.
pub fn contour_curve(preset: u8, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let v = match preset {
        1 => t.powf(1.8),
        2 => t.powf(0.55),
        3 => t + 0.35 * (std::f32::consts::TAU * t).sin() * (1.0 - t),
        4 => t + 0.3 * (2.0 * std::f32::consts::TAU * t).sin() * (1.0 - t),
        5 => {
            let s = t * t * (3.0 - 2.0 * t);
            s + 0.18 * (std::f32::consts::PI * t).sin() * (1.0 - t)
        }
        _ => t,
    };
    v.clamp(0.0, 1.0)
}

/// The standard normal CDF Φ(x): a hard edge blurred by a gaussian of sigma 1 stands at
/// Φ(-distance) outside it. The GPU shader's `normal_cdf` is the same approximation
/// (Abramowitz & Stegun 7.1.26 through erf); keep the two in step.
pub fn normal_cdf(x: f32) -> f32 {
    let t = 1.0 / (1.0 + 0.231_641_9 * x.abs());
    let poly = t * (0.319_381_53 + t * (-0.356_563_78 + t * (1.781_477_94 + t * (-1.821_255_98 + t * 1.330_274_43))));
    let tail = (-0.5 * x * x).exp() / std::f32::consts::TAU.sqrt() * poly;
    if x >= 0.0 { 1.0 - tail } else { tail }
}

/// Φ⁻¹(p), the inverse of [`normal_cdf`] (Acklam's rational approximation). The GPU shader's
/// `normal_quantile` is the same; keep the two in step.
pub fn normal_quantile(p: f32) -> f32 {
    let p = p.clamp(1e-6, 1.0 - 1e-6);
    let a = [
        -39.696_830_286_653_8,
        220.946_098_424_521,
        -275.928_510_446_969,
        138.357_751_867_27,
        -30.664_798_066_147_2,
        2.506_628_277_459_24,
    ];
    let b = [
        -54.476_098_798_224_1,
        161.585_836_858_041,
        -155.698_979_859_887,
        66.801_311_887_72,
        -13.280_681_552_885_7,
    ];
    let c = [
        -0.007_784_894_002_430_29,
        -0.322_396_458_041_136,
        -2.400_758_277_161_84,
        -2.549_732_539_343_73,
        4.374_664_141_464_97,
        2.938_163_982_698_78,
    ];
    let d = [0.007_784_695_709_041_46, 0.322_467_129_070_04, 2.445_134_137_143_96, 3.754_408_661_907_42];
    if p < 0.02425 {
        let q = (-2.0 * p.ln()).sqrt();
        (((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5])
            / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1.0)
    } else if p <= 1.0 - 0.02425 {
        let q = p - 0.5;
        let r = q * q;
        (((((a[0] * r + a[1]) * r + a[2]) * r + a[3]) * r + a[4]) * r + a[5]) * q
            / (((((b[0] * r + b[1]) * r + b[2]) * r + b[3]) * r + b[4]) * r + 1.0)
    } else {
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        -(((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5])
            / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1.0)
    }
}

/// How far outside the paint a pixel stands, in canvas pixels (negative inside), read off the
/// paint's alpha blurred by a gaussian of `sigma`: that alpha is Φ(-distance/sigma) for a
/// straight edge, so the distance is -sigma·Φ⁻¹(alpha). Saturates where the alpha does, so it
/// is only trusted within a few sigma of the edge. The GPU shader's `distance_from_alpha` is
/// the same; keep the two in step.
pub fn distance_from_alpha(a: f32, sigma: f32) -> f32 {
    -sigma.max(0.05) * normal_quantile(a.clamp(0.000_5, 0.999_5))
}

/// A blurred falloff `a` (the paint's alpha blurred by half of `size`, as the renderers blur
/// it) with Photoshop's spread/choke `gain` (0..1) applied as Photoshop means it: that share
/// of the size is solid matte grown past the edge, the rest is the blur left round it. Read as
/// a distance (see [`distance_from_alpha`]), shifted out by `gain * size`, and blurred again
/// by what is left of the size — so spread 0 is the falloff as it was, spread 1 a hard edge
/// `size` past the paint (kept a pixel soft, as an antialiased edge stands), and in between
/// the edge both grows and hardens. The GPU shader's `spread_alpha` is the same; keep the two
/// in step.
pub fn spread_alpha(a: f32, size: f32, gain: f32) -> f32 {
    spread_alpha_sigma(a, size * 0.5, gain, gain.clamp(0.0, 1.0) * size)
}

/// [`spread_alpha`] for a falloff blurred by a known `sigma` rather than half its size (the
/// text drawing's box blur), the solid matte grown `shift` pixels past the edge and the blur
/// left round it narrowed by the share `gain` of it spent.
pub fn spread_alpha_sigma(a: f32, sigma: f32, gain: f32, shift: f32) -> f32 {
    let gain = gain.clamp(0.0, 1.0);
    if gain <= 0.0 || sigma <= 0.0 {
        return a.clamp(0.0, 1.0);
    }
    let sigma = sigma.max(0.05);
    let distance = distance_from_alpha(a, sigma) - shift;
    let left = (sigma * (1.0 - gain)).max(0.35);
    normal_cdf(-distance / left).clamp(0.0, 1.0)
}

/// A layer's outer effects (drop shadow, outer glow, outside stroke) laid into its own
/// premultiplied pixels, as Photoshop shows them over the layer's fill alone. A PSD text
/// layer's pixels are its fill only — the effects live in the style — and the composite
/// leaves a text layer's effects to its letters, so without this an imported text layer
/// shows no stroke, shadow or glow until it is edited and redrawn (in whatever font
/// stands in). Baking them at import keeps Photoshop's own letterforms and its look;
/// editing the text or its effects redraws the letters with the effects as before. The
/// stroke is a dilation by exact distance, so its rim runs round and continuous.
pub fn bake_outer_effects(rgba: &mut [u8], width: usize, height: usize, fx: &LayerFx) {
    if width == 0 || height == 0 || rgba.len() < width * height * 4 {
        return;
    }
    let alpha: Vec<f32> = rgba.chunks_exact(4).take(width * height).map(|p| f32::from(p[3]) / 255.0).collect();
    // the effects under the fill, back to front: shadow, glow, stroke
    let mut under = vec![[0.0f32; 4]; width * height];
    let mut lay = |colour: [f32; 3], cover: &[f32], opacity: f32| {
        for (dst, &a) in under.iter_mut().zip(cover) {
            let a = (a * opacity).clamp(0.0, 1.0);
            if a > 0.0 {
                for c in 0..3 {
                    dst[c] = colour[c] * a + dst[c] * (1.0 - a);
                }
                dst[3] = a + dst[3] * (1.0 - a);
            }
        }
    };
    if fx.drop_shadow.on {
        let shifted = shifted_alpha(&alpha, width, height, fx.drop_shadow.dx, fx.drop_shadow.dy);
        let blurred = blurred_alpha(&shifted, width, height, fx.drop_shadow.blur * 0.5);
        let cover: Vec<f32> = blurred.iter().map(|&a| spread_alpha(a, fx.drop_shadow.blur, fx.drop_shadow.spread)).collect();
        lay(fx.drop_shadow.color, &cover, fx.drop_shadow.opacity);
    }
    if fx.outer_glow.on {
        let blurred = blurred_alpha(&alpha, width, height, fx.outer_glow.radius * 0.5);
        let cover: Vec<f32> = blurred.iter().map(|&a| spread_alpha(a, fx.outer_glow.radius, fx.outer_glow.choke)).collect();
        lay(fx.outer_glow.color, &cover, fx.outer_glow.opacity);
    }
    if fx.stroke.on && fx.stroke.position != 1 && fx.stroke.size > 0.0 {
        let reach = if fx.stroke.position == 2 { fx.stroke.size * 0.5 } else { fx.stroke.size };
        let dist = distance_outside(&alpha, width, height);
        // distance is to the nearest paint pixel's centre (the paint being where its
        // alpha stands at half or more); the rim antialiases over a pixel. The 0.65
        // is measured against Photoshop's own composite of a real text layer: at
        // 1.0 the baked stroke stood about a third of a pixel too wide all round
        // (its dark rim 3% more pixels than Photoshop's), at 0.65 the composite
        // matches Photoshop's closest.
        let cover: Vec<f32> = dist.iter().map(|&d| (reach - d + 0.65).clamp(0.0, 1.0)).collect();
        lay(fx.stroke.color, &cover, fx.stroke.opacity);
    }
    for (px, u) in rgba.chunks_exact_mut(4).zip(&under) {
        let a = f32::from(px[3]) / 255.0;
        for c in 0..3 {
            px[c] = ((f32::from(px[c]) / 255.0 + u[c] * (1.0 - a)) * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        px[3] = ((a + u[3] * (1.0 - a)) * 255.0).round().clamp(0.0, 255.0) as u8;
    }
}

/// The alpha shifted by (`dx`, `dy`) pixels, bilinearly.
fn shifted_alpha(alpha: &[f32], width: usize, height: usize, dx: f32, dy: f32) -> Vec<f32> {
    let at = |x: i32, y: i32| -> f32 {
        if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
            0.0
        } else {
            alpha[y as usize * width + x as usize]
        }
    };
    (0..width * height)
        .map(|i| {
            let (x, y) = ((i % width) as f32 - dx, (i / width) as f32 - dy);
            let (x0, y0) = (x.floor() as i32, y.floor() as i32);
            let (tx, ty) = (x - x0 as f32, y - y0 as f32);
            (at(x0, y0) * (1.0 - tx) + at(x0 + 1, y0) * tx) * (1.0 - ty)
                + (at(x0, y0 + 1) * (1.0 - tx) + at(x0 + 1, y0 + 1) * tx) * ty
        })
        .collect()
}

/// The alpha blurred by a gaussian of `sigma` (three box passes standing for it).
fn blurred_alpha(alpha: &[f32], width: usize, height: usize, sigma: f32) -> Vec<f32> {
    if sigma < 0.35 {
        return alpha.to_vec();
    }
    let radius = (sigma * 1.2).round().max(1.0) as i32;
    let mut cur = alpha.to_vec();
    for _ in 0..3 {
        let mut tmp = vec![0.0f32; width * height];
        for y in 0..height {
            let mut sum = 0.0f32;
            for x in -(radius)..width as i32 + radius {
                let add = x + radius;
                let sub = x - radius - 1;
                if (0..width as i32).contains(&add) {
                    sum += cur[y * width + add as usize];
                }
                if (0..width as i32).contains(&sub) {
                    sum -= cur[y * width + sub as usize];
                }
                if (0..width as i32).contains(&x) {
                    tmp[y * width + x as usize] = sum / (2 * radius + 1) as f32;
                }
            }
        }
        let mut out = vec![0.0f32; width * height];
        for x in 0..width {
            let mut sum = 0.0f32;
            for y in -(radius)..height as i32 + radius {
                let add = y + radius;
                let sub = y - radius - 1;
                if (0..height as i32).contains(&add) {
                    sum += tmp[add as usize * width + x];
                }
                if (0..height as i32).contains(&sub) {
                    sum -= tmp[sub as usize * width + x];
                }
                if (0..height as i32).contains(&y) {
                    out[y as usize * width + x] = sum / (2 * radius + 1) as f32;
                }
            }
        }
        cur = out;
    }
    cur
}

/// Each pixel's exact distance outside the paint (alpha at least half), 0 inside it:
/// the separable squared-distance transform, so a dilation's rim is a true offset.
fn distance_outside(alpha: &[f32], width: usize, height: usize) -> Vec<f32> {
    const FAR: f32 = 1e12;
    let mut dist: Vec<f32> = alpha.iter().map(|&a| if a >= 0.5 { 0.0 } else { FAR }).collect();
    // down each column, then across each row (Felzenszwalb & Huttenlocher)
    let mut line = vec![0.0f32; height.max(width)];
    let mut done = vec![0.0f32; height.max(width)];
    for x in 0..width {
        for y in 0..height {
            line[y] = dist[y * width + x];
        }
        distance_1d(&line[..height], &mut done[..height]);
        for y in 0..height {
            dist[y * width + x] = done[y];
        }
    }
    for y in 0..height {
        line[..width].copy_from_slice(&dist[y * width..(y + 1) * width]);
        distance_1d(&line[..width], &mut done[..width]);
        dist[y * width..(y + 1) * width].copy_from_slice(&done[..width]);
    }
    dist.iter().map(|&d| d.sqrt()).collect()
}

fn distance_1d(f: &[f32], out: &mut [f32]) {
    let n = f.len();
    let mut v = vec![0usize; n];
    let mut z = vec![0.0f32; n + 1];
    let mut k = 0usize;
    z[0] = f32::NEG_INFINITY;
    z[1] = f32::INFINITY;
    for q in 1..n {
        let mut s = ((f[q] + (q * q) as f32) - (f[v[k]] + (v[k] * v[k]) as f32)) / (2 * q - 2 * v[k]) as f32;
        while s <= z[k] {
            k -= 1;
            s = ((f[q] + (q * q) as f32) - (f[v[k]] + (v[k] * v[k]) as f32)) / (2 * q - 2 * v[k]) as f32;
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f32::INFINITY;
    }
    let mut k = 0usize;
    for q in 0..n {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        out[q] = (q as f32 - v[k] as f32).powi(2) + f[v[k]];
    }
}

/// [`contour_curve`] with Photoshop's contour antialiasing: the curve averaged over the
/// falloff a step `delta` either side, so a contour's hard turns (a ring's crest) do not
/// band, without flattening the curve towards the plain falloff. The GPU shader's
/// `contour_curve_aa` is the same; keep the two in step.
pub fn contour_curve_aa(preset: u8, t: f32, delta: f32) -> f32 {
    let d = delta.clamp(0.0, 0.25);
    (contour_curve(preset, t - d) + 2.0 * contour_curve(preset, t) + contour_curve(preset, t + d)) * 0.25
}

/// A built-in procedural pattern's value (0..1) at canvas pixel (`x`, `y`), turned by
/// `angle_deg` and sized by `scale` (a tile is 24px at scale 1): 0 dots, 1 diagonal stripes,
/// 2 cross lines, 3 checker, 4 brick, 5 noise. The GPU shader's `pattern_value` is the same
/// patterns; keep the two in step.
pub fn pattern_value(id: u8, x: f32, y: f32, scale: f32, angle_deg: f32) -> f32 {
    pattern_value_phased(id, x, y, scale, angle_deg, 0.0, 0.0)
}

/// [`pattern_value`] shifted by a phase in canvas pixels (the pattern's origin moved).
pub fn pattern_value_phased(
    id: u8,
    x: f32,
    y: f32,
    scale: f32,
    angle_deg: f32,
    phase_x: f32,
    phase_y: f32,
) -> f32 {
    let (x, y) = (x - phase_x, y - phase_y);
    let tile = 24.0 * scale.clamp(0.01, 10.0);
    let a = angle_deg.to_radians();
    let (sin, cos) = a.sin_cos();
    let (u, v) = ((x * cos + y * sin) / tile, (-x * sin + y * cos) / tile);
    let smooth = |edge0: f32, edge1: f32, x: f32| {
        let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let value = match id {
        1 => {
            let f = (u + v).rem_euclid(1.0);
            // a stripe half the tile wide, its edges softened a little
            (1.0 - smooth(0.44, 0.5, f)).max(smooth(0.94, 1.0, f))
        }
        2 => {
            let f = (u + v).rem_euclid(1.0);
            let g = (u - v).rem_euclid(1.0);
            let line = |f: f32| 1.0 - smooth(0.1, 0.16, f.min(1.0 - f));
            line(f).max(line(g))
        }
        3 => ((u.floor() + v.floor()).rem_euclid(2.0) < 1.0) as u8 as f32,
        4 => {
            let row = (v * 2.0).floor();
            let offset = if row.rem_euclid(2.0) < 1.0 { 0.0 } else { 0.5 };
            let fu = (u + offset).rem_euclid(1.0);
            let fv = (v * 2.0).rem_euclid(1.0);
            let mortar = smooth(0.0, 0.06, fu.min(1.0 - fu)) * smooth(0.0, 0.1, fv.min(1.0 - fv));
            0.25 + 0.75 * mortar
        }
        5 => {
            let cell = ((u * 4.0).floor(), (v * 4.0).floor());
            let n = (cell.0 * 12.9898 + cell.1 * 78.233).sin() * 43758.547;
            n - n.floor()
        }
        _ => {
            let (fu, fv) = (u.rem_euclid(1.0) - 0.5, v.rem_euclid(1.0) - 0.5);
            1.0 - smooth(0.3, 0.36, (fu * fu + fv * fv).sqrt())
        }
    };
    value.clamp(0.0, 1.0)
}

/// A procedural pattern as a colour: its value as a grey, brickwork warmed a little. What a
/// pattern overlay (and a pattern-filled stroke) lays down, there being no pattern image.
pub fn pattern_colour(id: u8, x: f32, y: f32, scale: f32, angle_deg: f32) -> [f32; 3] {
    pattern_colour_phased(id, x, y, scale, angle_deg, 0.0, 0.0)
}

/// [`pattern_colour`] shifted by a phase in canvas pixels.
pub fn pattern_colour_phased(
    id: u8,
    x: f32,
    y: f32,
    scale: f32,
    angle_deg: f32,
    phase_x: f32,
    phase_y: f32,
) -> [f32; 3] {
    let v = pattern_value_phased(id, x, y, scale, angle_deg, phase_x, phase_y);
    if id == 4 {
        [v, v * 0.72, v * 0.6]
    } else {
        [v; 3]
    }
}

/// Straight colours blended by mode id, as the shaders' `blend_rgb` blends them (Shade, 26,
/// approximated as darken on straight colour, as there). For the text drawing's CPU effects.
pub fn blend_colour(cb: [f32; 3], cs: [f32; 3], mode: u32) -> [f32; 3] {
    fn burn(b: f32, s: f32) -> f32 {
        if b >= 1.0 {
            1.0
        } else if s <= 0.0 {
            0.0
        } else {
            1.0 - ((1.0 - b) / s).min(1.0)
        }
    }
    fn dodge(b: f32, s: f32) -> f32 {
        if b <= 0.0 {
            0.0
        } else if s >= 1.0 {
            1.0
        } else {
            (b / (1.0 - s)).min(1.0)
        }
    }
    fn hard(b: f32, s: f32) -> f32 {
        if s <= 0.5 {
            b * 2.0 * s
        } else {
            let t = 2.0 * s - 1.0;
            b + t - b * t
        }
    }
    fn soft(b: f32, s: f32) -> f32 {
        if s <= 0.5 {
            b - (1.0 - 2.0 * s) * b * (1.0 - b)
        } else {
            let d = if b <= 0.25 { ((16.0 * b - 12.0) * b + 4.0) * b } else { b.sqrt() };
            b + (2.0 * s - 1.0) * (d - b)
        }
    }
    fn lum(c: [f32; 3]) -> f32 {
        0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
    }
    fn clip(c: [f32; 3]) -> [f32; 3] {
        let l = lum(c);
        let n = c[0].min(c[1]).min(c[2]);
        let x = c[0].max(c[1]).max(c[2]);
        let mut r = c;
        if n < 0.0 {
            r = r.map(|v| l + (v - l) * l / (l - n).max(1e-6));
        }
        if x > 1.0 {
            r = r.map(|v| l + (v - l) * (1.0 - l) / (x - l).max(1e-6));
        }
        r
    }
    fn set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
        clip(c.map(|v| v + (l - lum(c))))
    }
    fn sat(c: [f32; 3]) -> f32 {
        c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
    }
    fn set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
        let n = c[0].min(c[1]).min(c[2]);
        let x = c[0].max(c[1]).max(c[2]);
        if x <= n {
            [0.0; 3]
        } else {
            c.map(|v| (v - n) * s / (x - n))
        }
    }
    let each = |f: fn(f32, f32) -> f32| [f(cb[0], cs[0]), f(cb[1], cs[1]), f(cb[2], cs[2])];
    let r = match mode {
        1 => each(|b, s| b * s),
        2 | 26 => each(f32::min),
        3 => each(burn),
        4 => each(|b, s| (b + s - 1.0).max(0.0)),
        5 => {
            if lum(cs) < lum(cb) {
                cs
            } else {
                cb
            }
        }
        6 => each(f32::max),
        7 => each(|b, s| b + s - b * s),
        8 => each(dodge),
        9 => each(|b, s| (b + s).min(1.0)),
        10 => {
            if lum(cs) > lum(cb) {
                cs
            } else {
                cb
            }
        }
        11 => [hard(cs[0], cb[0]), hard(cs[1], cb[1]), hard(cs[2], cb[2])],
        12 => each(soft),
        13 => each(hard),
        14 => each(|b, s| if s <= 0.5 { burn(b, 2.0 * s) } else { dodge(b, 2.0 * (s - 0.5)) }),
        15 => each(|b, s| (b + 2.0 * s - 1.0).clamp(0.0, 1.0)),
        16 => each(|b, s| if s <= 0.5 { b.min(2.0 * s) } else { b.max(2.0 * s - 1.0) }),
        17 => each(|b, s| if b + s >= 1.0 { 1.0 } else { 0.0 }),
        18 => each(|b, s| (b - s).abs()),
        19 => each(|b, s| b + s - 2.0 * b * s),
        20 => each(|b, s| (b - s).max(0.0)),
        21 => each(|b, s| {
            if s <= 0.0 {
                if b > 0.0 { 1.0 } else { 0.0 }
            } else {
                (b / s).min(1.0)
            }
        }),
        22 => set_lum(set_sat(cs, sat(cb)), lum(cb)),
        23 => set_lum(set_sat(cb, sat(cs)), lum(cb)),
        24 => set_lum(cs, lum(cb)),
        25 => set_lum(cb, lum(cs)),
        _ => cs,
    };
    r.map(|v| v.clamp(0.0, 1.0))
}

impl LayerFx {
    /// The same effects with every number in range, a shadow's angle/distance derived from its
    /// offset where an old file left them unset, and its offset synced to them (the global
    /// light's angle where it uses that).
    pub fn sanitized(mut self) -> LayerFx {
        self.fill_opacity = alpha(self.fill_opacity);
        self.global_light_angle = angle(self.global_light_angle);
        self.blending = self.blending.sanitized();
        let s = &mut self.stroke;
        s.size = px(s.size, 500.0);
        s.color = colour(s.color);
        s.opacity = alpha(s.opacity);
        s.blend = blend(s.blend);
        s.position = s.position.min(2);
        s.fill_type = s.fill_type.min(2);
        s.gradient_a = colour(s.gradient_a);
        s.gradient_b = colour(s.gradient_b);
        s.gradient_angle = angle(s.gradient_angle);
        s.gradient_scale = scale(s.gradient_scale);
        s.pattern_id = s.pattern_id.min(5);
        s.pattern_scale = scale(s.pattern_scale);
        s.pattern_image = pattern_id(std::mem::take(&mut s.pattern_image));
        s.pattern_angle = angle(s.pattern_angle);
        s.pattern_phase_x = phase(s.pattern_phase_x);
        s.pattern_phase_y = phase(s.pattern_phase_y);
        for s in [&mut self.drop_shadow, &mut self.inner_shadow] {
            s.opacity = alpha(s.opacity);
            s.color = colour(s.color);
            s.dx = off(s.dx);
            s.dy = off(s.dy);
            s.blur = px(s.blur, 500.0);
            s.blend = blend(s.blend);
            s.spread = alpha(s.spread);
            s.contour = s.contour.min(5);
            s.contour_points = sanitized_contour_points(&s.contour_points);
            s.noise = alpha(s.noise);
            // an old file's offset alone: the light it implies, for whichever is unset
            if !s.distance.is_finite() || s.distance < 0.0 {
                s.distance = (s.dx * s.dx + s.dy * s.dy).sqrt();
            }
            if !s.angle.is_finite() || s.angle < 0.0 {
                s.angle = angle(s.dy.atan2(-s.dx).to_degrees());
            }
            s.angle = angle(s.angle);
            s.distance = px(s.distance, 1000.0);
            let light = if s.use_global_light { self.global_light_angle } else { s.angle };
            let a = light.to_radians();
            s.dx = off(-s.distance * a.cos());
            s.dy = off(s.distance * a.sin());
        }
        for g in [&mut self.outer_glow, &mut self.inner_glow] {
            g.opacity = alpha(g.opacity);
            g.color = colour(g.color);
            g.radius = px(g.radius, 500.0);
            g.blend = blend(g.blend);
            g.choke = alpha(g.choke);
            g.contour = g.contour.min(5);
            g.contour_points = sanitized_contour_points(&g.contour_points);
            g.noise = alpha(g.noise);
            g.range = alpha(g.range);
            g.jitter = alpha(g.jitter);
            g.technique = g.technique.min(1);
            g.fill_type = g.fill_type.min(1);
            g.color_b = colour(g.color_b);
            g.source = g.source.min(1);
        }
        let b = &mut self.bevel;
        b.size = px(b.size, 500.0);
        b.depth = if b.depth.is_finite() { b.depth.clamp(0.0, 10.0) } else { 0.0 };
        b.angle = angle(b.angle);
        b.highlight_color = colour(b.highlight_color);
        b.highlight_opacity = alpha(b.highlight_opacity);
        b.shadow_color = colour(b.shadow_color);
        b.shadow_opacity = alpha(b.shadow_opacity);
        b.style = b.style.min(4);
        b.technique = b.technique.min(2);
        b.soften = px(b.soften, 500.0);
        b.altitude = if b.altitude.is_finite() { b.altitude.clamp(0.0, 90.0) } else { 30.0 };
        b.gloss_contour = b.gloss_contour.min(5);
        b.gloss_contour_points = sanitized_contour_points(&b.gloss_contour_points);
        b.highlight_blend = blend(b.highlight_blend);
        b.shadow_blend = blend(b.shadow_blend);
        b.contour_preset = b.contour_preset.min(5);
        b.contour_points = sanitized_contour_points(&b.contour_points);
        b.contour_range = alpha(b.contour_range);
        b.texture_pattern = b.texture_pattern.min(5);
        b.texture_scale = scale(b.texture_scale);
        b.texture_depth = if b.texture_depth.is_finite() {
            b.texture_depth.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        b.texture_image = pattern_id(std::mem::take(&mut b.texture_image));
        b.texture_angle = angle(b.texture_angle);
        b.texture_phase_x = phase(b.texture_phase_x);
        b.texture_phase_y = phase(b.texture_phase_y);
        let satin = &mut self.satin;
        satin.blend = blend(satin.blend);
        satin.color = colour(satin.color);
        satin.opacity = alpha(satin.opacity);
        satin.angle = angle(satin.angle);
        satin.distance = px(satin.distance, 1000.0);
        satin.size = px(satin.size, 500.0);
        satin.contour = satin.contour.min(5);
        satin.contour_points = sanitized_contour_points(&satin.contour_points);
        self.color_overlay.color = colour(self.color_overlay.color);
        self.color_overlay.opacity = alpha(self.color_overlay.opacity);
        self.color_overlay.blend = blend(self.color_overlay.blend);
        let g = &mut self.gradient_overlay;
        g.color_a = colour(g.color_a);
        g.color_b = colour(g.color_b);
        g.opacity = alpha(g.opacity);
        g.angle = angle(g.angle);
        g.blend = blend(g.blend);
        g.style = g.style.min(4);
        g.scale = scale(g.scale);
        let p = &mut self.pattern_overlay;
        p.blend = blend(p.blend);
        p.pattern_id = p.pattern_id.min(5);
        p.scale = scale(p.scale);
        p.opacity = alpha(p.opacity);
        p.angle = angle(p.angle);
        p.pattern_image = pattern_id(std::mem::take(&mut p.pattern_image));
        p.phase_x = phase(p.phase_x);
        p.phase_y = phase(p.phase_y);
        self
    }

    /// The custom pattern pictures these effects name (stroke, bevel texture, pattern
    /// overlay), each once, empty names left out: what a document must hold for them to draw
    /// as set, and what saving keeps beside the artwork.
    pub fn pattern_images(&self) -> Vec<&str> {
        let mut ids: Vec<&str> = Vec::new();
        for id in [&self.stroke.pattern_image, &self.bevel.texture_image, &self.pattern_overlay.pattern_image] {
            if !id.is_empty() && !ids.contains(&id.as_str()) {
                ids.push(id.as_str());
            }
        }
        ids
    }

    /// Every contour's LUT in the order the GPU shader reads them (drop shadow, inner
    /// shadow, outer glow, inner glow, bevel gloss, bevel contour, satin), each with whether
    /// it is a custom curve (its points) rather than the preset the shader draws itself.
    pub fn contour_luts(&self) -> [([u8; CONTOUR_LUT_SIZE], bool); 7] {
        let one = |preset: u8, points: &[ContourPoint]| {
            (contour_lut(preset, points), points.len() >= 2)
        };
        [
            one(self.drop_shadow.contour, &self.drop_shadow.contour_points),
            one(self.inner_shadow.contour, &self.inner_shadow.contour_points),
            one(self.outer_glow.contour, &self.outer_glow.contour_points),
            one(self.inner_glow.contour, &self.inner_glow.contour_points),
            one(self.bevel.gloss_contour, &self.bevel.gloss_contour_points),
            one(self.bevel.contour_preset, &self.bevel.contour_points),
            one(self.satin.contour, &self.satin.contour_points),
        ]
    }

    /// Whether any effect is switched on (fill faded counts: the paint itself changes, and
    /// so do blending options set away from their defaults).
    pub fn any_on(&self) -> bool {
        self.effects_on() || self.blending.is_active()
    }

    /// Whether an effect itself (or faded fill) is on, beside the blending options:
    /// a layer with only Blend If / channels set composites through the ordinary
    /// blend pass, which already reads them, and needs no effects pass at all.
    pub fn effects_on(&self) -> bool {
        self.fill_opacity < 0.999
            || self.stroke.on
            || self.drop_shadow.on
            || self.inner_shadow.on
            || self.outer_glow.on
            || self.inner_glow.on
            || self.bevel.on
            || self.satin.on
            || self.color_overlay.on
            || self.gradient_overlay.on
            || self.pattern_overlay.on
    }

    /// Whether any effect that shows past the paint is switched on: the drop shadow, the outer
    /// glow, a bevel style that shows outside (outer, emboss, pillow), or a stroke not wholly
    /// inside. These are the effects a renderer lays over what is below the layer, each by its
    /// own blend mode, before the paint and its inner effects composite as the layer.
    pub fn any_outer_on(&self) -> bool {
        self.drop_shadow.on
            || self.outer_glow.on
            || (self.bevel.on && matches!(self.bevel.style, 0 | 2 | 3))
            || (self.stroke.on && self.stroke.position != 1 && self.stroke.size > 0.0)
    }

    /// Whether a switched-on outer effect blends by a mode other than Normal, so what it
    /// shows depends on the pixels below the layer and it cannot be drawn over transparency
    /// first and laid over them after (a multiply shadow, a screen glow).
    pub fn outer_blends_below(&self) -> bool {
        (self.drop_shadow.on && self.drop_shadow.blend != 0)
            || (self.outer_glow.on && self.outer_glow.blend != 0)
            || (self.bevel.on
                && matches!(self.bevel.style, 0 | 2 | 3)
                && (self.bevel.highlight_blend != 0 || self.bevel.shadow_blend != 0))
            || (self.stroke.on && self.stroke.position != 1 && self.stroke.size > 0.0 && self.stroke.blend != 0)
    }

    /// Whether a switched-on gradient runs across the layer's own bounds rather than the
    /// canvas: the gradient overlay aligned with the layer, or a gradient-filled stroke
    /// (Photoshop's stroke gradient aligns with the layer). A renderer then needs the box
    /// round the paint.
    pub fn gradient_aligned(&self) -> bool {
        (self.gradient_overlay.on && self.gradient_overlay.align_layer)
            || (self.stroke.on && self.stroke.fill_type == 1)
    }

    /// How far past the paint the switched-on effects reach, canvas pixels: room a renderer
    /// drawing the layer into a picture of its own must leave round it.
    pub fn reach(&self) -> f32 {
        let mut reach = 0.0_f32;
        if self.stroke.on {
            reach = reach.max(match self.stroke.position {
                1 => 0.0,
                2 => self.stroke.size * 0.5,
                _ => self.stroke.size,
            });
        }
        if self.drop_shadow.on {
            reach = reach.max(
                self.drop_shadow.blur * 2.0
                    + self.drop_shadow.dx.abs().max(self.drop_shadow.dy.abs()),
            );
        }
        if self.outer_glow.on {
            reach = reach.max(self.outer_glow.radius * 2.0);
        }
        if self.bevel.on && matches!(self.bevel.style, 0 | 2 | 3) {
            // the bevel's blurred alpha rings to 3 sigma (sigma half of size+soften) and its
            // gradient a pixel past that: reach counted only size+soften, so the shade's
            // outer half was cut straight at a strip's edge and left stale there
            reach = reach.max((self.bevel.size + self.bevel.soften) * 1.5 + 1.0);
        }
        reach
    }

    /// The same effects for paint redrawn at `scale` of its size with the canvas point
    /// `origin` at the new picture's top left (a plugin layer drawn sharp zoomed in): every
    /// size and offset in canvas pixels scaled, a pattern's tile with it and its phase
    /// moved to where the pattern's origin stands in the new picture, so the effects show
    /// as they do on the canvas, only sharper. Ratios (opacities, a gradient's scale
    /// across the paint's box, depth) and angles stand as they are.
    pub fn scaled(&self, scale: f32, origin: [f32; 2]) -> LayerFx {
        let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
        let phase = |x: f32, y: f32| ((x - origin[0]) * scale, (y - origin[1]) * scale);
        let mut fx = self.clone();
        fx.stroke.size *= scale;
        fx.stroke.pattern_scale *= scale;
        (fx.stroke.pattern_phase_x, fx.stroke.pattern_phase_y) =
            phase(fx.stroke.pattern_phase_x, fx.stroke.pattern_phase_y);
        for s in [&mut fx.drop_shadow, &mut fx.inner_shadow] {
            s.dx *= scale;
            s.dy *= scale;
            s.blur *= scale;
            if s.distance >= 0.0 {
                s.distance *= scale;
            }
        }
        for g in [&mut fx.outer_glow, &mut fx.inner_glow] {
            g.radius *= scale;
        }
        fx.bevel.size *= scale;
        fx.bevel.soften *= scale;
        fx.bevel.texture_scale *= scale;
        (fx.bevel.texture_phase_x, fx.bevel.texture_phase_y) =
            phase(fx.bevel.texture_phase_x, fx.bevel.texture_phase_y);
        fx.satin.distance *= scale;
        fx.satin.size *= scale;
        fx.pattern_overlay.scale *= scale;
        (fx.pattern_overlay.phase_x, fx.pattern_overlay.phase_y) =
            phase(fx.pattern_overlay.phase_x, fx.pattern_overlay.phase_y);
        fx
    }

    /// The light angle the bevel is lit from: the global light's, where it uses that.
    pub fn bevel_angle(&self) -> f32 {
        if self.bevel.use_global_light { self.global_light_angle } else { self.bevel.angle }
    }

    /// The stroke, drop shadow and outer glow taken from a text stretch's own effects (the
    /// settings a text layer already carries), the other effects left as they are. An effect the
    /// text has at nothing (no width, no opacity) reads as switched off, its other settings
    /// kept so switching it back on in the fx panel brings them back. The detailed settings
    /// the text effects have no home for (blend modes, spread, choke and kin) are likewise
    /// kept as they were.
    pub fn from_text_effects(&mut self, e: &TextEffects) {
        self.stroke.on = e.stroke_width > 0.0;
        if e.stroke_width > 0.0 {
            self.stroke.size = e.stroke_width;
        }
        self.stroke.color = e.stroke_color;
        // stroke opacity is the fx panel's alone (the text effects have none): kept as it was
        self.drop_shadow.on = e.shadow_opacity > 0.0;
        if e.shadow_opacity > 0.0 {
            self.drop_shadow.opacity = e.shadow_opacity;
        }
        self.drop_shadow.color = e.shadow_color;
        self.drop_shadow.dx = e.shadow_dx;
        self.drop_shadow.dy = e.shadow_dy;
        self.drop_shadow.blur = e.shadow_blur;
        // the angle/distance the offset implies, unless the global light governs the offset
        // (then the distance alone is the offset's length, the angle kept)
        self.drop_shadow.distance = (e.shadow_dx * e.shadow_dx + e.shadow_dy * e.shadow_dy).sqrt();
        if !self.drop_shadow.use_global_light {
            self.drop_shadow.angle = angle(e.shadow_dy.atan2(-e.shadow_dx).to_degrees());
        }
        self.outer_glow.on = e.glow_opacity > 0.0;
        if e.glow_opacity > 0.0 {
            self.outer_glow.opacity = e.glow_opacity;
        }
        self.outer_glow.color = e.glow_color;
        self.outer_glow.radius = e.glow_radius;
    }

    /// The stroke, drop shadow and outer glow written into a text stretch's effects, its scale
    /// and everything else kept: switched off writes nothing (width/opacity 0), as the text
    /// panel has always kept an effect that is off. Stroke opacity and the detailed settings
    /// have no home in the text effects; they stay in the layer's `LayerFx`, which the text
    /// drawing reads beside the stretch's own.
    pub fn into_text_effects(&self, e: &mut TextEffects) {
        e.stroke_width = if self.stroke.on { self.stroke.size } else { 0.0 };
        e.stroke_color = self.stroke.color;
        e.shadow_opacity = if self.drop_shadow.on { self.drop_shadow.opacity } else { 0.0 };
        e.shadow_color = self.drop_shadow.color;
        e.shadow_dx = self.drop_shadow.dx;
        e.shadow_dy = self.drop_shadow.dy;
        e.shadow_blur = self.drop_shadow.blur;
        e.glow_opacity = if self.outer_glow.on { self.outer_glow.opacity } else { 0.0 };
        e.glow_color = self.outer_glow.color;
        e.glow_radius = self.outer_glow.radius;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaled_sizes_the_effects_for_the_picture_drawn() {
        let mut fx = LayerFx::default();
        fx.stroke.on = true;
        fx.stroke.size = 4.0;
        fx.stroke.pattern_scale = 2.0;
        fx.stroke.pattern_phase_x = 10.0;
        fx.drop_shadow.on = true;
        fx.drop_shadow.distance = 5.0;
        fx.drop_shadow.blur = 3.0;
        fx.outer_glow.on = true;
        fx.outer_glow.radius = 8.0;
        fx.bevel.on = true;
        fx.bevel.size = 5.0;
        fx.satin.on = true;
        fx.satin.distance = 11.0;
        fx.pattern_overlay.on = true;
        fx.pattern_overlay.phase_y = 7.0;
        let fx = fx.sanitized();
        let big = fx.scaled(2.0, [4.0, 1.0]);
        assert_eq!(big.stroke.size, 8.0);
        assert_eq!(big.stroke.pattern_scale, 4.0);
        assert_eq!(big.stroke.pattern_phase_x, 12.0, "(10 - 4) * 2");
        assert_eq!(big.drop_shadow.distance, 10.0);
        assert!((big.drop_shadow.dx - 2.0 * fx.drop_shadow.dx).abs() < 0.01);
        assert_eq!(big.drop_shadow.blur, 6.0);
        assert_eq!(big.outer_glow.radius, 16.0);
        assert_eq!(big.bevel.size, 10.0);
        assert_eq!(big.satin.distance, 22.0);
        assert_eq!(big.pattern_overlay.phase_y, 12.0, "(7 - 1) * 2");
        assert_eq!(big.fill_opacity, fx.fill_opacity, "ratios stand");
        assert_eq!(fx.scaled(f32::NAN, [0.0, 0.0]).stroke.size, 4.0, "a bad scale is 1");
    }

    #[test]
    fn baked_stroke_rims_round_the_paint_without_cuts() {
        // a white square with a 4px black outside stroke baked in, as a PSD text
        // layer's fill and style come in
        let (w, h) = (40usize, 40usize);
        let mut rgba = vec![0u8; w * h * 4];
        for y in 15..25 {
            for x in 15..25 {
                rgba[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        let mut fx = LayerFx::default();
        fx.stroke.on = true;
        fx.stroke.size = 4.0;
        fx.stroke.color = [0.0, 0.0, 0.0];
        bake_outer_effects(&mut rgba, w, h, &fx);
        let alpha = |x: usize, y: usize| rgba[(y * w + x) * 4 + 3];
        // the rim stands 4px out on the sides and rounds the corner by distance:
        // solid 3px out, fading on the 4th (as Photoshop's own rim measures),
        // gone past it — no square notch
        assert_eq!(alpha(12, 20), 255, "3px left of the paint");
        let rim = alpha(11, 20);
        assert!(rim > 0 && rim < 255, "the 4th pixel fades: {rim}");
        assert_eq!(alpha(10, 20), 0, "5px left is past the stroke");
        assert_eq!(alpha(13, 13), 255, "diagonally inside the reach");
        let corner = alpha(12, 12);
        assert!(corner > 0 && corner < 255, "the corner fades by distance: {corner}");
        assert_eq!(alpha(11, 11), 0, "past the corner's radius");
        assert_eq!(alpha(20, 20), 255);
        assert_eq!(rgba[(20 * w + 20) * 4], 255, "the fill stands over its stroke");
    }

    #[test]
    fn blending_options_default_to_blending_as_always() {
        let b = BlendingOptions::default();
        assert_eq!(b.channels, [true; 3]);
        assert_eq!(b.knockout, 0);
        assert!(b.blend_interior_as_group && b.blend_clipped_as_group);
        assert!(b.transparency_shapes_layer && !b.layer_mask_hides_effects);
        assert_eq!(b.blend_if_channel, 0);
        assert_eq!(b.blend_if_this, [0, 0, 255, 255]);
        assert_eq!(b.blend_if_under, [0, 0, 255, 255]);
        assert!(b.is_default() && !b.is_active());
        assert_eq!(LayerFx::default().blending, b);
        assert!(!LayerFx::default().any_on());
        // any one option away from its default makes the layer's fx count as on
        let mut fx = LayerFx::default();
        fx.blending.channels[1] = false;
        assert!(fx.blending.is_active() && !fx.blending.is_default() && fx.any_on());
        // but no effect itself is on, so it composites without an effects pass
        assert!(!fx.effects_on());
    }

    #[test]
    fn an_old_file_without_blending_options_reads_the_defaults() {
        // no blending field at all, as a file from before it reads
        let fx: LayerFx =
            serde_json::from_str(r#"{"fill_opacity":0.5,"stroke":{"on":true,"size":3.0}}"#).unwrap();
        assert_eq!(fx.blending, BlendingOptions::default());
        // and a blending object with only some fields: the rest at their defaults,
        // the channels and ranges included (not all-off / all-zero)
        let fx: LayerFx =
            serde_json::from_str(r#"{"blending":{"knockout":2,"blend_if_this":[10,40,200,240]}}"#)
                .unwrap();
        assert_eq!(fx.blending.knockout, 2);
        assert_eq!(fx.blending.blend_if_this, [10, 40, 200, 240]);
        assert_eq!(fx.blending.channels, [true; 3]);
        assert!(fx.blending.blend_interior_as_group && fx.blending.transparency_shapes_layer);
        assert_eq!(fx.blending.blend_if_under, [0, 0, 255, 255]);
        assert!(fx.any_on(), "a deep knockout alone counts");
        // a set blending round-trips through JSON as it was
        let mut fx = LayerFx::default();
        fx.blending.channels = [true, false, true];
        fx.blending.layer_mask_hides_effects = true;
        fx.blending.blend_if_channel = 3;
        fx.blending.blend_if_under = [0, 0, 128, 255];
        let back: LayerFx = serde_json::from_str(&serde_json::to_string(&fx).unwrap()).unwrap();
        assert_eq!(back, fx);
    }

    #[test]
    fn sanitized_brings_the_blending_options_into_range() {
        let mut fx = LayerFx::default();
        fx.blending.knockout = 7;
        fx.blending.blend_if_channel = 9;
        fx.blending.blend_if_this = [10, 5, 200, 100];
        fx.blending.blend_if_under = [255, 0, 0, 0];
        let fx = fx.sanitized();
        assert_eq!(fx.blending.knockout, 2);
        assert_eq!(fx.blending.blend_if_channel, 3);
        assert_eq!(fx.blending.blend_if_this, [10, 10, 200, 200]);
        assert_eq!(fx.blending.blend_if_under, [255, 255, 255, 255]);
        for range in [fx.blending.blend_if_this, fx.blending.blend_if_under] {
            assert!(range[0] <= range[1] && range[1] <= range[2] && range[2] <= range[3]);
        }
        // already in order stands as it was
        let b = BlendingOptions { blend_if_this: [10, 40, 200, 240], ..Default::default() };
        assert_eq!(b.sanitized(), b);
    }

    #[test]
    fn defaults_are_all_off_and_reach_nothing() {
        let fx = LayerFx::default();
        assert!(!fx.any_on());
        assert_eq!(fx.reach(), 0.0);
    }

    #[test]
    fn sanitized_brings_every_number_into_range() {
        let mut fx = LayerFx::default();
        fx.stroke.on = true;
        fx.stroke.size = f32::NAN;
        fx.drop_shadow.opacity = 4.0;
        fx.drop_shadow.angle = -1.0;
        fx.drop_shadow.distance = -1.0;
        fx.drop_shadow.dx = -5000.0;
        fx.bevel.angle = 725.0;
        fx.bevel.depth = 40.0;
        fx.gradient_overlay.angle = -90.0;
        fx.fill_opacity = 2.0;
        let fx = fx.sanitized();
        assert_eq!(fx.stroke.size, 0.0);
        assert_eq!(fx.drop_shadow.opacity, 1.0);
        assert!((fx.drop_shadow.dx + 1000.0).abs() < 0.1, "{}", fx.drop_shadow.dx);
        assert_eq!(fx.bevel.angle, 5.0);
        assert_eq!(fx.bevel.depth, 10.0);
        assert_eq!(fx.gradient_overlay.angle, 270.0);
        assert_eq!(fx.fill_opacity, 1.0);
    }

    #[test]
    fn an_old_files_shadow_offset_gives_its_angle_and_distance() {
        // as an old file reads: no angle/distance/blend fields at all
        let fx: LayerFx = serde_json::from_str(
            r#"{"drop_shadow":{"on":true,"opacity":0.5,"color":[0,0,0],"dx":5.0,"dy":8.66,"blur":4.0}}"#,
        )
        .unwrap();
        assert_eq!(fx.drop_shadow.blend, 0, "a missing blend reads Normal, the old look");
        assert_eq!(fx.fill_opacity, 1.0);
        assert_eq!(fx.global_light_angle, 120.0);
        let fx = fx.sanitized();
        assert!((fx.drop_shadow.angle - 120.0).abs() < 0.1, "{}", fx.drop_shadow.angle);
        assert!((fx.drop_shadow.distance - 10.0).abs() < 0.1, "{}", fx.drop_shadow.distance);
        assert!((fx.drop_shadow.dx - 5.0).abs() < 0.1 && (fx.drop_shadow.dy - 8.66).abs() < 0.1);
    }

    #[test]
    fn a_new_effect_starts_at_photoshops_defaults() {
        let fx = LayerFx::default();
        assert_eq!(fx.drop_shadow.blend, 1, "multiply");
        assert_eq!(fx.outer_glow.blend, 7, "screen");
        assert_eq!(fx.bevel.highlight_blend, 7);
        assert_eq!(fx.bevel.shadow_blend, 1);
        assert_eq!(fx.satin.blend, 1);
        assert_eq!(fx.stroke.blend, 0);
    }

    #[test]
    fn the_global_light_moves_a_shadow_that_uses_it() {
        let mut fx = LayerFx::default();
        fx.global_light_angle = 90.0;
        fx.drop_shadow.use_global_light = true;
        fx.drop_shadow.distance = 10.0;
        let fx = fx.sanitized();
        assert!(fx.drop_shadow.dx.abs() < 0.01 && (fx.drop_shadow.dy - 10.0).abs() < 0.01);
        assert_eq!(fx.drop_shadow.angle, 135.0, "its own angle is kept for switching back");
    }

    #[test]
    fn contours_and_patterns_stay_in_range() {
        for preset in 0..=5 {
            assert_eq!(contour_curve(preset, 0.0), 0.0);
            assert_eq!(contour_curve(preset, 1.0), 1.0);
            for i in 0..=20 {
                let v = contour_curve(preset, i as f32 / 20.0);
                assert!((0.0..=1.0).contains(&v), "{preset} {i} {v}");
            }
        }
        for id in 0..=5 {
            for x in 0..48 {
                for y in 0..48 {
                    let v = pattern_value(id, x as f32, y as f32, 1.0, 30.0);
                    assert!((0.0..=1.0).contains(&v), "{id} {x} {y} {v}");
                }
            }
        }
        assert_eq!(blend_colour([1.0; 3], [0.0; 3], 1), [0.0; 3], "multiply");
        assert_eq!(blend_colour([0.0; 3], [1.0; 3], 7), [1.0; 3], "screen");
    }

    #[test]
    fn a_custom_contour_draws_by_its_points_and_an_old_file_by_its_preset() {
        let points = vec![
            ContourPoint { x: 0.0, y: 0.0 },
            ContourPoint { x: 0.25, y: 1.0 },
            ContourPoint { x: 1.0, y: 0.5 },
        ];
        assert_eq!(contour_curve_of(0, &points, 0.0), 0.0);
        assert_eq!(contour_curve_of(0, &points, 0.25), 1.0);
        assert!((contour_curve_of(0, &points, 0.625) - 0.75).abs() < 1e-6);
        assert_eq!(contour_curve_of(0, &points, 1.0), 0.5);
        // no points (an old file): the preset, and the LUT is the preset's
        assert_eq!(contour_curve_of(1, &[], 0.5), contour_curve(1, 0.5));
        assert_eq!(contour_lut(0, &[])[255], 255);
        assert_eq!(contour_lut(0, &points)[255], 128);
        // sanitized: sorted, clamped, one point at a place, nonsense dropped
        let messy = sanitized_contour_points(&[
            ContourPoint { x: 2.0, y: -1.0 },
            ContourPoint { x: 0.5, y: 0.25 },
            ContourPoint { x: 0.5, y: 0.75 },
            ContourPoint { x: f32::NAN, y: 0.0 },
        ]);
        assert_eq!(messy, vec![ContourPoint { x: 0.5, y: 0.75 }, ContourPoint { x: 1.0, y: 0.0 }]);
        assert!(sanitized_contour_points(&[ContourPoint { x: 0.5, y: 0.5 }]).is_empty());
        // old JSON without the new fields reads as procedural patterns and preset contours
        let fx: LayerFx = serde_json::from_str(
            r#"{"stroke":{"on":true,"fill_type":2,"pattern_id":3},"pattern_overlay":{"on":true}}"#,
        )
        .unwrap();
        assert!(fx.stroke.pattern_image.is_empty() && fx.pattern_overlay.pattern_image.is_empty());
        assert!(fx.drop_shadow.contour_points.is_empty());
        assert!(fx.pattern_images().is_empty());
        // and a custom one round-trips, named once however many effects share it
        let mut fx = LayerFx::default();
        fx.stroke.pattern_image = "pat-abc".into();
        fx.pattern_overlay.pattern_image = "pat-abc".into();
        fx.bevel.texture_image = "pat-def".into();
        fx.satin.contour_points = points;
        let fx = fx.clone().sanitized();
        assert_eq!(fx.pattern_images(), ["pat-abc", "pat-def"]);
        let back: LayerFx = serde_json::from_str(&serde_json::to_string(&fx).unwrap()).unwrap();
        assert_eq!(back.sanitized(), fx);
        assert!(fx.contour_luts()[6].1 && !fx.contour_luts()[0].1);
    }

    #[test]
    fn text_effects_round_trip_through_the_fx_shape() {
        let mut e = TextEffects::default();
        e.stroke_width = 6.0;
        e.stroke_color = [1.0, 0.0, 0.0];
        e.shadow_opacity = 0.5;
        e.shadow_dx = 10.0;
        e.shadow_dy = -3.0;
        e.glow_opacity = 0.0;
        let mut fx = LayerFx::default();
        fx.from_text_effects(&e);
        assert!(fx.stroke.on && fx.drop_shadow.on && !fx.outer_glow.on);
        assert_eq!(fx.stroke.size, 6.0);
        assert_eq!(fx.drop_shadow.dy, -3.0);
        // the effects text never had are untouched by the trip
        fx.inner_shadow.on = true;
        let mut back = TextEffects::default();
        back.scale_x = 2.0;
        fx.into_text_effects(&mut back);
        assert_eq!(back.stroke_width, 6.0);
        assert_eq!(back.shadow_opacity, 0.5);
        assert_eq!(back.glow_opacity, 0.0);
        assert_eq!(back.scale_x, 2.0, "the text's own scale is kept");
    }

    #[test]
    fn switched_off_text_effects_keep_their_settings_for_switching_back_on() {
        let mut fx = LayerFx::default();
        fx.stroke.size = 9.0;
        fx.from_text_effects(&TextEffects::default());
        assert!(!fx.stroke.on);
        assert_eq!(fx.stroke.size, 9.0);
    }

    #[test]
    fn spread_is_a_distance_shift_not_a_gain() {
        // a straight edge blurred by sigma 5 (size 10): alpha at distance d outside
        let alpha = |d: f32| normal_cdf(-d / 5.0);
        for d in [-10.0, -5.0, 0.0, 5.0, 10.0] {
            assert!((distance_from_alpha(alpha(d), 5.0) - d).abs() < 0.05, "{d}");
            // no spread: the falloff as it was
            assert!((spread_alpha(alpha(d), 10.0, 0.0) - alpha(d)).abs() < 1e-6, "{d}");
        }
        // half spread: the half-alpha edge stands half the size (5px) past the paint
        assert!((spread_alpha(alpha(5.0), 10.0, 0.5) - 0.5).abs() < 0.02);
        // and what is left of the blur is half as wide: at the edge itself it is near solid
        assert!(spread_alpha(alpha(0.0), 10.0, 0.5) > 0.97);
        // full spread: solid out to the size, a pixel-soft edge there, nothing well past it
        assert!(spread_alpha(alpha(8.0), 10.0, 1.0) > 0.99);
        assert!((spread_alpha(alpha(10.0), 10.0, 1.0) - 0.5).abs() < 0.05);
        assert!(spread_alpha(alpha(13.0), 10.0, 1.0) < 0.01);
        // monotone in both the falloff and the spread
        for gain in [0.0, 0.25, 0.5, 1.0] {
            let mut last = 0.0;
            for i in 0..=20 {
                let v = spread_alpha(i as f32 / 20.0, 10.0, gain);
                assert!(v >= last - 1e-6, "{gain} {i}");
                last = v;
            }
        }
    }

    #[test]
    fn outer_effects_are_the_ones_past_the_paint() {
        let mut fx = LayerFx::default();
        assert!(!fx.any_outer_on() && !fx.outer_blends_below());
        fx.inner_shadow.on = true;
        fx.stroke.on = true;
        fx.stroke.position = 1;
        assert!(!fx.any_outer_on(), "inner shadow and an inside stroke show nowhere past the paint");
        fx.stroke.position = 2;
        assert!(fx.any_outer_on() && !fx.outer_blends_below(), "a centred normal stroke");
        fx.drop_shadow.on = true;
        assert!(fx.outer_blends_below(), "Photoshop's multiply shadow blends with what is below");
        fx.drop_shadow.blend = 0;
        assert!(!fx.outer_blends_below());
        fx.bevel.on = true;
        fx.bevel.style = 1;
        assert!(!fx.outer_blends_below(), "an inner bevel is no outer effect");
        fx.bevel.style = 3;
        assert!(fx.outer_blends_below(), "a pillow emboss's screen highlight is");
    }

    #[test]
    fn reach_covers_the_widest_switched_on_effect() {
        let mut fx = LayerFx::default();
        fx.stroke.on = true;
        fx.stroke.size = 10.0;
        fx.outer_glow.on = true;
        fx.outer_glow.radius = 8.0;
        fx.inner_shadow.on = true;
        fx.inner_shadow.blur = 100.0;
        assert_eq!(fx.reach(), 16.0, "inner effects reach no further than the paint");
        fx.stroke.position = 1;
        fx.outer_glow.on = false;
        assert_eq!(fx.reach(), 0.0, "an inside stroke reaches nowhere past the paint");
    }
}
