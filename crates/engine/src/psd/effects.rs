//! A layer's Photoshop styles (the `lfx2`/`lmfx` block): its descriptor read into the layer
//! effects the fx panel keeps, detailed settings and all (blend modes, spread/choke, contours
//! by name, the bevel's style/technique/altitude and its contour and texture sub-items, satin,
//! pattern overlay, the gradient's style and kin). A contour's own curve points and a
//! pattern's picture (named by the id the patterns block keeps it under, matched to the
//! picture there by the reader) are read whole where the file carries them; where it
//! doesn't, the contour's preset name and the pattern's nearest built-in likeness stand.
//! What has no likeness here is left out rather than failing the lot: gradient stops past
//! the first and last, and keys this reader doesn't know. The newer multi-effect lists
//! (`dropShadowMulti` and kin) bring their first effect of each kind.

use super::Reader;
use super::descriptor::{Desc, Item, descriptor};
use crate::fx::{ContourPoint, LayerFx, sanitized_contour_points};

/// The effects an `lfx2` block describes; none if it doesn't read or describes none.
pub(super) fn layer_effects(data: &[u8]) -> Option<LayerFx> {
    let mut r = Reader::new(data);
    let _version = r.u32()?;
    let _descriptor_version = r.u32()?;
    let root = descriptor(&mut r, 0)?;
    let mut fx = LayerFx::default();
    let mut any = false;
    // one effect of a kind: its own descriptor, or the first of its multi list
    let effect = |single: &[u8], multi: &[u8]| -> Option<&Desc<'_>> {
        if let Some(items) = root.list(multi) {
            return items.iter().find_map(|item| match item {
                Item::Desc(d) => Some(d),
                _ => None,
            });
        }
        root.desc(single)
    };
    let percent = |d: &Desc<'_>, key: &[u8]| d.number(key).map(|v| (v / 100.0) as f32);
    let px = |d: &Desc<'_>, key: &[u8]| d.number(key).map(|v| v as f32);
    // the global light's angle, where a file states it at the root; else the first effect that
    // uses the global light states it by its own angle (below)
    if let Some(v) = px(&root, b"gblA") {
        fx.global_light_angle = v;
    }
    let shadow = |d: &Desc<'_>, out: &mut crate::fx::ShadowFx, global: &mut f32| {
        out.on = d.flag(b"enab").unwrap_or(false);
        if let Some(v) = percent(d, b"Opct") {
            out.opacity = v;
        }
        if let Some(c) = d.color(b"Clr ") {
            out.color = c;
        }
        if let Some(v) = px(d, b"blur") {
            out.blur = v;
        }
        if let Some(m) = blend_mode(d, b"Md  ") {
            out.blend = m;
        }
        out.use_global_light = d.flag(b"uglg").unwrap_or(false);
        // the light's angle and the shadow's distance: the shadow falls opposite the light
        out.angle = px(d, b"lagl").or_else(|| px(d, b"Angl")).unwrap_or(120.0);
        out.distance = px(d, b"Dstn").unwrap_or(0.0);
        if out.use_global_light {
            *global = out.angle;
        }
        let angle = out.angle.to_radians();
        out.dx = -out.distance * angle.cos();
        out.dy = out.distance * angle.sin();
        if let Some(v) = percent(d, b"Ckmt") {
            out.spread = v;
        }
        if let Some(v) = percent(d, b"Nose") {
            out.noise = v;
        }
        if let Some(v) = contour(d, b"TrnS") {
            out.contour = v;
        }
        out.contour_points = contour_points(d, b"TrnS");
        out.antialias = d.flag(b"AntA").unwrap_or(false);
    };
    let glow = |d: &Desc<'_>, out: &mut crate::fx::GlowFx| {
        out.on = d.flag(b"enab").unwrap_or(false);
        if let Some(v) = percent(d, b"Opct") {
            out.opacity = v;
        }
        if let Some(m) = blend_mode(d, b"Md  ") {
            out.blend = m;
        }
        match (d.color(b"Clr "), gradient_ends(d)) {
            (Some(c), _) => out.color = c,
            (None, Some((a, b))) => {
                out.fill_type = 1;
                out.color = a;
                out.color_b = b;
            }
            (None, None) => {}
        }
        if let Some(v) = px(d, b"blur") {
            out.radius = v;
        }
        if let Some(v) = percent(d, b"Ckmt").or_else(|| percent(d, b"ChokeMatte")) {
            out.choke = v;
        }
        if let Some(v) = percent(d, b"Nose") {
            out.noise = v;
        }
        if let Some(v) = contour(d, b"TrnS") {
            out.contour = v;
        }
        out.contour_points = contour_points(d, b"TrnS");
        out.antialias = d.flag(b"AntA").unwrap_or(false);
        if let Some(v) = d.enum_value(b"GlwT") {
            // SfBL softer, PrBL precise (other spellings matched loosely)
            out.technique = u8::from(v == b"PrBL" || v.windows(2).any(|w| w == b"Pr"));
        }
        if let Some(v) = percent(d, b"Inpr") {
            out.range = v;
        }
        if let Some(v) = percent(d, b"Jtr ").or_else(|| percent(d, b"ShdN")) {
            out.jitter = v;
        }
        // an inner glow's source: edge or centre, under whichever key the writer used
        for key in [&b"glwS"[..], b"Srce", b"IgSr"] {
            if let Some(v) = d.enum_value(key) {
                out.source = u8::from(v.windows(3).any(|w| w == b"Ctr" || w == b"Cen"));
            }
        }
    };
    if let Some(d) = effect(b"DrSh", b"dropShadowMulti") {
        any = true;
        shadow(d, &mut fx.drop_shadow, &mut fx.global_light_angle);
    }
    if let Some(d) = effect(b"IrSh", b"innerShadowMulti") {
        any = true;
        shadow(d, &mut fx.inner_shadow, &mut fx.global_light_angle);
    }
    if let Some(d) = root.desc(b"OrGl") {
        any = true;
        glow(d, &mut fx.outer_glow);
    }
    if let Some(d) = root.desc(b"IrGl") {
        any = true;
        glow(d, &mut fx.inner_glow);
    }
    if let Some(d) = effect(b"FrFX", b"frameFXMulti") {
        any = true;
        fx.stroke.on = d.flag(b"enab").unwrap_or(false);
        if let Some(v) = px(d, b"Sz  ") {
            fx.stroke.size = v;
        }
        if let Some(v) = percent(d, b"Opct") {
            fx.stroke.opacity = v;
        }
        if let Some(m) = blend_mode(d, b"Md  ") {
            fx.stroke.blend = m;
        }
        if let Some(v) = d.enum_value(b"Styl") {
            fx.stroke.position = match v {
                b"InsF" => 1,
                b"CtrF" => 2,
                _ => 0,
            };
        }
        if let Some(c) = d.color(b"Clr ") {
            fx.stroke.color = c;
        }
        if let Some((a, b)) = gradient_ends(d) {
            fx.stroke.gradient_a = a;
            fx.stroke.gradient_b = b;
            fx.stroke.color = a;
        }
        if let Some(v) = px(d, b"Angl") {
            fx.stroke.gradient_angle = v;
        }
        if let Some(v) = percent(d, b"Scle") {
            fx.stroke.gradient_scale = v;
        }
        fx.stroke.gradient_reverse = d.flag(b"Rvrs").unwrap_or(false);
        if let Some(id) = pattern_id(d) {
            fx.stroke.pattern_id = id;
        }
        fx.stroke.pattern_image = pattern_ref(d);
        (fx.stroke.pattern_phase_x, fx.stroke.pattern_phase_y) = pattern_phase(d);
        if let Some(v) = percent(d, b"Scl ").or_else(|| d.desc(b"Ptrn").and_then(|p| percent(p, b"Scl "))) {
            fx.stroke.pattern_scale = v;
        }
        if let Some(v) = d.enum_value(b"PntT") {
            fx.stroke.fill_type = match v {
                b"GrFl" => 1,
                b"Ptrn" => 2,
                _ => 0,
            };
        } else if gradient_ends(d).is_some() && d.color(b"Clr ").is_none() {
            fx.stroke.fill_type = 1;
        }
    }
    if let Some(d) = effect(b"SoFi", b"solidFillMulti") {
        any = true;
        fx.color_overlay.on = d.flag(b"enab").unwrap_or(false);
        if let Some(v) = percent(d, b"Opct") {
            fx.color_overlay.opacity = v;
        }
        if let Some(c) = d.color(b"Clr ") {
            fx.color_overlay.color = c;
        }
        if let Some(m) = blend_mode(d, b"Md  ") {
            fx.color_overlay.blend = m;
        }
    }
    if let Some(d) = effect(b"GrFl", b"gradientFillMulti") {
        any = true;
        fx.gradient_overlay.on = d.flag(b"enab").unwrap_or(false);
        if let Some(v) = percent(d, b"Opct") {
            fx.gradient_overlay.opacity = v;
        }
        if let Some(v) = px(d, b"Angl") {
            fx.gradient_overlay.angle = v;
        }
        if let Some(m) = blend_mode(d, b"Md  ") {
            fx.gradient_overlay.blend = m;
        }
        if let Some(v) = d.enum_value(b"Type") {
            fx.gradient_overlay.style = match v {
                b"Rdl " => 1,
                b"Angl" => 2,
                b"Rflc" => 3,
                b"Dmnd" => 4,
                _ => 0,
            };
        }
        if let Some(v) = percent(d, b"Scle") {
            fx.gradient_overlay.scale = v;
        }
        fx.gradient_overlay.reverse = d.flag(b"Rvrs").unwrap_or(false);
        fx.gradient_overlay.dither = d.flag(b"Dthr").unwrap_or(true);
        fx.gradient_overlay.align_layer = d.flag(b"Algn").unwrap_or(true);
        if let Some((a, b)) = gradient_ends(d) {
            fx.gradient_overlay.color_a = a;
            fx.gradient_overlay.color_b = b;
        }
    }
    if let Some(d) = effect(b"patternFill", b"patternFillMulti").or_else(|| root.desc(b"PaFi")) {
        any = true;
        fx.pattern_overlay.on = d.flag(b"enab").unwrap_or(false);
        if let Some(v) = percent(d, b"Opct") {
            fx.pattern_overlay.opacity = v;
        }
        if let Some(m) = blend_mode(d, b"Md  ") {
            fx.pattern_overlay.blend = m;
        }
        if let Some(id) = pattern_id(d) {
            fx.pattern_overlay.pattern_id = id;
        }
        fx.pattern_overlay.pattern_image = pattern_ref(d);
        (fx.pattern_overlay.phase_x, fx.pattern_overlay.phase_y) = pattern_phase(d);
        if let Some(v) = percent(d, b"Scl ").or_else(|| d.desc(b"Ptrn").and_then(|p| percent(p, b"Scl "))) {
            fx.pattern_overlay.scale = v;
        }
        if let Some(v) = px(d, b"Angl") {
            fx.pattern_overlay.angle = v;
        }
    }
    if let Some(d) = effect(b"ChFX", b"chromeFXMulti") {
        any = true;
        let satin = &mut fx.satin;
        satin.on = d.flag(b"enab").unwrap_or(false);
        if let Some(v) = percent(d, b"Opct") {
            satin.opacity = v;
        }
        if let Some(c) = d.color(b"Clr ") {
            satin.color = c;
        }
        if let Some(m) = blend_mode(d, b"Md  ") {
            satin.blend = m;
        }
        if let Some(v) = px(d, b"lagl").or_else(|| px(d, b"Angl")) {
            satin.angle = v;
        }
        if let Some(v) = px(d, b"Dstn") {
            satin.distance = v;
        }
        if let Some(v) = px(d, b"blur") {
            satin.size = v;
        }
        if let Some(v) = contour(d, b"TrnS").or_else(|| contour(d, b"MpgS")) {
            satin.contour = v;
        }
        satin.contour_points = contour_points(d, b"TrnS");
        if satin.contour_points.is_empty() {
            satin.contour_points = contour_points(d, b"MpgS");
        }
        satin.antialias = d.flag(b"AntA").unwrap_or(false);
        satin.invert = d.flag(b"Invr").unwrap_or(false);
    }
    if let Some(d) = root.desc(b"ebbl") {
        any = true;
        let bv = &mut fx.bevel;
        bv.on = d.flag(b"enab").unwrap_or(false);
        if let Some(v) = px(d, b"blur") {
            bv.size = v;
        }
        if let Some(v) = percent(d, b"srgR") {
            bv.depth = v;
        }
        if let Some(v) = px(d, b"lagl").or_else(|| px(d, b"Angl")) {
            bv.angle = v;
        }
        bv.use_global_light = d.flag(b"uglg").unwrap_or(false);
        if let Some(c) = d.color(b"hglC") {
            bv.highlight_color = c;
        }
        if let Some(v) = percent(d, b"hglO") {
            bv.highlight_opacity = v;
        }
        if let Some(c) = d.color(b"sdwC") {
            bv.shadow_color = c;
        }
        if let Some(v) = percent(d, b"sdwO") {
            bv.shadow_opacity = v;
        }
        if let Some(v) = d.enum_value(b"bvlS") {
            bv.style = match v {
                b"OtrB" => 0,
                b"Embs" => 2,
                b"PlEb" => 3,
                b"StEb" => 4,
                _ => 1,
            };
        }
        if let Some(v) = d.enum_value(b"bvlT") {
            // SfBL smooth; the chisel techniques under their spellings, hard before soft
            bv.technique = if v == b"SfBL" {
                0
            } else if v.windows(1).any(|w| w == b"H") {
                1
            } else {
                2
            };
        }
        if let Some(v) = d.enum_value(b"bvlD") {
            bv.direction_up = !v.windows(3).any(|w| w == b"Dwn" || w == b"Out");
        }
        if let Some(v) = px(d, b"Sftn").or_else(|| px(d, b"Soften")) {
            bv.soften = v;
        }
        if let Some(v) = px(d, b"Lald") {
            bv.altitude = v;
        }
        if let Some(v) = contour(d, b"TrnS") {
            bv.gloss_contour = v;
        }
        bv.gloss_contour_points = contour_points(d, b"TrnS");
        bv.antialias = d.flag(b"AntA").unwrap_or(false);
        if let Some(m) = blend_mode(d, b"hglM") {
            bv.highlight_blend = m;
        }
        if let Some(m) = blend_mode(d, b"sdwM") {
            bv.shadow_blend = m;
        }
        // the contour sub-item
        bv.contour_on = d
            .flag(b"useShape")
            .unwrap_or_else(|| contour(d, b"ShpC").or_else(|| contour(d, b"MpgS")).is_some());
        if let Some(v) = contour(d, b"ShpC").or_else(|| contour(d, b"MpgS")) {
            bv.contour_preset = v;
        }
        bv.contour_points = contour_points(d, b"ShpC");
        if bv.contour_points.is_empty() {
            bv.contour_points = contour_points(d, b"MpgS");
        }
        if let Some(v) = percent(d, b"Inpr") {
            bv.contour_range = v;
        }
        // the texture sub-item
        bv.texture_on = d.flag(b"useTexture").unwrap_or(false);
        if let Some(id) = pattern_id(d) {
            bv.texture_pattern = id;
        }
        bv.texture_image = pattern_ref(d);
        (bv.texture_phase_x, bv.texture_phase_y) = pattern_phase(d);
        if let Some(v) = percent(d, b"Scl ").or_else(|| d.desc(b"Ptrn").and_then(|p| percent(p, b"Scl "))) {
            bv.texture_scale = v;
        }
        if let Some(v) = percent(d, b"TxtD").or_else(|| percent(d, b"textureDepth")) {
            bv.texture_depth = v;
        }
        bv.texture_invert = d.flag(b"InvT").unwrap_or(false);
        if bv.use_global_light {
            let angle = bv.angle;
            fx.global_light_angle = angle;
        }
    }
    if !any {
        return None;
    }
    // the master switch off: nothing drawn, the settings kept for switching back on
    if root.flag(b"masterFXSwitch") == Some(false) {
        fx.stroke.on = false;
        fx.drop_shadow.on = false;
        fx.inner_shadow.on = false;
        fx.outer_glow.on = false;
        fx.inner_glow.on = false;
        fx.bevel.on = false;
        fx.satin.on = false;
        fx.color_overlay.on = false;
        fx.gradient_overlay.on = false;
        fx.pattern_overlay.on = false;
    }
    Some(fx.sanitized())
}

