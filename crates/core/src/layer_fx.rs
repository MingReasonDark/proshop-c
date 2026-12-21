//! Photoshop-style layer effects (the fx panel): a layer's stroke, shadows, glows, bevel and
//! overlays, each switched and set on its own (the engine's `LayerFx`, kept with the layer).
//! On a text layer the stroke, drop shadow and outer glow are the text's own effects, read and
//! written through so the fx panel and the text style sheet never hold rival copies, and the
//! letters are drawn again into the layer as they change; the other effects draw over the
//! letters in the same drawing. On any other layer (ordinary or a plugin's, a vector layer
//! say) the settings are kept with the layer (and come in from a PSD's layer styles instead
//! of being dropped), and the composite draws them over the layer's paint (the GPU canvas's
//! effects passes), shown at once as the panel changes them.
//!
//! A panel drag is one undo step: the first change holds the layer's pixels aside, the changes
//! show at once, and `done` (or anything else that settles the canvas) makes the one step.

use procraft_engine::document::{Document, LayerId, LayerKind};
use procraft_engine::document::FxPattern;
use procraft_engine::fx::{BlendingOptions, ContourPoint, LayerFx};
use procraft_engine::geom::IRect;

use crate::text::TextInfo;
use crate::{CanvasSession, State};

/// A layer's effects as the fx panel shows them: every effect's switch and detailed settings
/// (Photoshop's layer-style dialog, flattened), colours 0..1, sizes and offsets in canvas
/// pixels, angles in degrees, scales as ratios (1 is 100%), blend modes as `BlendMode::id`
/// numbers, and the small numbered choices (positions, fill types, contours, techniques,
/// styles, pattern ids) as the engine's `fx` module numbers them.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct LayerFxInfo {
    pub stroke_on: bool,
    pub stroke_size: f32,
    pub stroke_r: f32,
    pub stroke_g: f32,
    pub stroke_b: f32,
    pub stroke_opacity: f32,
    pub drop_shadow_on: bool,
    pub drop_shadow_opacity: f32,
    pub drop_shadow_r: f32,
    pub drop_shadow_g: f32,
    pub drop_shadow_b: f32,
    pub drop_shadow_dx: f32,
    pub drop_shadow_dy: f32,
    pub drop_shadow_blur: f32,
    pub inner_shadow_on: bool,
    pub inner_shadow_opacity: f32,
    pub inner_shadow_r: f32,
    pub inner_shadow_g: f32,
    pub inner_shadow_b: f32,
    pub inner_shadow_dx: f32,
    pub inner_shadow_dy: f32,
    pub inner_shadow_blur: f32,
    pub outer_glow_on: bool,
    pub outer_glow_opacity: f32,
    pub outer_glow_r: f32,
    pub outer_glow_g: f32,
    pub outer_glow_b: f32,
    pub outer_glow_radius: f32,
    pub inner_glow_on: bool,
    pub inner_glow_opacity: f32,
    pub inner_glow_r: f32,
    pub inner_glow_g: f32,
    pub inner_glow_b: f32,
    pub inner_glow_radius: f32,
    pub bevel_on: bool,
    pub bevel_size: f32,
    pub bevel_depth: f32,
    pub bevel_angle: f32,
    pub bevel_highlight_r: f32,
    pub bevel_highlight_g: f32,
    pub bevel_highlight_b: f32,
    pub bevel_highlight_opacity: f32,
    pub bevel_shadow_r: f32,
    pub bevel_shadow_g: f32,
    pub bevel_shadow_b: f32,
    pub bevel_shadow_opacity: f32,
    pub color_overlay_on: bool,
    pub color_overlay_r: f32,
    pub color_overlay_g: f32,
    pub color_overlay_b: f32,
    pub color_overlay_opacity: f32,
    pub gradient_overlay_on: bool,
    pub gradient_a_r: f32,
    pub gradient_a_g: f32,
    pub gradient_a_b: f32,
    pub gradient_b_r: f32,
    pub gradient_b_g: f32,
    pub gradient_b_b: f32,
    pub gradient_overlay_opacity: f32,
    pub gradient_overlay_angle: f32,
    pub fill_opacity: f32,
    pub global_light_angle: f32,
    pub stroke_blend: u32,
    pub stroke_position: u8,
    pub stroke_fill_type: u8,
    pub stroke_gradient_a_r: f32,
    pub stroke_gradient_a_g: f32,
    pub stroke_gradient_a_b: f32,
    pub stroke_gradient_b_r: f32,
    pub stroke_gradient_b_g: f32,
    pub stroke_gradient_b_b: f32,
    pub stroke_gradient_angle: f32,
    pub stroke_gradient_scale: f32,
    pub stroke_gradient_reverse: bool,
    pub stroke_pattern_id: u8,
    pub stroke_pattern_scale: f32,
    pub drop_shadow_blend: u32,
    pub drop_shadow_angle: f32,
    pub drop_shadow_distance: f32,
    pub drop_shadow_use_global_light: bool,
    pub drop_shadow_spread: f32,
    pub drop_shadow_contour: u8,
    pub drop_shadow_antialias: bool,
    pub drop_shadow_noise: f32,
    pub inner_shadow_blend: u32,
    pub inner_shadow_angle: f32,
    pub inner_shadow_distance: f32,
    pub inner_shadow_use_global_light: bool,
    pub inner_shadow_spread: f32,
    pub inner_shadow_contour: u8,
    pub inner_shadow_antialias: bool,
    pub inner_shadow_noise: f32,
    pub outer_glow_blend: u32,
    pub outer_glow_choke: f32,
    pub outer_glow_contour: u8,
    pub outer_glow_antialias: bool,
    pub outer_glow_noise: f32,
    pub outer_glow_range: f32,
    pub outer_glow_jitter: f32,
    pub outer_glow_technique: u8,
    pub outer_glow_fill_type: u8,
    pub outer_glow_color_b_r: f32,
    pub outer_glow_color_b_g: f32,
    pub outer_glow_color_b_b: f32,
    pub inner_glow_blend: u32,
    pub inner_glow_choke: f32,
    pub inner_glow_contour: u8,
    pub inner_glow_antialias: bool,
    pub inner_glow_noise: f32,
    pub inner_glow_range: f32,
    pub inner_glow_jitter: f32,
    pub inner_glow_technique: u8,
    pub inner_glow_fill_type: u8,
    pub inner_glow_color_b_r: f32,
    pub inner_glow_color_b_g: f32,
    pub inner_glow_color_b_b: f32,
    pub inner_glow_source: u8,
    pub bevel_style: u8,
    pub bevel_technique: u8,
    pub bevel_direction_up: bool,
    pub bevel_soften: f32,
    pub bevel_altitude: f32,
    pub bevel_use_global_light: bool,
    pub bevel_gloss_contour: u8,
    pub bevel_antialias: bool,
    pub bevel_highlight_blend: u32,
    pub bevel_shadow_blend: u32,
    pub bevel_contour_on: bool,
    pub bevel_contour_preset: u8,
    pub bevel_contour_range: f32,
    pub bevel_texture_on: bool,
    pub bevel_texture_pattern: u8,
    pub bevel_texture_scale: f32,
    pub bevel_texture_depth: f32,
    pub bevel_texture_invert: bool,
    pub satin_on: bool,
    pub satin_blend: u32,
    pub satin_r: f32,
    pub satin_g: f32,
    pub satin_b: f32,
    pub satin_opacity: f32,
    pub satin_angle: f32,
    pub satin_distance: f32,
    pub satin_size: f32,
    pub satin_contour: u8,
    pub satin_antialias: bool,
    pub satin_invert: bool,
    pub color_overlay_blend: u32,
    pub gradient_overlay_blend: u32,
    pub gradient_overlay_style: u8,
    pub gradient_overlay_scale: f32,
    pub gradient_overlay_reverse: bool,
    pub gradient_overlay_dither: bool,
    pub gradient_overlay_align_layer: bool,
    pub pattern_overlay_on: bool,
    pub pattern_overlay_blend: u32,
    pub pattern_overlay_pattern_id: u8,
    pub pattern_overlay_scale: f32,
    pub pattern_overlay_opacity: f32,
    pub pattern_overlay_angle: f32,
    /// Custom pattern pictures by the id the document keeps them under (empty: the built-in
    /// procedural pattern), with the name it was brought in under for the panel to show,
    /// and each pattern's turn and phase shift in canvas pixels.
    pub stroke_pattern_image: String,
    pub stroke_pattern_image_name: String,
    pub stroke_pattern_angle: f32,
    pub stroke_pattern_phase_x: f32,
    pub stroke_pattern_phase_y: f32,
    pub bevel_texture_image: String,
    pub bevel_texture_image_name: String,
    pub bevel_texture_angle: f32,
    pub bevel_texture_phase_x: f32,
    pub bevel_texture_phase_y: f32,
    pub pattern_overlay_image: String,
    pub pattern_overlay_image_name: String,
    pub pattern_overlay_phase_x: f32,
    pub pattern_overlay_phase_y: f32,
    /// Each contour's own curve points, flattened x, y, x, y... (0..1): empty is the
    /// preset alone, as an old file reads. The panel's curve editor writes these.
    pub drop_shadow_contour_points: Vec<f32>,
    pub inner_shadow_contour_points: Vec<f32>,
    pub outer_glow_contour_points: Vec<f32>,
    pub inner_glow_contour_points: Vec<f32>,
    pub bevel_gloss_contour_points: Vec<f32>,
    pub bevel_contour_points: Vec<f32>,
    pub satin_contour_points: Vec<f32>,
    /// Photoshop's advanced blending options (the engine's `BlendingOptions`, flattened):
    /// which colour channels blend, the knockout (0 none, 1 shallow, 2 deep), whether
    /// interior effects and clipped layers blend as a group, whether the layer's
    /// transparency shapes its effects, whether its layer mask hides its effects, and the
    /// Blend If sliders — `blend_if_channel` what they read (0 grey, 1 red, 2 green,
    /// 3 blue), `blend_if_this_0..3` / `blend_if_under_0..3` the This Layer / Underlying
    /// Layer ranges as dark outer, dark inner, light inner, light outer (0..255).
    pub blend_channel_r: bool,
    pub blend_channel_g: bool,
    pub blend_channel_b: bool,
    pub knockout: u8,
    pub blend_interior_as_group: bool,
    pub blend_clipped_as_group: bool,
    pub transparency_shapes_layer: bool,
    pub layer_mask_hides_effects: bool,
    pub blend_if_channel: u8,
    pub blend_if_this_0: u8,
    pub blend_if_this_1: u8,
    pub blend_if_this_2: u8,
    pub blend_if_this_3: u8,
    pub blend_if_under_0: u8,
    pub blend_if_under_1: u8,
    pub blend_if_under_2: u8,
    pub blend_if_under_3: u8,
}

