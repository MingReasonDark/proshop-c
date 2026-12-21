//! A Photoshop adjustment layer read as a filter layer: curves, levels, brightness/contrast,
//! exposure, threshold and posterize as the Curves filter layer's curves, hue/saturation,
//! vibrance, black & white and gradient map as their like filter layers, invert as the Invert
//! filter layer. The filters are the bundled Infinite Plugins ones; with that plugin off the
//! layer shows nothing and its settings are kept, as any filter layer's are. Adjustments with
//! no likeness here (selective colour, channel mixer, colour balance, photo filter, colour
//! lookup) are left out rather than guessed at, and the import says which layers those were
//! (see `Record::degraded` in psd.rs); a mapped adjustment that keeps only part of its
//! settings (per-range hue/saturation, vibrance's saturation, black & white's channel
//! weights) says so the same way.

use crate::document::{FillKind, LayerFill, LayerFilter};

const PLUGIN: &str = "io.github.artcraftandroid.infinite-plugins";

fn be16(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*data.get(at)?, *data.get(at + 1)?]))
}

fn bei16(data: &[u8], at: usize) -> Option<i16> {
    be16(data, at).map(|v| v as i16)
}

/// A Curves filter layer keeping `curves` (composite, red, green, blue; each x, y points in
/// 0..1): a channel with no curve, or a straight one, keeps the straight line.
fn curves_layer(curves: [Vec<f32>; 4]) -> LayerFilter {
    let mut filter = LayerFilter::new(&format!("{PLUGIN}.curves"), []);
    for (n, points) in curves.into_iter().enumerate() {
        let points = if points.len() >= 4 { points } else { vec![0.0, 0.0, 1.0, 1.0] };
        filter.set_table(&format!("curves.{n}"), &points);
    }
    filter.set_table("curves.4", &[0.0, 0.0, 1.0, 1.0]);
    filter
}

/// The `curv` block: a flag byte (1: the curves are 256-byte lookup tables), version (1 or
/// 4), then a 4-byte bitmap (version 1: which channels have curves, bit 0 composite, bit n
/// channel n) or count (version 4: that many curves, composite first), then each curve's
/// point count and its points (output, input, 0..255). A descriptor some writers append
/// after is passed over. The bare settings-file layout (version, 2-byte count, curves) is
/// read too, as some writers write that instead.
pub(super) fn curves(data: &[u8]) -> Option<LayerFilter> {
    // (channel, curve) pairs: channel 0 composite, 1 red, 2 green, 3 blue
    let mut found: Vec<(usize, Vec<f32>)> = Vec::new();
    let read_curve = |data: &[u8], at: &mut usize| -> Option<Vec<f32>> {
        let points = usize::from(be16(data, *at)?).min(64);
        *at += 2;
        let mut curve = Vec::new();
        for _ in 0..points {
            let (y, x) = (be16(data, *at)?, be16(data, *at + 2)?);
            *at += 4;
            curve.push(f32::from(x.min(255)) / 255.0);
            curve.push(f32::from(y.min(255)) / 255.0);
        }
        Some(curve)
    };
    let version = be16(data, 1).unwrap_or(0);
    if data.len() >= 7 && (version == 1 || version == 4) && data[0] <= 1 {
        // the tagged-block layout
        if data[0] == 1 {
            // lookup tables: the bitmap says which channels, 256 bytes each in order
            let bitmap = u32::from_be_bytes(data.get(3..7)?.try_into().ok()?);
            let mut at = 7;
            for channel in 0..4 {
                if bitmap & (1 << channel) != 0 {
                    let table = data.get(at..at + 256)?;
                    at += 256;
                    let mut curve = Vec::new();
                    for t in [0usize, 32, 64, 96, 128, 160, 192, 224, 255] {
                        curve.push(t as f32 / 255.0);
                        curve.push(f32::from(table[t]) / 255.0);
                    }
                    found.push((channel, curve));
                }
            }
        } else if version == 4 {
            let count = u32::from_be_bytes(data.get(3..7)?.try_into().ok()?) as usize;
            let mut at = 7;
            for channel in 0..count.min(4) {
                found.push((channel, read_curve(data, &mut at)?));
            }
        } else {
            let bitmap = u32::from_be_bytes(data.get(3..7)?.try_into().ok()?);
            let mut at = 7;
            for channel in 0..17 {
                if bitmap & (1 << channel) != 0 {
                    let curve = read_curve(data, &mut at)?;
                    if channel < 4 {
                        found.push((channel, curve));
                    }
                }
            }
        }
    } else {
        // the settings-file layout
        let count = usize::from(be16(data, 2)?).min(4);
        if count == 0 {
            return None;
        }
        let mut at = 4;
        for channel in 0..count {
            found.push((channel, read_curve(data, &mut at)?));
        }
    }
    if found.is_empty() {
        return None;
    }
    let mut curves: [Vec<f32>; 4] = Default::default();
    for (channel, curve) in found {
        curves[channel] = curve;
    }
    Some(curves_layer(curves))
}

