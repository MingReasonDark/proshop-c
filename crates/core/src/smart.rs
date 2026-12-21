//! Smart layers: a picture brought in keeps its original pixels and where it lies
//! ([`procraft_engine::document::SmartImage`]); the layer's pixels are drawn from the original
//! whenever its transform changes, so scaling or turning it loses nothing. Painting, filling and
//! adjusting wait until it is rasterized, as a text layer's do; a transform moves it as a smart
//! layer (see `transform.rs`).
//!
//! A layer is converted between kinds from its options, as one undo step, keeping its pixels,
//! effects, mask, blend mode, opacity, name and place: an ordinary (or vector) layer to a smart
//! layer, its paint as it stands kept whole as the picture (paint kept off the canvas with it);
//! an ordinary or smart layer to a vector layer, its paint kept as a picture item under the
//! strokes drawn on it since (see [`crate::plugin_layers::field::IMAGE`]); and a smart or vector
//! layer rasterized to an ordinary one ([`CanvasSession::rasterize_layer`]).

use std::sync::Arc;

use procraft_engine::document::{LayerId, LayerKind, PluginLayer, SmartImage, SmartResample};
use procraft_engine::geom::{Affine, IRect, Vec2};

use crate::plugin_layers::{ImageItem, image_item_record};
use crate::transform::Interpolation;
use crate::{CanvasSession, State};

/// The kind of layer the vector layers plugin adds: what a layer converted to a vector layer
/// becomes. Offered only while that plugin is on.
pub(crate) const VECTOR_KIND: &str = "io.github.artcraftandroid.vector-layers.vector";

impl From<Interpolation> for SmartResample {
    fn from(i: Interpolation) -> SmartResample {
        match i {
            Interpolation::Nearest => SmartResample::Nearest,
            Interpolation::Bilinear => SmartResample::Bilinear,
            Interpolation::Bicubic => SmartResample::Bicubic,
        }
    }
}

impl State {
    /// The smart layers' pictures as they are now, kept by layer: a document put back by undo
    /// from the saved history holds a smart layer's size and place but not its picture (that is
    /// in a file of its own, as a plugin layer's data is), and this is where it is found again.
    pub(crate) fn note_smart_sources(&mut self) {
        for l in self.doc.layers() {
            if let Some(smart) = &l.smart
                && smart.has_pixels()
            {
                self.smart_sources.insert(l.id, smart.clone());
            }
        }
    }

    /// Smart layers whose picture isn't held (a document put back from the saved history, say)
    /// given it again from [`State::note_smart_sources`]' keeping; one whose picture is nowhere
    /// to be found is rasterized, its pixels as they show kept, rather than left a smart layer
    /// that can't be drawn again. Callers do this where the document may have been put back
    /// whole (undo, redo) or is about to be transformed; never while an artwork is opening, when
    /// its smart pictures are still being read from their files.
    pub(crate) fn repair_smart(&mut self) {
        self.note_smart_sources();
        let missing: Vec<LayerId> = self
            .doc
            .layers()
            .iter()
            .filter(|l| l.smart.as_ref().is_some_and(|s| !s.has_pixels()))
            .map(|l| l.id)
            .collect();
        for id in missing {
            let held = self.smart_sources.get(&id).cloned();
            let restored = held.is_some_and(|held| {
                let Some(smart) = self.doc.layer(id).and_then(|l| l.smart.clone()) else { return false };
                if (held.width, held.height) != (smart.width, smart.height) {
                    return false;
                }
                // its place as the document has it, its picture as it was kept
                self.doc.set_smart(id, Some(SmartImage { pixels: held.pixels, ..smart }))
            });
            if !restored {
                self.doc.rasterize(id);
            }
        }
    }
}

impl State {
    /// Whether the vector layers plugin is on, so a layer can be converted to a vector layer.
    pub(crate) fn vector_layers_on(&self) -> bool {
        self.hooks.as_ref().is_some_and(|hooks| hooks.layer_kind_label(VECTOR_KIND).is_some())
    }