/// A contour's points as the panel carries them, flattened.
fn flat_points(points: &[ContourPoint]) -> Vec<f32> {
    points.iter().flat_map(|p| [p.x, p.y]).collect()
}

/// The panel's flattened points as a contour's own (a trailing half point left out).
fn contour_points(flat: &[f32]) -> Vec<ContourPoint> {
    flat.as_chunks::<2>().0.iter().map(|&[x, y]| ContourPoint { x, y }).collect()
}

impl From<&LayerFx> for LayerFxInfo {
    fn from(fx: &LayerFx) -> Self {
        let (s, d, i) = (&fx.stroke, &fx.drop_shadow, &fx.inner_shadow);
        let (og, ig, bv) = (&fx.outer_glow, &fx.inner_glow, &fx.bevel);
        let (st, co, go, po) = (&fx.satin, &fx.color_overlay, &fx.gradient_overlay, &fx.pattern_overlay);
        LayerFxInfo {
            stroke_on: s.on,
            stroke_size: s.size,
            stroke_r: s.color[0],
            stroke_g: s.color[1],
            stroke_b: s.color[2],
            stroke_opacity: s.opacity,
            drop_shadow_on: d.on,
            drop_shadow_opacity: d.opacity,
            drop_shadow_r: d.color[0],
            drop_shadow_g: d.color[1],
            drop_shadow_b: d.color[2],
            drop_shadow_dx: d.dx,
            drop_shadow_dy: d.dy,
            drop_shadow_blur: d.blur,
            inner_shadow_on: i.on,
            inner_shadow_opacity: i.opacity,
            inner_shadow_r: i.color[0],
            inner_shadow_g: i.color[1],
            inner_shadow_b: i.color[2],
            inner_shadow_dx: i.dx,
            inner_shadow_dy: i.dy,
            inner_shadow_blur: i.blur,
            outer_glow_on: og.on,
            outer_glow_opacity: og.opacity,
            outer_glow_r: og.color[0],
            outer_glow_g: og.color[1],
            outer_glow_b: og.color[2],
            outer_glow_radius: og.radius,
            inner_glow_on: ig.on,
            inner_glow_opacity: ig.opacity,
            inner_glow_r: ig.color[0],
            inner_glow_g: ig.color[1],
            inner_glow_b: ig.color[2],
            inner_glow_radius: ig.radius,
            bevel_on: bv.on,
            bevel_size: bv.size,
            bevel_depth: bv.depth,
            bevel_angle: bv.angle,
            bevel_highlight_r: bv.highlight_color[0],
            bevel_highlight_g: bv.highlight_color[1],
            bevel_highlight_b: bv.highlight_color[2],
            bevel_highlight_opacity: bv.highlight_opacity,
            bevel_shadow_r: bv.shadow_color[0],
            bevel_shadow_g: bv.shadow_color[1],
            bevel_shadow_b: bv.shadow_color[2],
            bevel_shadow_opacity: bv.shadow_opacity,
            color_overlay_on: co.on,
            color_overlay_r: co.color[0],
            color_overlay_g: co.color[1],
            color_overlay_b: co.color[2],
            color_overlay_opacity: co.opacity,
            gradient_overlay_on: go.on,
            gradient_a_r: go.color_a[0],
            gradient_a_g: go.color_a[1],
            gradient_a_b: go.color_a[2],
            gradient_b_r: go.color_b[0],
            gradient_b_g: go.color_b[1],
            gradient_b_b: go.color_b[2],
            gradient_overlay_opacity: go.opacity,
            gradient_overlay_angle: go.angle,
            fill_opacity: fx.fill_opacity,
            global_light_angle: fx.global_light_angle,
            stroke_blend: s.blend,
            stroke_position: s.position,
            stroke_fill_type: s.fill_type,
            stroke_gradient_a_r: s.gradient_a[0],
            stroke_gradient_a_g: s.gradient_a[1],
            stroke_gradient_a_b: s.gradient_a[2],
            stroke_gradient_b_r: s.gradient_b[0],
            stroke_gradient_b_g: s.gradient_b[1],
            stroke_gradient_b_b: s.gradient_b[2],
            stroke_gradient_angle: s.gradient_angle,
            stroke_gradient_scale: s.gradient_scale,
            stroke_gradient_reverse: s.gradient_reverse,
            stroke_pattern_id: s.pattern_id,
            stroke_pattern_scale: s.pattern_scale,
            drop_shadow_blend: d.blend,
            drop_shadow_angle: d.angle,
            drop_shadow_distance: d.distance,
            drop_shadow_use_global_light: d.use_global_light,
            drop_shadow_spread: d.spread,
            drop_shadow_contour: d.contour,
            drop_shadow_antialias: d.antialias,
            drop_shadow_noise: d.noise,
            inner_shadow_blend: i.blend,
            inner_shadow_angle: i.angle,
            inner_shadow_distance: i.distance,
            inner_shadow_use_global_light: i.use_global_light,
            inner_shadow_spread: i.spread,
            inner_shadow_contour: i.contour,
            inner_shadow_antialias: i.antialias,
            inner_shadow_noise: i.noise,
            outer_glow_blend: og.blend,
            outer_glow_choke: og.choke,
            outer_glow_contour: og.contour,
            outer_glow_antialias: og.antialias,
            outer_glow_noise: og.noise,
            outer_glow_range: og.range,
            outer_glow_jitter: og.jitter,
            outer_glow_technique: og.technique,
            outer_glow_fill_type: og.fill_type,
            outer_glow_color_b_r: og.color_b[0],
            outer_glow_color_b_g: og.color_b[1],
            outer_glow_color_b_b: og.color_b[2],
            inner_glow_blend: ig.blend,
            inner_glow_choke: ig.choke,
            inner_glow_contour: ig.contour,
            inner_glow_antialias: ig.antialias,
            inner_glow_noise: ig.noise,
            inner_glow_range: ig.range,
            inner_glow_jitter: ig.jitter,
            inner_glow_technique: ig.technique,
            inner_glow_fill_type: ig.fill_type,
            inner_glow_color_b_r: ig.color_b[0],
            inner_glow_color_b_g: ig.color_b[1],
            inner_glow_color_b_b: ig.color_b[2],
            inner_glow_source: ig.source,
            bevel_style: bv.style,
            bevel_technique: bv.technique,
            bevel_direction_up: bv.direction_up,
            bevel_soften: bv.soften,
            bevel_altitude: bv.altitude,
            bevel_use_global_light: bv.use_global_light,
            bevel_gloss_contour: bv.gloss_contour,
            bevel_antialias: bv.antialias,
            bevel_highlight_blend: bv.highlight_blend,
            bevel_shadow_blend: bv.shadow_blend,
            bevel_contour_on: bv.contour_on,
            bevel_contour_preset: bv.contour_preset,
            bevel_contour_range: bv.contour_range,
            bevel_texture_on: bv.texture_on,
            bevel_texture_pattern: bv.texture_pattern,
            bevel_texture_scale: bv.texture_scale,
            bevel_texture_depth: bv.texture_depth,
            bevel_texture_invert: bv.texture_invert,
            satin_on: st.on,
            satin_blend: st.blend,
            satin_r: st.color[0],
            satin_g: st.color[1],
            satin_b: st.color[2],
            satin_opacity: st.opacity,
            satin_angle: st.angle,
            satin_distance: st.distance,
            satin_size: st.size,
            satin_contour: st.contour,
            satin_antialias: st.antialias,
            satin_invert: st.invert,
            color_overlay_blend: co.blend,
            gradient_overlay_blend: go.blend,
            gradient_overlay_style: go.style,
            gradient_overlay_scale: go.scale,
            gradient_overlay_reverse: go.reverse,
            gradient_overlay_dither: go.dither,
            gradient_overlay_align_layer: go.align_layer,
            pattern_overlay_on: po.on,
            pattern_overlay_blend: po.blend,
            pattern_overlay_pattern_id: po.pattern_id,
            pattern_overlay_scale: po.scale,
            pattern_overlay_opacity: po.opacity,
            pattern_overlay_angle: po.angle,
            stroke_pattern_image: s.pattern_image.clone(),
            stroke_pattern_image_name: String::new(),
            stroke_pattern_angle: s.pattern_angle,
            stroke_pattern_phase_x: s.pattern_phase_x,
            stroke_pattern_phase_y: s.pattern_phase_y,
            bevel_texture_image: bv.texture_image.clone(),
            bevel_texture_image_name: String::new(),
            bevel_texture_angle: bv.texture_angle,
            bevel_texture_phase_x: bv.texture_phase_x,
            bevel_texture_phase_y: bv.texture_phase_y,
            pattern_overlay_image: po.pattern_image.clone(),
            pattern_overlay_image_name: String::new(),
            pattern_overlay_phase_x: po.phase_x,
            pattern_overlay_phase_y: po.phase_y,
            drop_shadow_contour_points: flat_points(&d.contour_points),
            inner_shadow_contour_points: flat_points(&i.contour_points),
            outer_glow_contour_points: flat_points(&og.contour_points),
            inner_glow_contour_points: flat_points(&ig.contour_points),
            bevel_gloss_contour_points: flat_points(&bv.gloss_contour_points),
            bevel_contour_points: flat_points(&bv.contour_points),
            satin_contour_points: flat_points(&st.contour_points),
            blend_channel_r: fx.blending.channels[0],
            blend_channel_g: fx.blending.channels[1],
            blend_channel_b: fx.blending.channels[2],
            knockout: fx.blending.knockout,
            blend_interior_as_group: fx.blending.blend_interior_as_group,
            blend_clipped_as_group: fx.blending.blend_clipped_as_group,
            transparency_shapes_layer: fx.blending.transparency_shapes_layer,
            layer_mask_hides_effects: fx.blending.layer_mask_hides_effects,
            blend_if_channel: fx.blending.blend_if_channel,
            blend_if_this_0: fx.blending.blend_if_this[0],
            blend_if_this_1: fx.blending.blend_if_this[1],
            blend_if_this_2: fx.blending.blend_if_this[2],
            blend_if_this_3: fx.blending.blend_if_this[3],
            blend_if_under_0: fx.blending.blend_if_under[0],
            blend_if_under_1: fx.blending.blend_if_under[1],
            blend_if_under_2: fx.blending.blend_if_under[2],
            blend_if_under_3: fx.blending.blend_if_under[3],
        }
    }
}