/// The `levl` block: version, then records of input black, input white, output black, output
/// white and gamma (times 100), composite first, then red, green, blue. Each becomes the curve
/// through its ends and gamma.
pub(super) fn levels(data: &[u8]) -> Option<LayerFilter> {
    let mut curves: [Vec<f32>; 4] = Default::default();
    for (n, curve) in curves.iter_mut().enumerate() {
        let at = 2 + n * 10;
        let (ib, iw, ob, ow, gamma) = (
            f32::from(be16(data, at)?.min(255)) / 255.0,
            f32::from(be16(data, at + 2)?.min(255)) / 255.0,
            f32::from(be16(data, at + 4)?.min(255)) / 255.0,
            f32::from(be16(data, at + 6)?.min(255)) / 255.0,
            (f32::from(be16(data, at + 8)?) / 100.0).clamp(0.1, 9.99),
        );
        if iw <= ib {
            if n == 0 {
                return None;
            }
            continue;
        }
        for t in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
            curve.push(ib + (iw - ib) * t);
            curve.push(ob + (ow - ob) * t.powf(1.0 / gamma));
        }
    }
    Some(curves_layer(curves))
}

/// The `brit` block: brightness (-150..150) and contrast, as the curve they lay over a pixel.
pub(super) fn brightness_contrast(data: &[u8]) -> Option<LayerFilter> {
    let brightness = f32::from(bei16(data, 0)?).clamp(-150.0, 150.0) / 255.0;
    let contrast = f32::from(bei16(data, 2)?).clamp(-100.0, 100.0) / 100.0;
    let mut curve = Vec::new();
    for t in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
        curve.push(t);
        curve.push(((t - 0.5) * (1.0 + contrast) + 0.5 + brightness).clamp(0.0, 1.0));
    }
    Some(curves_layer([curve, Vec::new(), Vec::new(), Vec::new()]))
}

/// The `blnc` block: nine shorts — shadows, midtones and highlights, each the
/// cyan/red, magenta/green and yellow/blue slider (-100..100) — then a preserve
/// luminosity flag. There is no colour-balance filter layer here, so each
/// channel comes in as the curve those three sliders lay over it (a slider
/// shifts its tonal range most and the ends least, as Photoshop's does); the
/// import notes it as approximate, and the curve stays editable.
pub(super) fn colour_balance(data: &[u8]) -> Option<LayerFilter> {
    let mut sliders = [[0.0f32; 3]; 3];
    for (range, set) in sliders.iter_mut().enumerate() {
        for (channel, v) in set.iter_mut().enumerate() {
            *v = f32::from(bei16(data, (range * 3 + channel) * 2)?).clamp(-100.0, 100.0) / 100.0;
        }
    }
    let mut curves: [Vec<f32>; 4] = Default::default();
    for channel in 0..3 {
        let mut curve = Vec::new();
        for i in 0..=8 {
            let x = i as f32 / 8.0;
            let weights = [(1.0 - x) * (1.0 - x), 1.0 - (2.0 * x - 1.0) * (2.0 * x - 1.0), x * x];
            let shift: f32 = (0..3).map(|r| sliders[r][channel] * weights[r]).sum::<f32>() * 0.25;
            curve.push(x);
            curve.push((x + shift).clamp(0.0, 1.0));
        }
        curves[channel + 1] = curve;
    }
    Some(curves_layer(curves))
}