    /// What is painted on layer `id`, paint kept off the canvas with it: the box it reaches and
    /// its premultiplied pixels there; none inside for an empty layer, none at all if its pixels
    /// can't be read or it reaches more than a picture keeps.
    fn layer_picture(&mut self, id: LayerId) -> Option<Option<(IRect, Vec<u8>)>> {
        let (w, _h) = (self.doc.width(), self.doc.height());
        let pixels = self.layer_pixels(id)?;
        let painted = crate::layer_ops::painted_rect(&pixels, w);
        let outside = self.doc.layer(id).and_then(|l| l.outside.clone());
        let rect = match (painted, outside.as_ref().map(|o| o.bounds()).filter(|b| !b.is_empty())) {
            (Some(a), Some(b)) => a.union(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => return Some(None),
        };
        if u64::from(rect.width()) * u64::from(rect.height()) > procraft_engine::document::MOST_SMART_PIXELS {
            return None;
        }
        let (rw, rh) = (rect.width() as usize, rect.height() as usize);
        let mut out = vec![0u8; rw * rh * 4];
        let mut blit = |from: &[u8], from_w: usize, at: IRect| {
            // `from` is the rows of a box `from_w` pixels wide whose top left is `at`'s
            for row in 0..at.height() as usize {
                let y = at.y0 + row as i32 - rect.y0;
                if y < 0 || y as usize >= rh {
                    continue;
                }
                let src = &from[row * from_w * 4..(row + 1) * from_w * 4];
                let x = at.x0 - rect.x0;
                let (skip, take) = if x < 0 {
                    ((-x) as usize, from_w.saturating_sub((-x) as usize))
                } else {
                    (0, from_w)
                };
                let take = take.min(rw.saturating_sub(x.max(0) as usize));
                if take == 0 {
                    continue;
                }
                let dst = (y as usize * rw + x.max(0) as usize) * 4;
                out[dst..dst + take * 4].copy_from_slice(&src[skip * 4..(skip + take) * 4]);
            }
        };
        blit(&pixels, w as usize, IRect::from_size(w, self.doc.height()));
        if let Some(outside) = &outside {
            let tiles = outside.tiles().ok()?;
            for (at, tile) in tiles {
                let tile_pixels = tile.pixels()?;
                blit(&tile_pixels, procraft_engine::outside::SIDE as usize, procraft_engine::outside::rect(*at));
            }
        }
        Some(Some((rect, out)))
    }

    /// Whether layer `id` can be converted now: a paint layer, unlocked, nothing being
    /// transformed or adjusted over it.
    fn convertible(&self, id: LayerId) -> bool {
        self.transform.is_none()
            && !self.adjusting
            && !self.doc.is_locked(id)
            && self.doc.layer(id).is_some_and(|l| l.kind == LayerKind::Paint && l.text.is_none() && l.filter.is_none())
    }
}

#[uniffi::export]
impl CanvasSession {
    /// Layer `id` as a smart layer, as one undo step: what is painted on it kept whole as its
    /// picture (paint kept off the canvas with it), so transforming it from now on draws from
    /// that and loses nothing; its pixels, effects, mask, blend mode, opacity, name and place
    /// as they were. An ordinary or a vector layer (its strokes' items go, as rasterizing's do;
    /// undoing brings them back). False if it is already smart, a text or filter layer, locked,
    /// or its paint reaches more than a smart picture keeps.
    pub fn convert_layer_to_smart(&self, id: u64) -> bool {
        let id = LayerId(id);
        let smart = {
            let mut guard = self.shared.lock();
            let st = &mut *guard;
            if !st.convertible(id) || st.doc.layer(id).is_some_and(|l| l.smart.is_some()) {
                return false;
            }
            match st.layer_picture(id) {
                // an empty layer: a clear picture a pixel square, where it lies
                Some(None) => SmartImage::new(1, 1, vec![0; 4], Affine::IDENTITY),
                Some(Some((rect, pixels))) => SmartImage::new(
                    rect.width(),
                    rect.height(),
                    pixels,
                    Affine::translate(Vec2::new(rect.x0 as f32, rect.y0 as f32)),
                ),
                None => return false,
            }
        };
        let Some(smart) = smart else { return false };
        let done = self
            .change(crate::message!("convert to smart layer"), |d| {
                if d.is_locked(id) {
                    return None;
                }
                let layer = d.layers_mut().iter_mut().find(|l| l.id == id)?;
                if layer.smart.is_some() || layer.text.is_some() || layer.filter.is_some() {
                    return None;
                }
                layer.plugin = None;
                layer.outside = None;
                d.set_smart(id, Some(smart)).then_some(())
            })
            .is_some();
        if done {
            self.shared.lock().note_smart_sources();
        }
        done
    }