/// A fresh panel's settings: every effect off at Photoshop's defaults for it (multiply shadows,
/// screen glows and kin), fill at full, the global light at 120°.
impl Default for LayerFxInfo {
    fn default() -> Self {
        LayerFxInfo::from(&LayerFx::default())
    }
}

/// Photoshop's defaults for every effect, for the panel's Reset to Default button.
#[uniffi::export]
pub fn default_layer_fx() -> LayerFxInfo {
    LayerFxInfo::default()
}

impl From<LayerFxInfo> for LayerFx {
    fn from(info: LayerFxInfo) -> Self {
        let mut fx = LayerFx::default();
        fx.stroke.on = info.stroke_on;
        fx.stroke.size = info.stroke_size;
        fx.stroke.color[0] = info.stroke_r;
        fx.stroke.color[1] = info.stroke_g;
        fx.stroke.color[2] = info.stroke_b;
        fx.stroke.opacity = info.stroke_opacity;
        fx.drop_shadow.on = info.drop_shadow_on;
        fx.drop_shadow.opacity = info.drop_shadow_opacity;
        fx.drop_shadow.color[0] = info.drop_shadow_r;
        fx.drop_shadow.color[1] = info.drop_shadow_g;
        fx.drop_shadow.color[2] = info.drop_shadow_b;
        fx.drop_shadow.dx = info.drop_shadow_dx;
        fx.drop_shadow.dy = info.drop_shadow_dy;
        fx.drop_shadow.blur = info.drop_shadow_blur;
        fx.inner_shadow.on = info.inner_shadow_on;
        fx.inner_shadow.opacity = info.inner_shadow_opacity;
        fx.inner_shadow.color[0] = info.inner_shadow_r;
        fx.inner_shadow.color[1] = info.inner_shadow_g;
        fx.inner_shadow.color[2] = info.inner_shadow_b;
        fx.inner_shadow.dx = info.inner_shadow_dx;
        fx.inner_shadow.dy = info.inner_shadow_dy;
        fx.inner_shadow.blur = info.inner_shadow_blur;
        fx.outer_glow.on = info.outer_glow_on;
        fx.outer_glow.opacity = info.outer_glow_opacity;
        fx.outer_glow.color[0] = info.outer_glow_r;
        fx.outer_glow.color[1] = info.outer_glow_g;
        fx.outer_glow.color[2] = info.outer_glow_b;
        fx.outer_glow.radius = info.outer_glow_radius;
        fx.inner_glow.on = info.inner_glow_on;
        fx.inner_glow.opacity = info.inner_glow_opacity;
        fx.inner_glow.color[0] = info.inner_glow_r;
        fx.inner_glow.color[1] = info.inner_glow_g;
        fx.inner_glow.color[2] = info.inner_glow_b;
        fx.inner_glow.radius = info.inner_glow_radius;
        fx.bevel.on = info.bevel_on;
        fx.bevel.size = info.bevel_size;
        fx.bevel.depth = info.bevel_depth;
        fx.bevel.angle = info.bevel_angle;
        fx.bevel.highlight_color[0] = info.bevel_highlight_r;
        fx.bevel.highlight_color[1] = info.bevel_highlight_g;
        fx.bevel.highlight_color[2] = info.bevel_highlight_b;
        fx.bevel.highlight_opacity = info.bevel_highlight_opacity;
        fx.bevel.shadow_color[0] = info.bevel_shadow_r;
        fx.bevel.shadow_color[1] = info.bevel_shadow_g;
        fx.bevel.shadow_color[2] = info.bevel_shadow_b;
        fx.bevel.shadow_opacity = info.bevel_shadow_opacity;
        fx.color_overlay.on = info.color_overlay_on;
        fx.color_overlay.color[0] = info.color_overlay_r;
        fx.color_overlay.color[1] = info.color_overlay_g;
        fx.color_overlay.color[2] = info.color_overlay_b;
        fx.color_overlay.opacity = info.color_overlay_opacity;
        fx.gradient_overlay.on = info.gradient_overlay_on;
        fx.gradient_overlay.color_a[0] = info.gradient_a_r;
        fx.gradient_overlay.color_a[1] = info.gradient_a_g;
        fx.gradient_overlay.color_a[2] = info.gradient_a_b;
        fx.gradient_overlay.color_b[0] = info.gradient_b_r;
        fx.gradient_overlay.color_b[1] = info.gradient_b_g;
        fx.gradient_overlay.color_b[2] = info.gradient_b_b;
        fx.gradient_overlay.opacity = info.gradient_overlay_opacity;
        fx.gradient_overlay.angle = info.gradient_overlay_angle;
        fx.fill_opacity = info.fill_opacity;
        fx.global_light_angle = info.global_light_angle;
        fx.stroke.blend = info.stroke_blend;
        fx.stroke.position = info.stroke_position;
        fx.stroke.fill_type = info.stroke_fill_type;
        fx.stroke.gradient_a[0] = info.stroke_gradient_a_r;
        fx.stroke.gradient_a[1] = info.stroke_gradient_a_g;
        fx.stroke.gradient_a[2] = info.stroke_gradient_a_b;
        fx.stroke.gradient_b[0] = info.stroke_gradient_b_r;
        fx.stroke.gradient_b[1] = info.stroke_gradient_b_g;
        fx.stroke.gradient_b[2] = info.stroke_gradient_b_b;
        fx.stroke.gradient_angle = info.stroke_gradient_angle;
        fx.stroke.gradient_scale = info.stroke_gradient_scale;
        fx.stroke.gradient_reverse = info.stroke_gradient_reverse;
        fx.stroke.pattern_id = info.stroke_pattern_id;
        fx.stroke.pattern_scale = info.stroke_pattern_scale;
        fx.drop_shadow.blend = info.drop_shadow_blend;
        fx.drop_shadow.angle = info.drop_shadow_angle;
        fx.drop_shadow.distance = info.drop_shadow_distance;
        fx.drop_shadow.use_global_light = info.drop_shadow_use_global_light;
        fx.drop_shadow.spread = info.drop_shadow_spread;
        fx.drop_shadow.contour = info.drop_shadow_contour;
        fx.drop_shadow.antialias = info.drop_shadow_antialias;
        fx.drop_shadow.noise = info.drop_shadow_noise;
        fx.inner_shadow.blend = info.inner_shadow_blend;
        fx.inner_shadow.angle = info.inner_shadow_angle;
        fx.inner_shadow.distance = info.inner_shadow_distance;
        fx.inner_shadow.use_global_light = info.inner_shadow_use_global_light;
        fx.inner_shadow.spread = info.inner_shadow_spread;
        fx.inner_shadow.contour = info.inner_shadow_contour;
        fx.inner_shadow.antialias = info.inner_shadow_antialias;
        fx.inner_shadow.noise = info.inner_shadow_noise;
        fx.outer_glow.blend = info.outer_glow_blend;
        fx.outer_glow.choke = info.outer_glow_choke;
        fx.outer_glow.contour = info.outer_glow_contour;
        fx.outer_glow.antialias = info.outer_glow_antialias;
        fx.outer_glow.noise = info.outer_glow_noise;
        fx.outer_glow.range = info.outer_glow_range;
        fx.outer_glow.jitter = info.outer_glow_jitter;
        fx.outer_glow.technique = info.outer_glow_technique;
        fx.outer_glow.fill_type = info.outer_glow_fill_type;
        fx.outer_glow.color_b[0] = info.outer_glow_color_b_r;
        fx.outer_glow.color_b[1] = info.outer_glow_color_b_g;
        fx.outer_glow.color_b[2] = info.outer_glow_color_b_b;
        fx.inner_glow.blend = info.inner_glow_blend;
        fx.inner_glow.choke = info.inner_glow_choke;
        fx.inner_glow.contour = info.inner_glow_contour;
        fx.inner_glow.antialias = info.inner_glow_antialias;
        fx.inner_glow.noise = info.inner_glow_noise;
        fx.inner_glow.range = info.inner_glow_range;
        fx.inner_glow.jitter = info.inner_glow_jitter;
        fx.inner_glow.technique = info.inner_glow_technique;
        fx.inner_glow.fill_type = info.inner_glow_fill_type;
        fx.inner_glow.color_b[0] = info.inner_glow_color_b_r;
        fx.inner_glow.color_b[1] = info.inner_glow_color_b_g;
        fx.inner_glow.color_b[2] = info.inner_glow_color_b_b;
        fx.inner_glow.source = info.inner_glow_source;
        fx.bevel.style = info.bevel_style;
        fx.bevel.technique = info.bevel_technique;
        fx.bevel.direction_up = info.bevel_direction_up;
        fx.bevel.soften = info.bevel_soften;
        fx.bevel.altitude = info.bevel_altitude;
        fx.bevel.use_global_light = info.bevel_use_global_light;
        fx.bevel.gloss_contour = info.bevel_gloss_contour;
        fx.bevel.antialias = info.bevel_antialias;
        fx.bevel.highlight_blend = info.bevel_highlight_blend;
        fx.bevel.shadow_blend = info.bevel_shadow_blend;
        fx.bevel.contour_on = info.bevel_contour_on;
        fx.bevel.contour_preset = info.bevel_contour_preset;
        fx.bevel.contour_range = info.bevel_contour_range;
        fx.bevel.texture_on = info.bevel_texture_on;
        fx.bevel.texture_pattern = info.bevel_texture_pattern;
        fx.bevel.texture_scale = info.bevel_texture_scale;
        fx.bevel.texture_depth = info.bevel_texture_depth;
        fx.bevel.texture_invert = info.bevel_texture_invert;
        fx.satin.on = info.satin_on;
        fx.satin.blend = info.satin_blend;
        fx.satin.color[0] = info.satin_r;
        fx.satin.color[1] = info.satin_g;
        fx.satin.color[2] = info.satin_b;
        fx.satin.opacity = info.satin_opacity;
        fx.satin.angle = info.satin_angle;
        fx.satin.distance = info.satin_distance;
        fx.satin.size = info.satin_size;
        fx.satin.contour = info.satin_contour;
        fx.satin.antialias = info.satin_antialias;
        fx.satin.invert = info.satin_invert;
        fx.color_overlay.blend = info.color_overlay_blend;
        fx.gradient_overlay.blend = info.gradient_overlay_blend;
        fx.gradient_overlay.style = info.gradient_overlay_style;
        fx.gradient_overlay.scale = info.gradient_overlay_scale;
        fx.gradient_overlay.reverse = info.gradient_overlay_reverse;
        fx.gradient_overlay.dither = info.gradient_overlay_dither;
        fx.gradient_overlay.align_layer = info.gradient_overlay_align_layer;
        fx.pattern_overlay.on = info.pattern_overlay_on;
        fx.pattern_overlay.blend = info.pattern_overlay_blend;
        fx.pattern_overlay.pattern_id = info.pattern_overlay_pattern_id;
        fx.pattern_overlay.scale = info.pattern_overlay_scale;
        fx.pattern_overlay.opacity = info.pattern_overlay_opacity;
        fx.pattern_overlay.angle = info.pattern_overlay_angle;
        fx.stroke.pattern_image = info.stroke_pattern_image;
        fx.stroke.pattern_angle = info.stroke_pattern_angle;
        fx.stroke.pattern_phase_x = info.stroke_pattern_phase_x;
        fx.stroke.pattern_phase_y = info.stroke_pattern_phase_y;
        fx.bevel.texture_image = info.bevel_texture_image;
        fx.bevel.texture_angle = info.bevel_texture_angle;
        fx.bevel.texture_phase_x = info.bevel_texture_phase_x;
        fx.bevel.texture_phase_y = info.bevel_texture_phase_y;
        fx.pattern_overlay.pattern_image = info.pattern_overlay_image;
        fx.pattern_overlay.phase_x = info.pattern_overlay_phase_x;
        fx.pattern_overlay.phase_y = info.pattern_overlay_phase_y;
        fx.drop_shadow.contour_points = contour_points(&info.drop_shadow_contour_points);
        fx.inner_shadow.contour_points = contour_points(&info.inner_shadow_contour_points);
        fx.outer_glow.contour_points = contour_points(&info.outer_glow_contour_points);
        fx.inner_glow.contour_points = contour_points(&info.inner_glow_contour_points);
        fx.bevel.gloss_contour_points = contour_points(&info.bevel_gloss_contour_points);
        fx.bevel.contour_points = contour_points(&info.bevel_contour_points);
        fx.satin.contour_points = contour_points(&info.satin_contour_points);
        fx.blending = BlendingOptions {
            channels: [info.blend_channel_r, info.blend_channel_g, info.blend_channel_b],
            knockout: info.knockout,
            blend_interior_as_group: info.blend_interior_as_group,
            blend_clipped_as_group: info.blend_clipped_as_group,
            transparency_shapes_layer: info.transparency_shapes_layer,
            layer_mask_hides_effects: info.layer_mask_hides_effects,
            blend_if_channel: info.blend_if_channel,
            blend_if_this: [
                info.blend_if_this_0,
                info.blend_if_this_1,
                info.blend_if_this_2,
                info.blend_if_this_3,
            ],
            blend_if_under: [
                info.blend_if_under_0,
                info.blend_if_under_1,
                info.blend_if_under_2,
                info.blend_if_under_3,
            ],
        };
        fx.sanitized()
    }
}