/// A blend mode descriptor value (`Md  ` and kin) as a `BlendMode::id`; none for a mode with
/// no likeness here (dissolve and kin read as the effect's default instead).
fn blend_mode(d: &Desc<'_>, key: &[u8]) -> Option<u32> {
    Some(match d.enum_value(key)? {
        b"Nrml" => 0,
        b"Mltp" => 1,
        b"Drkn" => 2,
        b"CBrn" => 3,
        b"LBrn" => 4,
        b"DkCl" => 5,
        b"Lgtn" => 6,
        b"Scrn" => 7,
        b"CDdg" => 8,
        b"LDDg" => 9,
        b"LtCl" => 10,
        b"Ovrl" => 11,
        b"SftL" => 12,
        b"HrdL" => 13,
        b"VvdL" => 14,
        b"LnLt" => 15,
        b"PnLt" => 16,
        b"HrdM" => 17,
        b"Dfrn" => 18,
        b"Xclu" => 19,
        b"Sbtr" => 20,
        b"Dvde" => 21,
        b"Hue " => 22,
        b"Strt" => 23,
        b"Clr " => 24,
        b"Lmns" => 25,
        _ => return None,
    })
}

/// A contour descriptor's preset by its name (`Nm  `), as the fx contour numbers; none where
/// the name is missing or unknown (its own curve points are read beside it).
fn contour(d: &Desc<'_>, key: &[u8]) -> Option<u8> {
    let name = d.desc(key)?.text(b"Nm  ")?.to_ascii_lowercase();
    Some(if name.contains("double") {
        4
    } else if name.contains("ring") {
        3
    } else if name.contains("rolling") {
        5
    } else if name.contains("cone") && (name.contains("invert") || name.contains("reverse")) {
        2
    } else if name.contains("cone") {
        1
    } else if name.contains("linear") {
        0
    } else {
        return None;
    })
}