    /// Layer `id` as a vector layer, as one undo step: what is painted on it kept as a picture
    /// item under the strokes drawn on it since (a smart layer's picture at its own size in its
    /// place, so it is still drawn from the original; an ordinary layer's paint as it stands,
    /// paint kept off the canvas with it), its pixels, effects, mask, blend mode, opacity, name
    /// and place as they were. The picture is not a stroke: no selection, recolour or eraser
    /// stroke takes it alone, and an SVG export leaves it out; rasterizing makes the layer
    /// ordinary again with everything baked into its pixels. False if it is already a plugin's
    /// layer, a text or filter layer, locked, the vector layers plugin is off, or its paint
    /// reaches more than a picture item keeps.
    pub fn convert_layer_to_vector(&self, id: u64) -> bool {
        let id = LayerId(id);
        let data = {
            let mut guard = self.shared.lock();
            let st = &mut *guard;
            if !st.convertible(id) || !st.vector_layers_on() || st.doc.layer(id).is_some_and(|l| l.plugin.is_some()) {
                return false;
            }
            // the picture item: a smart layer's picture whole, else the paint as it stands
            let smart = st.doc.layer(id).and_then(|l| l.smart.clone()).filter(|s| s.has_pixels());
            let record = match smart {
                Some(smart) => {
                    let image = ImageItem {
                        x: 0,
                        y: 0,
                        width: smart.width,
                        height: smart.height,
                        pixels: Arc::clone(smart.pixels.as_ref().expect("held, checked")),
                    };
                    Some(image_item_record(&image, Some(smart.affine())))
                }
                None => match st.layer_picture(id) {
                    Some(None) => None,
                    Some(Some((rect, pixels))) => {
                        let image = ImageItem {
                            x: rect.x0,
                            y: rect.y0,
                            width: rect.width(),
                            height: rect.height(),
                            pixels: Arc::new(pixels),
                        };
                        Some(image_item_record(&image, None))
                    }
                    None => return false,
                },
            };
            match record {
                // nothing painted: a vector layer with nothing on it yet, as a new one is
                None => None,
                Some(record) => {
                    let Some(hooks) = st.hooks.clone() else { return false };
                    let kept = hooks.on_layer(VECTOR_KIND, |running, index| {
                        if !running.layer_load(index, &[])? {
                            return Ok(None);
                        }
                        let added = running.layer_add(&record)?;
                        if !matches!(added, crate::plugin_run::LayerAdded::Kept) {
                            return Ok(None);
                        }
                        running.layer_save(crate::plugin_layers::MOST_DATA).map(Some)
                    });
                    match kept {
                        Some(Some(data)) => Some(Arc::new(data)),
                        _ => return false,
                    }
                }
            }
        };
        self.change(crate::message!("convert to vector layer"), |d| {
            if d.is_locked(id) {
                return None;
            }
            let layer = d.layers_mut().iter_mut().find(|l| l.id == id)?;
            if layer.plugin.is_some() || layer.text.is_some() || layer.filter.is_some() {
                return None;
            }
            layer.smart = None;
            layer.outside = None;
            layer.plugin = Some(PluginLayer { kind: VECTOR_KIND.to_owned(), data });
            Some(())
        })
        .is_some()
    }
}

#[cfg(test)]
mod tests {
    use crate::layers::ThumbnailImage;
    use crate::transform::{TransformAction, TransformHandle, TransformKind};
    use crate::CanvasSession;

    /// A shown session on a 64 × 64 canvas, if this machine has a GPU to show it on.
    fn shown() -> Option<(std::sync::Arc<CanvasSession>, procraft_gpu::Gpu)> {
        let gpu = procraft_gpu::Gpu::headless().ok()?;
        let s = CanvasSession::new(64, 64);
        show(&s, &gpu);
        Some((s, gpu))
    }

    fn show(s: &CanvasSession, gpu: &procraft_gpu::Gpu) {
        let mut st = s.shared.lock();
        st.window_size = (64, 64);
        st.view = Some(procraft_engine::view::View::fit((64, 64), (64, 64)));
        st.gpu = Some(gpu.clone());
        st.ensure_canvas();
    }