/// An fx panel edit in progress: its layer, and the document as it began (its pixels held aside
/// on the canvas meanwhile).
pub(crate) struct FxEdit {
    pub(crate) layer: LayerId,
    pub(crate) before: Document,
}

impl State {
    /// Ends an fx edit still open, keeping it as one undo step if it changed anything.
    pub(crate) fn settle_fx(&mut self) {
        let Some(edit) = self.fx_edit.take() else { return };
        if let Some(canvas) = self.canvas.as_mut() {
            if self.doc != edit.before {
                canvas.name_next_step(crate::message!("layer effects"));
                canvas.release_layer(true, Some(edit.before));
            } else {
                canvas.release_layer(false, None);
            }
        }
    }
}

#[uniffi::export]
impl CanvasSession {
    /// Layer `id`'s effects as the fx panel shows them; none for a group, a mask or a filter
    /// layer, which have no effects of their own. A text layer's stroke, drop shadow and outer
    /// glow come from its text's own effects, so both panels show the same settings.
    pub fn layer_fx(&self, id: u64) -> Option<LayerFxInfo> {
        let st = self.shared.lock();
        let layer = st.doc.layer(LayerId(id))?;
        if layer.kind != LayerKind::Paint || layer.filter.is_some() {
            return None;
        }
        let mut fx = layer.fx.clone().unwrap_or_default();
        if let Some(text) = &layer.text {
            fx.from_text_effects(&text.effects);
        }
        // an old file's shadow may carry only its offset: the panel is shown the angle and
        // distance it implies, every number in range
        let mut info = LayerFxInfo::from(&fx.sanitized());
        // a custom pattern's name as the document keeps it, for the panel to show
        let name_of = |id: &str| {
            st.doc.fx_pattern(id).map(|p| p.name.clone()).unwrap_or_default()
        };
        info.stroke_pattern_image_name = name_of(&info.stroke_pattern_image);
        info.bevel_texture_image_name = name_of(&info.bevel_texture_image);
        info.pattern_overlay_image_name = name_of(&info.pattern_overlay_image);
        Some(info)
    }