/// A contour descriptor's own curve points (its `Crv ` list, each point's `Hrzn` and
/// `Vrtc`), as our 0..1 points. Photoshop writes them on a 0..255 scale, some writers on
/// 0..100 or 0..1: the scale is taken from the points themselves (a curve reaching past
/// 100 is on the 255 scale, one past 1 on the 100 scale), which reads a 255-scale curve
/// that never reaches 100 as a percent one — the nearest this format lets us tell, the
/// descriptor's units being dropped as its numbers are read. Empty where the descriptor
/// holds no usable curve (the preset by name then stands).
fn contour_points(d: &Desc<'_>, key: &[u8]) -> Vec<ContourPoint> {
    let Some(contour) = d.desc(key) else {
        return Vec::new();
    };
    let Some(points) = contour
        .desc(b"Crv ")
        .and_then(|curve| curve.list(b"Crv "))
        .or_else(|| contour.list(b"Crv "))
    else {
        return Vec::new();
    };
    let raw: Vec<(f64, f64)> = points
        .iter()
        .filter_map(|item| {
            let Item::Desc(point) = item else { return None };
            Some((point.number(b"Hrzn")?, point.number(b"Vrtc")?))
        })
        .collect();
    let furthest = raw.iter().fold(0.0f64, |m, &(x, y)| m.max(x.abs()).max(y.abs()));
    let scale = if furthest > 100.0 {
        255.0
    } else if furthest > 1.0 {
        100.0
    } else {
        1.0
    };
    let points: Vec<ContourPoint> = raw
        .iter()
        .map(|&(x, y)| ContourPoint { x: (x / scale) as f32, y: (y / scale) as f32 })
        .collect();
    sanitized_contour_points(&points)
}