/// The `phfl` descriptor: a filter colour (`Clr `), its density (`Dnst`,
/// percent) and preserve luminosity (`PrsL`). No photo-filter layer here, so
/// it comes in as per-channel curves laying that colour over the picture at
/// that density (each channel moved toward the colour's share, the ends held
/// where preserve luminosity is on); noted as approximate, still editable.
pub(super) fn photo_filter(data: &[u8]) -> Option<LayerFilter> {
    let desc = descriptor_of(data)?;
    let color = desc.color(b"Clr ")?;
    let density = (desc.number(b"Dnst").unwrap_or(25.0) as f32 / 100.0).clamp(0.0, 1.0);
    let preserve = desc.flag(b"PrsL").unwrap_or(true);
    let mean = (color[0] + color[1] + color[2]) / 3.0;
    let mut curves: [Vec<f32>; 4] = Default::default();
    for channel in 0..3 {
        let gain = if mean > 0.01 { color[channel] / mean } else { 1.0 };
        let mut curve = Vec::new();
        for i in 0..=8 {
            let x = i as f32 / 8.0;
            let hold = if preserve { 1.0 - (2.0 * x - 1.0) * (2.0 * x - 1.0) } else { 1.0 };
            curve.push(x);
            curve.push((x * (1.0 + density * hold * (gain - 1.0))).clamp(0.0, 1.0));
        }
        curves[channel + 1] = curve;
    }
    Some(curves_layer(curves))
}

/// The `nvrt` block, which holds nothing: invert whole.
pub(super) fn invert() -> LayerFilter {
    LayerFilter::new(&format!("{PLUGIN}.invert"), [("value".to_owned(), 1.0)])
}


/// The `hue2` (Photoshop 5+) and `hue ` (4.0) blocks: version, mode (0 settings, 1
/// colourise), padding, colourisation hue/saturation/lightness, master hue/saturation/
/// lightness, then six per-range sets. The master (or the colourisation) comes in as the
/// Hue/Saturation filter layer; per-range settings have no likeness here, so the second
/// return says whether any range was set away from nothing. Saturation is stored 0..100
/// for colourise and -100..100 for the master in `hue2` (the dialog's -100..100); the old
/// block stores all three -100..100, hue shown -180..180.
pub(super) fn hue_saturation(data: &[u8], old: bool) -> Option<(LayerFilter, bool)> {
    let mode = *data.get(2)?;
    let triple = |at: usize| -> Option<(f32, f32, f32)> {
        Some((f32::from(bei16(data, at)?), f32::from(bei16(data, at + 2)?), f32::from(bei16(data, at + 4)?)))
    };
    let (hue, saturation, lightness) = triple(if mode == 1 { 4 } else { 10 })?;
    let hue = if old && mode != 1 { hue * 1.8 } else { hue };
    let mut filter = LayerFilter::new(&format!("{PLUGIN}.hue_saturation"), []);
    filter.set("hue", hue.clamp(-180.0, 180.0));
    filter.set("saturation", saturation.clamp(-100.0, 100.0));
    filter.set("lightness", lightness.clamp(-100.0, 100.0));
    filter.set("colorize", if mode == 1 { 1.0 } else { 0.0 });
    // per-range settings: six sets of 4 range shorts then 3 setting shorts, from byte 16
    let mut ranged = false;
    if mode != 1 {
        for set in 0..6 {
            let at = 16 + set * 14 + 8;
            if let Some((h, sat, l)) = triple(at) {
                ranged |= h != 0.0 || sat != 0.0 || l != 0.0;
            }
        }
    }
    Some((filter, ranged))
}

/// The `expA` block: version, then exposure, offset and gamma as 32-bit floats. As the
/// curve Photoshop lays over a pixel (linear light through a 2.2 power, scaled by
/// 2^exposure, offset added, gamma applied), sampled at nine points.
pub(super) fn exposure(data: &[u8]) -> Option<LayerFilter> {
    let f32at = |at: usize| -> Option<f32> { Some(f32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?)) };
    let (exposure, offset, gamma) = (f32at(2)?, f32at(6)?, f32at(10)?);
    if !exposure.is_finite() || !offset.is_finite() || !gamma.is_finite() || gamma <= 0.0 {
        return None;
    }
    let mut curve = Vec::new();
    for i in 0..=8 {
        let x = i as f32 / 8.0;
        let linear = x.powf(2.2) * exposure.exp2() + offset;
        let y = if linear <= 0.0 { 0.0 } else { linear.powf(1.0 / (2.2 * gamma)) };
        curve.push(x);
        curve.push(y.clamp(0.0, 1.0));
    }
    Some(curves_layer([curve, Vec::new(), Vec::new(), Vec::new()]))
}