    /// Sets layer `id`'s effects from the fx panel, shown at once; `done` ends the edit (one
    /// undo step for the whole drag, as a slider's). A text layer's stroke, drop shadow and
    /// outer glow are written into every stretch of its text, and its letters drawn again.
    /// False for a layer with no effects of its own, or a locked one.
    pub fn set_layer_fx(&self, id: u64, info: LayerFxInfo, done: bool) -> bool {
        let mut guard = self.shared.lock();
        let st = &mut *guard;
        st.finish_stroke();
        if st.fx_edit.as_ref().is_none_or(|e| e.layer != LayerId(id)) {
            st.settle();
        }
        let layer_id = LayerId(id);
        let Some(layer) = st.doc.layer(layer_id) else { return false };
        if layer.kind != LayerKind::Paint || layer.filter.is_some() || st.doc.is_locked(layer_id) {
            return false;
        }
        if st.fx_edit.is_none() {
            let before = st.doc.clone();
            if let Some(canvas) = st.canvas.as_mut() {
                canvas.hold_layer(layer_id);
            }
            st.fx_edit = Some(FxEdit { layer: layer_id, before });
        }
        let fx = LayerFx::from(info);
        if let Some(mut text) = st.doc.layer(layer_id).and_then(|l| l.text.clone()) {
            let mut runs = text.runs();
            for run in &mut runs {
                fx.into_text_effects(&mut run.effects);
            }
            text.set_runs(runs);
            // set_runs syncs the top-level look from the first stretch; with one look throughout
            // it keeps no runs, so write the effects there too
            fx.into_text_effects(&mut text.effects);
            st.doc.set_text(layer_id, text);
        }
        st.doc.set_layer_fx(layer_id, Some(fx.clone()));
        // a text layer's letters drawn again with the effects, over the whole canvas (the
        // effects reach past where the letters were drawn before)
        if let Some(text) = st.doc.layer(layer_id).and_then(|l| l.text.as_ref()) {
            let info = TextInfo::from(text);
            let region = IRect::from_size(st.doc.width(), st.doc.height());
            let pixels = crate::text_draw::draw_text_within(&info, Some(&fx), region);
            if let Some(canvas) = st.canvas.as_mut() {
                canvas.put_layer_region(layer_id, 0, 0, region.width(), region.height(), pixels);
            }
            if st.text_edit.as_ref().is_some_and(|e| e.layer == layer_id) {
                st.text_drawn = Some(region);
            }
        }
        // shown at once, as a layer setting dragged is: the whole canvas composites again
        // next frame, around the caches as they are with this layer live among them, so the
        // panel's preview follows every change and closing it needs no move of the canvas
        // to refresh (without this the composite kept the picture from before the edit:
        // the effects seemed to do nothing until something else made it again)
        if let Some(canvas) = st.canvas.as_mut() {
            canvas.settings_dragged(Some(layer_id));
        }
        if done {
            st.settle_fx();
        }
        st.revision += 1;
        self.shared.frame(st);
        true
    }