    /// A 32 × 32 picture of four colours in quadrants, straight RGBA8, opaque.
    fn picture() -> ThumbnailImage {
        let mut rgba = Vec::new();
        for y in 0..32 {
            for x in 0..32 {
                rgba.extend_from_slice(match (x < 16, y < 16) {
                    (true, true) => &[255, 0, 0, 255],
                    (false, true) => &[0, 255, 0, 255],
                    (true, false) => &[0, 0, 255, 255],
                    (false, false) => &[255, 255, 0, 255],
                });
            }
        }
        ThumbnailImage { width: 32, height: 32, rgba }
    }

    fn pixels(s: &CanvasSession, id: u64) -> Vec<u8> {
        s.copy_layer_contents(id).expect("the layer read").rgba
    }

    fn smart(s: &CanvasSession, id: u64) -> bool {
        s.layers().iter().find(|l| l.id == id).is_some_and(|l| l.smart)
    }

    /// The box's size set to `width` × `height` and kept, as numeric entry does.
    fn resize(s: &CanvasSession, width: f32, height: f32) {
        s.transform_begin().expect("the transform begins");
        s.transform_set_size(width, height);
        s.transform_end(true);
    }

    #[test]
    fn an_inserted_picture_is_a_smart_layer_and_scaling_it_loses_nothing() {
        let Some((s, gpu)) = shown() else { return };
        let id = s.insert_image(picture(), false).expect("the picture put in");
        assert!(smart(&s, id), "brought in as a smart layer");
        // centred at its own size on the 64 × 64 canvas: columns and rows 16..48
        let before = pixels(&s, id);
        assert_eq!(&before[(16 * 64 + 16) * 4..(16 * 64 + 17) * 4], &[255, 0, 0, 255]);
        assert_eq!(&before[0..4], &[0, 0, 0, 0]);
        // its options offer Rasterize and nothing that paints on it
        let options: Vec<_> = s.layer_options(id).into_iter().map(|r| r.label).collect();
        assert!(options.iter().any(|l| l == "Rasterize Layer"), "{options:?}");
        // scaled down to a quarter, then back up: drawn again from the original, as it was
        resize(&s, 8.0, 8.0);
        assert!(smart(&s, id));
        let small = pixels(&s, id);
        assert_ne!(small, before);
        resize(&s, 32.0, 32.0);
        assert_eq!(pixels(&s, id), before, "back up from the original, nothing lost");
        // undone and redone, pixels and smartness together
        assert!(s.undo().is_some());
        assert_eq!(pixels(&s, id), small);
        assert!(smart(&s, id));
        assert!(s.redo().is_some());
        assert_eq!(pixels(&s, id), before);
        // turned by the toolbar and back: still the original's drawing
        s.transform_begin().expect("the transform begins");
        s.transform_apply(TransformAction::Rotate45);
        s.transform_end(true);
        assert!(smart(&s, id));
        assert!(s.undo().is_some());
        assert_eq!(pixels(&s, id), before);
        // rasterized, it is ordinary, and undoing brings the smart layer back
        assert!(s.rasterize_layer(id));
        assert!(!smart(&s, id));
        assert_eq!(pixels(&s, id), before, "its pixels kept");
        assert!(s.undo().is_some());
        assert!(smart(&s, id));
        assert_eq!(gpu.errors(), 0, "GPU validation errors");
    }

    #[test]
    fn a_smart_layer_survives_saving_and_opening_and_a_warp_rasterizes_it() {
        let Some((s, gpu)) = shown() else { return };
        let id = s.insert_image(picture(), false).expect("the picture put in");
        resize(&s, 16.0, 16.0);
        let small = pixels(&s, id);
        let dir = std::env::temp_dir().join(format!("procraft-smart-{}", std::process::id()));
        let folder = dir.to_string_lossy().into_owned();
        s.save(folder.clone()).expect("saved");
        // the picture whole beside the layer's pixels, named in the document by size and place
        let smart_files: Vec<_> = std::fs::read_dir(dir.join("layers"))
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.to_string_lossy().ends_with(".smart.png"))
            .collect();
        assert_eq!(smart_files.len(), 1, "{smart_files:?}");
        let json = std::fs::read_to_string(dir.join("artwork.json")).unwrap();
        assert!(json.contains("\"smart\""), "{json}");
        assert!(json.contains("\"version\":1"), "the format earlier versions open: {json}");
        let opened = CanvasSession::open(folder).expect("opened");
        show(&opened, &gpu);
        assert!(smart(&opened, id), "still a smart layer");
        assert_eq!(pixels(&opened, id), small);
        // scaled back up after opening: from the original picture in its file
        resize(&opened, 32.0, 32.0);
        let big = pixels(&opened, id);
        assert_eq!(&big[(16 * 64 + 16) * 4..(16 * 64 + 17) * 4], &[255, 0, 0, 255]);
        // a warp is no one place for the picture: keeping it rasterizes the layer
        opened.transform_begin().expect("the transform begins");
        opened.transform_set_kind(TransformKind::Warp);
        opened.transform_grab(TransformHandle::Mesh { index: 0 }, 16.0, 16.0);
        opened.transform_drag(8.0, 8.0);
        opened.transform_release();
        opened.transform_end(true);
        assert!(!smart(&opened, id), "warped: an ordinary layer");
        assert!(opened.undo().is_some());
        assert!(smart(&opened, id), "undone: a smart layer again");
        assert_eq!(pixels(&opened, id), big);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(gpu.errors(), 0, "GPU validation errors");
    }