/// The `post` block: the number of levels (2..255), as the step curve it lays over each
/// channel.
pub(super) fn posterize(data: &[u8]) -> Option<LayerFilter> {
    let levels = f32::from(be16(data, 0)?).clamp(2.0, 255.0);
    let mut curve = Vec::new();
    for i in 0..levels as usize {
        let step = i as f32 / (levels - 1.0);
        curve.push(i as f32 / levels);
        curve.push(step);
        curve.push(((i + 1) as f32 / levels).min(1.0));
        curve.push(step);
    }
    Some(curves_layer([curve, Vec::new(), Vec::new(), Vec::new()]))
}

/// The `thrs` block: the threshold level (1..255). Photoshop thresholds the luminance;
/// the curve here steps each channel at the level, which matches on grey and near it, so
/// the import notes it as approximate.
pub(super) fn threshold(data: &[u8]) -> Option<LayerFilter> {
    let level = f32::from(be16(data, 0)?).clamp(1.0, 255.0) / 255.0;
    let curve = vec![0.0, 0.0, level, 0.0, level, 1.0, 1.0, 1.0];
    Some(curves_layer([curve, Vec::new(), Vec::new(), Vec::new()]))
}

/// A version-16 descriptor block (`vibA`, `blwh`, the fill layers): its descriptor.
pub(super) fn descriptor_of(data: &[u8]) -> Option<super::descriptor::Desc<'_>> {
    let mut reader = super::Reader::new(data.get(4..)?);
    super::descriptor::descriptor(&mut reader, 0)
}

/// The `vibA` descriptor: vibrance and saturation, -100..100 each. Vibrance comes in as
/// the Vibrance filter layer; a saturation beside it has no second slider there, so the
/// second return says whether one was set.
pub(super) fn vibrance(data: &[u8]) -> Option<(LayerFilter, bool)> {
    let desc = descriptor_of(data)?;
    let number = |keys: &[&[u8]]| keys.iter().find_map(|k| desc.number(k));
    let vibrance = number(&[b"vibrance", b"Vibr"])?;
    let saturation = number(&[b"saturation", b"Strt"]).unwrap_or(0.0);
    let filter = LayerFilter::new(
        &format!("{PLUGIN}.vibrance"),
        [("value".to_owned(), (vibrance as f32 / 100.0).clamp(-1.0, 1.0))],
    );
    Some((filter, saturation != 0.0))
}

/// The `blwh` descriptor: six channel weights and an optional tint. It comes in as the
/// Black & White filter layer at its plain grey; the weights and tint have no likeness
/// here, so the import notes it.
pub(super) fn black_white(data: &[u8]) -> Option<LayerFilter> {
    descriptor_of(data)?;
    Some(LayerFilter::new(&format!("{PLUGIN}.black_white"), [("value".to_owned(), 0.0)]))
}

/// The `grdm` block: version, reversed and dithered flags, the gradient's name (a padded
/// Unicode string), then its colour stops (location 0..4096, midpoint, colour mode, four
/// 16-bit components) and transparency stops. The colour stops come in as the Gradient
/// Map filter layer's stops (place, red, green, blue); transparency stops are left out,
/// so the second return says whether any were set away from opaque.
pub(super) fn gradient_map(data: &[u8]) -> Option<(LayerFilter, bool)> {
    let reversed = *data.get(2)? != 0;
    let name_len = u32::from_be_bytes(data.get(4..8)?.try_into().ok()?) as usize;
    let mut at = 8 + name_len * 2;
    // the name is padded to a multiple of four bytes
    at += (4 - at % 4) % 4;
    let stops = usize::from(be16(data, at)?).min(64);
    at += 2;
    let mut table = Vec::new();
    for _ in 0..stops {
        let location = i32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?);
        let mode = bei16(data, at + 8)?;
        let rgb = [0usize, 1, 2].map(|n| f32::from(be16(data, at + 10 + n * 2).unwrap_or(0)) / 65535.0);
        at += 18;
        // mode 0 is RGB; other modes' stops are left out rather than guessed
        if mode != 0 {
            continue;
        }
        let place = (location as f32 / 4096.0).clamp(0.0, 1.0);
        table.extend([if reversed { 1.0 - place } else { place }, rgb[0], rgb[1], rgb[2]]);
    }
    if table.len() < 8 {
        return None;
    }
    // stops in place order, as the editor keeps them
    let mut quads: Vec<[f32; 4]> = table.as_chunks::<4>().0.to_vec();
    quads.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let table: Vec<f32> = quads.into_iter().flatten().collect();
    let mut transparent = false;
    if let Some(count) = be16(data, at) {
        let mut at = at + 2;
        for _ in 0..usize::from(count).min(64) {
            // location, midpoint, opacity (0..255 in the low byte's pair)
            if let Some(opacity) = be16(data, at + 8) {
                transparent |= opacity < 255;
            }
            at += 10;
        }
    }
    let mut filter = LayerFilter::new(&format!("{PLUGIN}.gradient_map"), []);
    filter.set_table("gradient", &table);
    Some((filter, transparent))
}