/// The id a pattern descriptor names its picture by (`Ptrn`'s `Idnt`, the id the patterns
/// block keeps it under), empty where it names none: the reader matches the picture to it,
/// and where no picture can be read the name's built-in likeness stands instead.
fn pattern_ref(d: &Desc<'_>) -> String {
    let Some(pattern) = d.desc(b"Ptrn") else {
        return String::new();
    };
    if let Some(id) = pattern.text(b"Idnt").map(str::trim).filter(|id| !id.is_empty()) {
        return id.chars().take(512).collect();
    }
    // no id: its name, marked as one for the reader to match the patterns block by (the
    // mark is in the plain characters an effect's pattern id keeps, and the reader clears
    // the reference where no picture answers to it)
    pattern
        .text(b"Nm  ")
        .map(|name| format!("psd-name-{}", name.trim()))
        .unwrap_or_default()
}

/// An effect's pattern phase shift in canvas pixels (its `phase` point), 0 where it
/// carries none.
fn pattern_phase(d: &Desc<'_>) -> (f32, f32) {
    let Some(phase) = d.desc(b"phase") else {
        return (0.0, 0.0);
    };
    (
        phase.number(b"Hrzn").unwrap_or(0.0) as f32,
        phase.number(b"Vrtc").unwrap_or(0.0) as f32,
    )
}