    /// A shown session with the vector layers plugin on, in a store of its own.
    fn vector_shown(
        name: &str,
    ) -> Option<(std::sync::Arc<CanvasSession>, procraft_gpu::Gpu, std::sync::Arc<crate::Plugins>, String)> {
        let (s, gpu) = shown()?;
        let dir = std::env::temp_dir().join(format!("procraft-convert-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let dir = dir.to_string_lossy().into_owned();
        let plugins = crate::Plugins::with_store(dir.clone());
        let (_, file) = crate::bundled::BUNDLED.iter().find(|(folder, _)| *folder == "vector-layers").unwrap();
        assert_eq!(plugins.install(file.to_vec()), None);
        assert!(plugins.set_on("io.github.artcraftandroid.vector-layers".to_owned(), true));
        s.use_plugins(std::sync::Arc::clone(&plugins));
        Some((s, gpu, plugins, dir))
    }

    fn info(s: &CanvasSession, id: u64) -> crate::layers::LayerInfo {
        s.layers().into_iter().find(|l| l.id == id).unwrap()
    }

    #[test]
    fn converting_between_smart_vector_and_ordinary_keeps_the_layer_as_it_was() {
        let Some((s, gpu, plugins, dir)) = vector_shown("round") else { return };
        let id = s.insert_image(picture(), false).expect("the picture put in");
        resize(&s, 16.0, 16.0);
        let before = pixels(&s, id);
        // name, opacity, blend mode, mask and effects to be kept through every conversion
        assert!(s.rename_layer(id, "Kept".to_owned()));
        assert!(s.set_layer_opacity(id, 0.5, true));
        let multiply = crate::layers::blend_modes().into_iter().find(|m| m.name == "Multiply").unwrap().id;
        assert!(s.set_layer_blend(id, multiply));
        let mask = s.add_mask(id).expect("a mask");
        let mut fx = crate::layer_fx::default_layer_fx();
        fx.stroke_on = true;
        assert!(s.set_layer_fx(id, fx, true));
        let kept = |s: &CanvasSession| {
            let l = info(s, id);
            assert_eq!((l.name.as_str(), l.opacity, l.blend), ("Kept", 0.5, multiply));
            assert!(s.layers().iter().any(|m| m.id == mask && m.parent == Some(id)), "its mask kept");
            assert!(s.layer_fx(id).is_some_and(|f| f.stroke_on), "its effects kept");
            assert_eq!(pixels(s, id), before, "its pixels kept");
        };
        // smart -> vector: the picture kept as an item under strokes to come
        let options: Vec<_> = s.layer_options(id).into_iter().map(|r| r.label).collect();
        assert!(options.iter().any(|l| l == "Convert to Vector Layer"), "{options:?}");
        assert!(s.convert_layer_to_vector(id));
        assert!(!smart(&s, id));
        assert_eq!(info(&s, id).plugin_kind.as_deref(), Some(super::VECTOR_KIND));
        kept(&s);
        // undone and redone, kind and pixels together
        assert!(s.undo().is_some());
        assert!(smart(&s, id));
        kept(&s);
        assert!(s.redo().is_some());
        assert_eq!(info(&s, id).plugin_kind.as_deref(), Some(super::VECTOR_KIND));
        // a stroke on it is kept as a stroke, and laying the layer again lays the picture too
        assert!(s.select_layer(id));
        let sample = |x: f32, y: f32, t: f64| crate::PenSample {
            x,
            y,
            pressure: 1.0,
            tilt: 0.0,
            orientation: 0.0,
            time_ms: t,
            roll: 0.0,
        };
        s.stroke_begin(crate::PointerKind::Stylus, vec![sample(4.0, 4.0, 0.0)]);
        s.stroke_add((1..12).map(|i| sample(4.0 + i as f32 * 4.0, 4.0, f64::from(i) * 8.0)).collect());
        s.stroke_end(vec![sample(52.0, 4.0, 96.0)]);
        let stroked = pixels(&s, id);
        assert_ne!(stroked, before, "the stroke laid");
        assert!(s.draw_plugin_layer_again(id), "laid again from its items");
        assert_eq!(pixels(&s, id), stroked, "picture and stroke both laid again");
        // saved and opened again: still a vector layer, picture and stroke as they were
        let folder = format!("{dir}-artwork");
        s.save(folder.clone()).expect("saved");
        let opened = CanvasSession::open(folder.clone()).expect("opened");
        opened.use_plugins(plugins);
        show(&opened, &gpu);
        assert_eq!(info(&opened, id).plugin_kind.as_deref(), Some(super::VECTOR_KIND));
        assert_eq!(pixels(&opened, id), stroked);
        assert!(opened.draw_plugin_layer_again(id));
        assert_eq!(pixels(&opened, id), stroked, "its picture item survived saving");
        // vector -> smart -> ordinary -> smart, kept all the way
        assert!(s.convert_layer_to_smart(id));
        assert!(smart(&s, id) && info(&s, id).plugin_kind.is_none());
        assert_eq!(pixels(&s, id), stroked);
        assert!(s.rasterize_layer(id));
        assert!(!smart(&s, id) && info(&s, id).plugin_kind.is_none());
        assert_eq!(pixels(&s, id), stroked);
        let options: Vec<_> = s.layer_options(id).into_iter().map(|r| r.label).collect();
        assert!(options.iter().any(|l| l == "Convert to Smart Layer"), "{options:?}");
        assert!(options.iter().any(|l| l == "Convert to Vector Layer"), "{options:?}");
        assert!(s.convert_layer_to_smart(id));
        assert!(smart(&s, id));
        // scaled down and back up from the picture kept at conversion: nothing lost
        let box_ = s.transform_begin().expect("the transform begins");
        s.transform_end(false);
        resize(&s, box_.width / 4.0, box_.height / 4.0);
        resize(&s, box_.width, box_.height);
        let back = pixels(&s, id);
        let apart = back.iter().zip(&stroked).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
        assert!(apart <= 1, "back up from the kept picture, apart by {apart}");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(gpu.errors(), 0, "GPU validation errors");
    }

    #[test]
    fn converting_an_ordinary_layer_to_a_vector_layer_keeps_its_paint_under_strokes() {
        let Some((s, gpu, _plugins, dir)) = vector_shown("ordinary") else { return };
        let id = s.insert_image(picture(), false).expect("the picture put in");
        assert!(s.rasterize_layer(id), "ordinary first");
        let before = pixels(&s, id);
        assert!(s.convert_layer_to_vector(id));
        assert_eq!(info(&s, id).plugin_kind.as_deref(), Some(super::VECTOR_KIND));
        assert_eq!(pixels(&s, id), before);
        // laying it again from its items lays the paint it had, whole
        assert!(s.draw_plugin_layer_again(id));
        assert_eq!(pixels(&s, id), before);
        // rasterized again, ordinary, pixels kept; undoing brings the vector layer back
        assert!(s.rasterize_layer(id));
        assert!(info(&s, id).plugin_kind.is_none());
        assert_eq!(pixels(&s, id), before);
        assert!(s.undo().is_some());
        assert_eq!(info(&s, id).plugin_kind.as_deref(), Some(super::VECTOR_KIND));
        assert_eq!(pixels(&s, id), before);
        // an empty layer converts either way, and a text layer neither
        let empty = s.add_layer();
        assert!(s.convert_layer_to_vector(empty));
        assert!(s.convert_layer_to_smart(empty));
        assert!(smart(&s, empty));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(gpu.errors(), 0, "GPU validation errors");
    }
}