/// The `SoCo` descriptor: its colour (`Clr `), as a solid fill layer.
pub(super) fn solid_fill(data: &[u8]) -> Option<LayerFill> {
    let desc = descriptor_of(data)?;
    let color = desc.color(b"Clr ")?;
    Some(LayerFill { kind: FillKind::Solid, color, ..Default::default() })
}

/// The `GdFl` descriptor: its gradient's first and last colour stops, angle and scale, as
/// a gradient fill layer (two colours, linear). The second return says whether the
/// gradient held more than that (further stops, transparency, a shape other than linear,
/// an offset), which the fill layer can't keep.
pub(super) fn gradient_fill(data: &[u8]) -> Option<(LayerFill, bool)> {
    let desc = descriptor_of(data)?;
    let gradient = desc.desc(b"Grad")?;
    let stops = gradient.list(b"Clrs")?;
    let mut colours: Vec<(f64, [f32; 3])> = Vec::new();
    for stop in stops {
        if let super::descriptor::Item::Desc(stop) = stop {
            let place = stop.number(b"Lctn").unwrap_or(0.0);
            if let Some(color) = stop.color(b"Clr ") {
                colours.push((place, color));
            }
        }
    }
    if colours.len() < 2 {
        return None;
    }
    colours.sort_by(|a, b| a.0.total_cmp(&b.0));
    let reversed = desc.flag(b"Rvrs").unwrap_or(false);
    let (first, last) = if reversed {
        (colours[colours.len() - 1].1, colours[0].1)
    } else {
        (colours[0].1, colours[colours.len() - 1].1)
    };
    let angle = desc.number(b"Angl").unwrap_or(90.0) as f32;
    // Photoshop's angle points up at 90; the fill's points right at 0, clockwise
    let angle = 90.0 - angle;
    let scale = desc.number(b"Scl ").unwrap_or(100.0) as f32;
    let shape = desc.enum_value(b"Type").unwrap_or(b"Lnr ");
    let transparent = gradient.list(b"Trns").is_some_and(|stops| {
        stops.iter().any(|stop| {
            matches!(stop, super::descriptor::Item::Desc(d) if d.number(b"Opct").is_some_and(|o| o < 100.0))
        })
    });
    let more = colours.len() > 2 || transparent || shape != b"Lnr ";
    Some((
        LayerFill {
            kind: FillKind::Gradient,
            color: first,
            color2: last,
            angle,
            // the fill's scale 64 is corner to corner; Photoshop's 100% is the same run
            scale: (64.0 * scale / 100.0).clamp(2.0, 4096.0),
            pattern: 0,
        },
        more,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn be(v: u16) -> [u8; 2] {
        v.to_be_bytes()
    }

    #[test]
    fn curves_come_in_as_a_curves_filter_layer() {
        let mut data = Vec::new();
        data.extend(be(1));
        data.extend(be(2));
        // composite: (0,0) (128 in, 200 out) (255,255), points kept output first
        data.extend(be(3));
        for (y, x) in [(0, 0), (200, 128), (255, 255)] {
            data.extend(be(y));
            data.extend(be(x));
        }
        // red: straight
        data.extend(be(2));
        for (y, x) in [(0, 0), (255, 255)] {
            data.extend(be(y));
            data.extend(be(x));
        }
        let filter = curves(&data).unwrap();
        assert_eq!(filter.filter, "io.github.artcraftandroid.infinite-plugins.curves");
        let composite = filter.table("curves.0").unwrap();
        assert_eq!(composite.len(), 6);
        assert!((composite[2] - 128.0 / 255.0).abs() < 0.001);
        assert!((composite[3] - 200.0 / 255.0).abs() < 0.001);
        assert_eq!(filter.table("curves.1").unwrap(), [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(filter.table("curves.4").unwrap(), [0.0, 0.0, 1.0, 1.0], "alpha straight");
    }

    #[test]
    fn levels_become_the_curve_through_their_ends_and_gamma() {
        let mut data = Vec::new();
        data.extend(be(2));
        // composite: in 0..255, out 0..255, gamma 2
        for v in [0, 255, 0, 255, 200] {
            data.extend(be(v));
        }
        for _ in 0..3 {
            for v in [0, 255, 0, 255, 100] {
                data.extend(be(v));
            }
        }
        let filter = levels(&data).unwrap();
        let composite = filter.table("curves.0").unwrap();
        // the middle point lifted by the gamma
        assert!((composite[4] - 0.5).abs() < 0.001);
        assert!(composite[5] > 0.65 && composite[5] < 0.75, "{}", composite[5]);
    }

    #[test]
    fn curves_in_the_tagged_block_layout_come_in() {
        // flag, version 4, count 2: composite then red
        let mut data = vec![0u8];
        data.extend(be(4));
        data.extend(2u32.to_be_bytes());
        data.extend(be(3));
        for (y, x) in [(0, 0), (200, 128), (255, 255)] {
            data.extend(be(y));
            data.extend(be(x));
        }
        data.extend(be(2));
        for (y, x) in [(0, 0), (255, 255)] {
            data.extend(be(y));
            data.extend(be(x));
        }
        let filter = curves(&data).unwrap();
        let composite = filter.table("curves.0").unwrap();
        assert!((composite[3] - 200.0 / 255.0).abs() < 0.001);
        assert_eq!(filter.table("curves.1").unwrap(), [0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn hue_saturation_exposure_posterize_threshold_come_in() {
        // hue2: version, mode 0, padding, colourisation, master (30, -20, 10), no ranges set
        let mut data = Vec::new();
        data.extend(be(2));
        data.extend([0, 0]);
        for v in [0i16, 0, 0, 30, -20, 10] {
            data.extend(v.to_be_bytes());
        }
        data.resize(16 + 6 * 14, 0);
        let (filter, ranged) = hue_saturation(&data, false).unwrap();
        assert_eq!(filter.value("hue"), Some(30.0));
        assert_eq!(filter.value("saturation"), Some(-20.0));
        assert!(!ranged);
        // a range set away from nothing is reported
        data[16 + 8] = 0;
        data[16 + 9] = 15;
        assert!(hue_saturation(&data, false).unwrap().1);

        let mut data = Vec::new();
        data.extend(be(1));
        for v in [1.0f32, 0.0, 1.0] {
            data.extend(v.to_be_bytes());
        }
        let filter = exposure(&data).unwrap();
        let curve = filter.table("curves.0").unwrap();
        assert!(curve[9] > 0.6 && curve[9] < 0.8, "one stop up lifts the middle: {}", curve[9]);

        let filter = posterize(&[0, 4, 0, 0]).unwrap();
        assert_eq!(filter.table("curves.0").unwrap().len(), 16);
        let filter = threshold(&[0, 128, 0, 0]).unwrap();
        assert_eq!(filter.table("curves.0").unwrap()[2], 128.0 / 255.0);
    }

    #[test]
    fn colour_balance_comes_in_as_channel_curves() {
        // shadows +100 red, midtones -100 green, highlights +100 blue
        let mut data = Vec::new();
        for v in [100i16, 0, 0, 0, -100, 0, 0, 0, 100] {
            data.extend(v.to_be_bytes());
        }
        data.push(1);
        let filter = colour_balance(&data).unwrap();
        let red = filter.table("curves.1").unwrap();
        assert!(red[3] > 0.2, "shadows lifted toward red: {}", red[3]);
        let green = filter.table("curves.2").unwrap();
        assert!(green[9] < 0.4, "midtones pulled from green: {}", green[9]);
        let blue = filter.table("curves.3").unwrap();
        assert!(blue[15] > 0.9, "highlights lifted toward blue: {}", blue[15]);
        assert!(colour_balance(&data[..8]).is_none());
    }

    #[test]
    fn brightness_and_contrast_and_invert() {
        let mut data = Vec::new();
        data.extend(51_i16.to_be_bytes());
        data.extend(0_i16.to_be_bytes());
        let filter = brightness_contrast(&data).unwrap();
        let curve = filter.table("curves.0").unwrap();
        assert!((curve[5] - 0.7).abs() < 0.01, "the middle lifted by 51/255: {}", curve[5]);
        let invert = invert();
        assert_eq!(invert.value("value"), Some(1.0));
    }
}