/// A pattern descriptor's built-in likeness by its name: dots, stripes, cross lines, checker,
/// brick or noise; none where no pattern is named.
fn pattern_id(d: &Desc<'_>) -> Option<u8> {
    let name = d.desc(b"Ptrn")?.text(b"Nm  ")?.to_ascii_lowercase();
    Some(if name.contains("brick") {
        4
    } else if name.contains("check") {
        3
    } else if name.contains("cross") || name.contains("hatch") {
        2
    } else if name.contains("stripe") || name.contains("line") || name.contains("diagonal") {
        1
    } else if name.contains("noise") || name.contains("grain") || name.contains("sand") {
        5
    } else {
        0
    })
}

/// A gradient's first and last colour stops (by their places, 0..4096), if it has any.
fn gradient_ends(d: &Desc<'_>) -> Option<([f32; 3], [f32; 3])> {
    let grad = d.desc(b"Grad")?;
    let stops = grad.list(b"Clrs")?;
    let mut ends: Vec<(f64, [f32; 3])> = stops
        .iter()
        .filter_map(|item| match item {
            Item::Desc(stop) => Some((stop.number(b"Lctn").unwrap_or(0.0), stop.color(b"Clr ")?)),
            _ => None,
        })
        .collect();
    ends.sort_by(|a, b| a.0.total_cmp(&b.0));
    Some((ends.first()?.1, ends.last()?.1))
}