    /// Brings a picture in as a custom pattern for the layer effects, kept with the
    /// document (saved beside the artwork, shared by every layer that uses it): its id for
    /// the panel to put in an effect, or none if it is no picture, or the document already
    /// holds as many patterns as it keeps. A picture past a pattern's size is halved to
    /// fit. The picture's pixels are straight RGBA, as a brought-in picture's are.
    pub fn import_fx_pattern(&self, image: crate::layers::ThumbnailImage, name: String) -> Option<String> {
        let (mut width, mut height, mut rgba) = (image.width, image.height, image.rgba);
        if width == 0 || height == 0 || rgba.len() != width as usize * height as usize * 4 {
            return None;
        }
        // halved (averaged) until it is a pattern's size, so a photograph can be a tile
        while width > procraft_engine::document::MOST_FX_PATTERN_SIDE
            || height > procraft_engine::document::MOST_FX_PATTERN_SIDE
            || u64::from(width) * u64::from(height)
                > procraft_engine::document::MOST_FX_PATTERN_PIXELS
        {
            let (w, h) = (width.div_ceil(2), height.div_ceil(2));
            let mut small = vec![0u8; w as usize * h as usize * 4];
            for y in 0..h {
                for x in 0..w {
                    let mut sum = [0u32; 4];
                    let mut count = 0u32;
                    for dy in 0..2 {
                        for dx in 0..2 {
                            let (sx, sy) = (x * 2 + dx, y * 2 + dy);
                            if sx < width && sy < height {
                                let i = (sy as usize * width as usize + sx as usize) * 4;
                                for k in 0..4 {
                                    sum[k] += u32::from(rgba[i + k]);
                                }
                                count += 1;
                            }
                        }
                    }
                    let i = (y as usize * w as usize + x as usize) * 4;
                    for k in 0..4 {
                        small[i + k] = (sum[k] / count.max(1)) as u8;
                    }
                }
            }
            (width, height, rgba) = (w, h, small);
        }
        // straight to premultiplied, as the document keeps a pattern's pixels
        for px in rgba.as_chunks_mut::<4>().0 {
            let a = u32::from(px[3]);
            for c in &mut px[..3] {
                *c = ((u32::from(*c) * a + 127) / 255) as u8;
            }
        }
        let pattern = FxPattern::new(&name, width, height, rgba)?;
        let mut guard = self.shared.lock();
        let st = &mut *guard;
        let id = st.doc.keep_fx_pattern(pattern)?;
        // a layer whose effects name it (kept from a file that lacked the picture) draws
        // with it now
        if let Some(canvas) = st.canvas.as_mut() {
            canvas.invalidate();
        }
        st.revision += 1;
        self.shared.frame(st);
        Some(id)
    }

    /// Gives up the fx edit in progress on layer `id`: the layer goes back to how it was when
    /// the panel opened, no undo step made.
    pub fn cancel_layer_fx(&self, id: u64) -> bool {
        let mut guard = self.shared.lock();
        let st = &mut *guard;
        if st.fx_edit.as_ref().is_none_or(|e| e.layer != LayerId(id)) {
            return false;
        }
        let edit = st.fx_edit.take().unwrap();
        let edited = std::mem::replace(&mut st.doc, edit.before);
        st.doc.keep_ids_from(&edited);
        if let Some(canvas) = st.canvas.as_mut() {
            canvas.release_layer(false, None);
        }
        st.revision += 1;
        self.shared.frame(st);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bevel's Highlight and Shadow opacities are two settings, not one shared
    /// "blending options" opacity: each keeps its own value through the panel record.
    #[test]
    fn bevel_highlight_and_shadow_opacities_stay_separate() {
        let mut info = default_layer_fx();
        info.bevel_highlight_opacity = 0.5;
        info.bevel_shadow_opacity = 0.25;
        let fx = LayerFx::from(info).sanitized();
        assert_eq!(fx.bevel.highlight_opacity, 0.5);
        assert_eq!(fx.bevel.shadow_opacity, 0.25);
        let back = LayerFxInfo::from(&fx);
        assert_eq!(back.bevel_highlight_opacity, 0.5);
        assert_eq!(back.bevel_shadow_opacity, 0.25);
    }

    /// The advanced blending options ride the panel record flattened, every field its
    /// own, and a fresh panel starts at their defaults.
    #[test]
    fn blending_options_round_trip_through_the_panel_record() {
        let fresh = default_layer_fx();
        assert!(fresh.blend_channel_r && fresh.blend_channel_g && fresh.blend_channel_b);
        assert_eq!(fresh.knockout, 0);
        assert!(fresh.blend_interior_as_group && fresh.blend_clipped_as_group);
        assert!(fresh.transparency_shapes_layer && !fresh.layer_mask_hides_effects);
        assert_eq!(fresh.blend_if_channel, 0);
        assert_eq!(
            [fresh.blend_if_this_0, fresh.blend_if_this_1, fresh.blend_if_this_2, fresh.blend_if_this_3],
            [0, 0, 255, 255]
        );
        assert_eq!(
            [
                fresh.blend_if_under_0,
                fresh.blend_if_under_1,
                fresh.blend_if_under_2,
                fresh.blend_if_under_3
            ],
            [0, 0, 255, 255]
        );

        let mut info = fresh;
        info.blend_channel_g = false;
        info.knockout = 2;
        info.blend_interior_as_group = false;
        info.blend_clipped_as_group = false;
        info.transparency_shapes_layer = false;
        info.layer_mask_hides_effects = true;
        info.blend_if_channel = 1;
        info.blend_if_this_0 = 10;
        info.blend_if_this_1 = 40;
        info.blend_if_this_2 = 200;
        info.blend_if_this_3 = 240;
        info.blend_if_under_0 = 5;
        info.blend_if_under_1 = 5;
        info.blend_if_under_2 = 128;
        info.blend_if_under_3 = 255;
        let fx = LayerFx::from(info.clone());
        assert_eq!(fx.blending.channels, [true, false, true]);
        assert_eq!(fx.blending.knockout, 2);
        assert!(!fx.blending.blend_interior_as_group && !fx.blending.blend_clipped_as_group);
        assert!(!fx.blending.transparency_shapes_layer && fx.blending.layer_mask_hides_effects);
        assert_eq!(fx.blending.blend_if_channel, 1);
        assert_eq!(fx.blending.blend_if_this, [10, 40, 200, 240]);
        assert_eq!(fx.blending.blend_if_under, [5, 5, 128, 255]);
        assert!(fx.any_on(), "blending options alone count as on");
        assert_eq!(LayerFxInfo::from(&fx), info, "and back as they were");

        // out-of-range panel values are brought in on the way through
        let mut info = default_layer_fx();
        info.knockout = 9;
        info.blend_if_channel = 9;
        info.blend_if_this_0 = 10;
        info.blend_if_this_1 = 5;
        info.blend_if_this_2 = 200;
        info.blend_if_this_3 = 100;
        let fx = LayerFx::from(info);
        assert_eq!(fx.blending.knockout, 2);
        assert_eq!(fx.blending.blend_if_channel, 3);
        assert_eq!(fx.blending.blend_if_this, [10, 10, 200, 200]);
    }

    #[test]
    fn fx_info_round_trips() {
        let mut fx = LayerFx::default();
        fx.stroke.on = true;
        fx.stroke.size = 7.0;
        fx.inner_shadow.on = true;
        fx.inner_shadow.angle = 200.0;
        fx.inner_shadow.distance = 3.0;
        fx.fill_opacity = 0.4;
        fx.satin.on = true;
        fx.pattern_overlay.on = true;
        fx.bevel.texture_on = true;
        fx.stroke.pattern_image = "pat-abc".into();
        fx.stroke.pattern_angle = 30.0;
        fx.stroke.pattern_phase_x = 4.0;
        fx.pattern_overlay.pattern_image = "pat-abc".into();
        fx.pattern_overlay.phase_y = -2.0;
        fx.drop_shadow.contour_points = vec![
            ContourPoint { x: 0.0, y: 0.0 },
            ContourPoint { x: 0.5, y: 1.0 },
            ContourPoint { x: 1.0, y: 0.25 },
        ];
        fx.bevel.on = true;
        fx.bevel.angle = 45.0;
        fx.gradient_overlay.color_b = [0.0, 1.0, 0.0];
        let fx = fx.sanitized();
        let back = LayerFx::from(LayerFxInfo::from(&fx));
        assert_eq!(back, fx);
    }

    /// The panel's change shows in the very next composite, the canvas not moved, and
    /// hiding the layer and showing it again keeps its paint and its effects: a change
    /// that only set the document left the old composite standing (the effects seemed
    /// to do nothing), and the recomposite a hide/show forced then drew the layer
    /// through an effects pass that failed on the device, so it vanished.
    #[test]
    fn fx_shows_at_once_and_survives_hiding_and_showing() {
        use crate::tests::{pixel, session};
        let Some(s) = session(64, 64) else { return };
        let layer = s.layers()[0].id;
        {
            let mut guard = s.shared.lock();
            let st = &mut *guard;
            let red: Vec<u8> = [255, 0, 0, 255].repeat(64 * 64);
            st.canvas.as_mut().unwrap().put_layer(LayerId(layer), red);
        }
        assert_eq!(pixel(&s, 32, 32), [255, 0, 0, 255], "the paint as it was");
        let mut info = s.layer_fx(layer).unwrap();
        info.color_overlay_on = true;
        info.color_overlay_r = 0.0;
        info.color_overlay_g = 1.0;
        info.color_overlay_b = 0.0;
        info.color_overlay_opacity = 1.0;
        assert!(s.set_layer_fx(layer, info, false));
        let shown = pixel(&s, 32, 32);
        assert!(shown[1] > 200 && shown[0] < 60 && shown[3] == 255, "green at once: {shown:?}");
        assert!(s.set_layer_visible(layer, false));
        let hidden = pixel(&s, 32, 32);
        assert!(hidden[1] < 60, "hidden whole: {hidden:?}");
        assert!(s.set_layer_visible(layer, true));
        let back = pixel(&s, 32, 32);
        assert!(back[1] > 200 && back[0] < 60 && back[3] == 255, "paint and effect back: {back:?}");
    }
}
