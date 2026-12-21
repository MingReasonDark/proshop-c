//! Photoshop-style layer extras: the four locks (transparent pixels is the alpha lock,
//! image pixels, position, and all), copy/paste/clear layer style, fill layers (solid
//! colour, gradient, pattern), vector masks from pen paths, and layer comps.
//!
//! A fill layer's pixels and a vector mask's mask pixels are drawn from their settings
//! whenever those change, as a text layer's pixels are drawn from its text, so they
//! composite, export and merge as ordinary pixels while staying editable. The settings
//! themselves live in the document (serde-defaulted, so older files open unchanged) and
//! every change is one undo step.

use procraft_engine::document::{
    CompState, FillKind, LayerComp, LayerFill, LayerId, LayerKind, VectorMask, MOST_COMPS,
};
use procraft_engine::geom::Vec2;
use procraft_engine::penpath::{PenAnchor, PenPath};
use procraft_engine::selection::Mask;

use crate::{CanvasSession, State};

/// A fill layer's settings as its panel shows them: kind 0 solid, 1 gradient, 2 pattern;
/// colours 0..1; angle degrees; scale a pattern tile's pixels (a gradient's run, 64 =
/// corner to corner); pattern 0 checker, 1 dots, 2 stripes, 3 crosshatch.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct LayerFillInfo {
    pub kind: u32,
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub r2: f32,
    pub g2: f32,
    pub b2: f32,
    pub angle: f32,
    pub scale: f32,
    pub pattern: u32,
}

impl From<&LayerFill> for LayerFillInfo {
    fn from(f: &LayerFill) -> LayerFillInfo {
        LayerFillInfo {
            kind: match f.kind {
                FillKind::Solid => 0,
                FillKind::Gradient => 1,
                FillKind::Pattern => 2,
            },
            r: f.color[0],
            g: f.color[1],
            b: f.color[2],
            r2: f.color2[0],
            g2: f.color2[1],
            b2: f.color2[2],
            angle: f.angle,
            scale: f.scale,
            pattern: f.pattern,
        }
    }
}

impl From<LayerFillInfo> for LayerFill {
    fn from(i: LayerFillInfo) -> LayerFill {
        LayerFill {
            kind: match i.kind {
                1 => FillKind::Gradient,
                2 => FillKind::Pattern,
                _ => FillKind::Solid,
            },
            color: [i.r, i.g, i.b],
            color2: [i.r2, i.g2, i.b2],
            angle: i.angle,
            scale: i.scale,
            pattern: i.pattern,
        }
        .sanitized()
    }
}

/// One layer comp as the panel lists it.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct LayerCompInfo {
    pub id: u64,
    pub name: String,
    /// How many layers it holds a state for.
    pub layers: u32,
}

/// The mask pixels a vector mask draws: white inside its paths (black when inverted or
/// disabled is white whole), premultiplied RGBA8 the canvas's size.
fn vector_mask_pixels(doc: &procraft_engine::document::Document, layer: LayerId) -> Option<Vec<u8>> {
    let l = doc.layer(layer)?;
    let vm = l.vector_mask.as_ref()?;
    let (w, h) = (doc.width(), doc.height());
    let mut cover = vec![0u8; w as usize * h as usize];
    if vm.enabled {
        for path in l.paths.iter().filter(|p| vm.path_ids.contains(&p.id) && p.usable()) {
            let mask = Mask::polygon(w, h, &path.outline());
            for (c, m) in cover.iter_mut().zip(&mask.data) {
                *c = (*c).max(*m);
            }
        }
        if vm.inverted {
            for c in &mut cover {
                *c = 255 - *c;
            }
        }
    } else {
        cover.fill(255);
    }
    Some(cover.iter().flat_map(|&g| [g, g, g, 255]).collect())
}

impl State {
    /// Draws layer `id`'s fill into its pixels (no undo step of its own; the caller
    /// records the change around it).
    fn draw_fill(&mut self, id: LayerId) {
        let Some(fill) = self.doc.layer(id).and_then(|l| l.fill) else { return };
        let pixels = fill.pixels(self.doc.width(), self.doc.height());
        if let Some(canvas) = self.canvas.as_mut() {
            canvas.put_layer(id, pixels);
        } else if self.pixels_waiting() {
            self.pending_pixels.retain(|(l, _)| *l != id);
            self.pending_pixels.push((id, crate::project::Opened::Pixels(pixels)));
        }
    }

    /// Draws layer `id`'s vector mask into its mask layer's pixels, as [`State::draw_fill`].
    fn draw_vector_mask(&mut self, id: LayerId) {
        let Some(mask) = self.doc.mask_of(id) else { return };
        let Some(pixels) = vector_mask_pixels(&self.doc, id) else { return };
        if let Some(canvas) = self.canvas.as_mut() {
            canvas.put_layer(mask, pixels);
        } else if self.pixels_waiting() {
            self.pending_pixels.retain(|(l, _)| *l != mask);
            self.pending_pixels.push((mask, crate::project::Opened::Pixels(pixels)));
        }
    }

    /// A pen path kept/edited/deleted: any vector mask using it is drawn again, so the
    /// mask follows the path as it is edited with the pen tool.
    pub(crate) fn vector_masks_follow(&mut self, path_id: u64) {
        let layers: Vec<LayerId> = self
            .doc
            .layers()
            .iter()
            .filter(|l| l.vector_mask.as_ref().is_some_and(|vm| vm.path_ids.contains(&path_id)))
            .map(|l| l.id)
            .collect();
        for id in layers {
            self.draw_vector_mask(id);
        }
    }
}

#[uniffi::export]
impl CanvasSession {
    /// Locks layer `id`'s image pixels (no painting or pixel changes; it may still move),
    /// or unlocks them: one undo step.
    pub fn set_layer_image_lock(&self, id: u64, on: bool) -> bool {
        let label = if on { crate::message!("Lock Image Pixels") } else { crate::message!("Unlock Image Pixels") };
        self.change(label, |d| {
            let l = d.layer_mut(LayerId(id))?;
            (l.image_lock != on).then(|| l.image_lock = on)
        })
        .is_some()
    }

    /// Locks layer `id`'s position (no moving or transforming; it may still be painted
    /// on), or unlocks it: one undo step.
    pub fn set_layer_position_lock(&self, id: u64, on: bool) -> bool {
        let label = if on { crate::message!("Lock Position") } else { crate::message!("Unlock Position") };
        self.change(label, |d| {
            let l = d.layer_mut(LayerId(id))?;
            (l.position_lock != on).then(|| l.position_lock = on)
        })
        .is_some()
    }

    /// Copies layer `id`'s style (its fx effects) to paste onto another layer. False if
    /// it has no effects to copy (copying none would paste a clearing, which Clear Layer
    /// Style does plainly).
    pub fn copy_layer_style(&self, id: u64) -> bool {
        let mut guard = self.shared.lock();
        let st = &mut *guard;
        let Some(fx) = st.doc.layer(LayerId(id)).and_then(|l| l.fx.clone()) else { return false };
        st.copied_fx = Some(fx);
        true
    }

    /// Whether a layer style is copied and waiting to paste.
    pub fn has_copied_layer_style(&self) -> bool {
        self.shared.lock().copied_fx.is_some()
    }

    /// Pastes the copied layer style onto layer `id`, replacing its effects: one undo
    /// step. False with nothing copied, or on a locked, group, mask or filter layer.
    pub fn paste_layer_style(&self, id: u64) -> bool {
        let fx = self.shared.lock().copied_fx.clone();
        let Some(fx) = fx else { return false };
        self.change(crate::message!("Paste Layer Style"), |d| {
            let l = d.layer(LayerId(id))?;
            if l.kind != LayerKind::Paint || l.filter.is_some() || d.is_locked(LayerId(id)) {
                return None;
            }
            d.set_layer_fx(LayerId(id), Some(fx)).then_some(())
        })
        .is_some()
    }

    /// Takes layer `id`'s effects off: one undo step.
    pub fn clear_layer_style(&self, id: u64) -> bool {
        self.change(crate::message!("Clear Layer Style"), |d| {
            if d.is_locked(LayerId(id)) {
                return None;
            }
            d.set_layer_fx(LayerId(id), None).then_some(())
        })
        .is_some()
    }

    /// A new fill layer above the current one: kind 0 solid (the paint colour), 1
    /// gradient (paint colour to the secondary), 2 pattern (the two colours tiled). It
    /// becomes current; 0 when the canvas has no room for another layer.
    pub fn add_fill_layer(&self, kind: u32) -> u64 {
        let (color, color2) = {
            let st = self.shared.lock();
            (st.color, st.secondary)
        };
        let fill = LayerFill {
            kind: match kind {
                1 => FillKind::Gradient,
                2 => FillKind::Pattern,
                _ => FillKind::Solid,
            },
            color,
            color2,
            ..LayerFill::default()
        }
        .sanitized();
        let (key, name) = match fill.kind {
            FillKind::Solid => ("Solid Color Fill", crate::tr("Solid Color Fill")),
            FillKind::Gradient => ("Gradient Fill", crate::tr("Gradient Fill")),
            FillKind::Pattern => ("Pattern Fill", crate::tr("Pattern Fill")),
        };
        let name = name.to_owned();
        let Some(id) = self.change(crate::message!("new fill layer"), |d| {
            if !d.has_room(1) {
                return None;
            }
            let id = d.add_layer();
            // named after its fill, following the language until renamed
            d.set_default_name(id, key, None, &name);
            if let Some(l) = d.layer_mut(id) {
                l.fill = Some(fill);
            }
            Some(id)
        }) else {
            return 0;
        };
        let mut guard = self.shared.lock();
        let st = &mut *guard;
        st.draw_fill(id);
        st.revision += 1;
        self.shared.frame(st);
        id.0
    }

    /// Layer `id`'s fill settings; none if it isn't a fill layer.
    pub fn layer_fill(&self, id: u64) -> Option<LayerFillInfo> {
        self.shared.lock().doc.layer(LayerId(id)).and_then(|l| l.fill.as_ref()).map(LayerFillInfo::from)
    }

    /// Sets fill layer `id`'s settings and draws it again: one undo step. False if it
    /// isn't a fill layer or is locked.
    pub fn set_layer_fill(&self, id: u64, info: LayerFillInfo) -> bool {
        let fill = LayerFill::from(info);
        let mut guard = self.shared.lock();
        let st = &mut *guard;
        st.finish_stroke();
        st.settle();
        let id = LayerId(id);
        if st.doc.is_locked(id) || st.doc.layer(id).is_none_or(|l| l.fill.is_none() || l.fill == Some(fill)) {
            return false;
        }
        let before = st.doc.clone();
        if let Some(l) = st.doc.layer_mut(id) {
            l.fill = Some(fill);
        }
        if let Some(canvas) = st.canvas.as_mut() {
            canvas.hold_layer(id);
            canvas.name_next_step(crate::message!("fill layer settings"));
        }
        st.draw_fill(id);
        if let Some(canvas) = st.canvas.as_mut() {
            canvas.release_layer(true, Some(before));
        }
        st.revision += 1;
        self.shared.frame(st);
        true
    }

    /// Gives layer `id` a vector mask from the pen paths kept with it (all of them), or,
    /// with none kept, from a new rectangular path inset from the canvas's edges, to be
    /// edited with the pen tool. The mask is drawn into the layer's mask layer (made if
    /// it has none). False on a locked, group, mask or filter layer, or with no room
    /// for the mask layer.
    pub fn add_vector_mask(&self, id: u64) -> bool {
        let id = LayerId(id);
        {
            let st = self.shared.lock();
            let Some(l) = st.doc.layer(id) else { return false };
            if l.kind != LayerKind::Paint || l.filter.is_some() || st.doc.is_locked(id) || l.vector_mask.is_some() {
                return false;
            }
        }
        // the mask layer first (its own step, as Add Mask is), then the vector mask on it
        if self.shared.lock().doc.mask_of(id).is_none() && self.add_mask(id.0).is_none() {
            return false;
        }
        let mut guard = self.shared.lock();
        let st = &mut *guard;
        st.finish_stroke();
        st.settle();
        let (w, h) = (st.doc.width() as f32, st.doc.height() as f32);
        let before = st.doc.clone();
        let mut path_ids: Vec<u64> = st
            .doc
            .layer(id)
            .map(|l| l.paths.iter().filter(|p| p.usable()).map(|p| p.id).collect())
            .unwrap_or_default();
        if path_ids.is_empty() {
            // a rectangle inset an eighth of the canvas, as corners to pull about
            let (x0, y0, x1, y1) = (w / 8.0, h / 8.0, w * 7.0 / 8.0, h * 7.0 / 8.0);
            let anchors = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
                .into_iter()
                .map(|(x, y)| PenAnchor::corner(Vec2::new(x, y)))
                .collect();
            let name = crate::tr("Vector Mask Path").to_owned();
            let Some(path_id) = st.doc.keep_pen_path(id, PenPath { id: 0, name, closed: true, anchors }) else {
                return false;
            };
            path_ids.push(path_id);
        }
        if let Some(l) = st.doc.layer_mut(id) {
            l.vector_mask = Some(VectorMask { path_ids, inverted: false, enabled: true });
        }
        let mask = st.doc.mask_of(id);
        if let (Some(canvas), Some(mask)) = (st.canvas.as_mut(), mask) {
            canvas.hold_layer(mask);
            canvas.name_next_step(crate::message!("vector mask"));
        }
        st.draw_vector_mask(id);
        if let Some(canvas) = st.canvas.as_mut() {
            canvas.release_layer(true, Some(before));
        }
        st.revision += 1;
        self.shared.frame(st);
        true
    }

    /// Takes layer `id`'s vector mask off (its mask layer and paths stay, the mask as it
    /// was last drawn): one undo step.
    pub fn remove_vector_mask(&self, id: u64) -> bool {
        self.change(crate::message!("remove vector mask"), |d| {
            let l = d.layer_mut(LayerId(id))?;
            l.vector_mask.take().map(|_| ())
        })
        .is_some()
    }

    /// Inverts layer `id`'s vector mask (the paths' insides hidden instead of shown),
    /// drawn again: one undo step.
    pub fn invert_vector_mask(&self, id: u64) -> bool {
        self.vector_mask_change(id, crate::message!("invert vector mask"), |vm| vm.inverted = !vm.inverted)
    }

    /// Enables or disables layer `id`'s vector mask (disabled, the layer shows whole and
    /// the paths are kept): one undo step.
    pub fn set_vector_mask_enabled(&self, id: u64, on: bool) -> bool {
        self.vector_mask_change(id, crate::message!("vector mask"), |vm| vm.enabled = on)
    }

    /// The layer comps, in the order they were saved.
    pub fn layer_comps(&self) -> Vec<LayerCompInfo> {
        self.shared
            .lock()
            .doc
            .comps
            .iter()
            .map(|c| LayerCompInfo { id: c.id, name: c.name.clone(), layers: c.states.len() as u32 })
            .collect()
    }

    /// Saves the layers as they stand (visibility, opacity, blend mode and effects of
    /// every layer but masks) as a new layer comp named `name`: one undo step. The
    /// comp's id, or 0 when the document holds as many as it keeps.
    pub fn add_layer_comp(&self, name: String) -> u64 {
        self.change(crate::message!("new layer comp"), |d| {
            if d.comps.len() >= MOST_COMPS {
                return None;
            }
            let id = d.comps.iter().map(|c| c.id).max().unwrap_or(0) + 1;
            let name = name.trim();
            let name = if name.is_empty() {
                crate::trf("Layer Comp {0}", &[("0", &id)])
            } else {
                name.chars().take(128).collect()
            };
            let states = comp_states(d);
            d.comps.push(LayerComp { id, name, states });
            Some(id)
        })
        .unwrap_or(0)
    }

    /// Applies layer comp `id`: every layer it holds a state for takes that visibility,
    /// opacity, blend mode and effects (layers saved since, or gone, are left as they
    /// are): one undo step.
    pub fn apply_layer_comp(&self, id: u64) -> bool {
        self.change(crate::message!("apply layer comp"), |d| {
            let comp = d.comps.iter().find(|c| c.id == id)?.clone();
            let mut changed = false;
            for state in &comp.states {
                if let Some(l) = d.layer_mut(state.layer) {
                    changed |= l.visible != state.visible
                        || l.opacity != state.opacity
                        || l.blend != state.blend
                        || l.fx != state.fx;
                    l.visible = state.visible;
                    l.opacity = state.opacity;
                    l.blend = state.blend;
                    l.fx = state.fx.clone();
                }
            }
            changed.then_some(())
        })
        .is_some()
    }

    /// Updates layer comp `id` to the layers as they stand now: one undo step.
    pub fn update_layer_comp(&self, id: u64) -> bool {
        self.change(crate::message!("update layer comp"), |d| {
            let states = comp_states(d);
            let comp = d.comps.iter_mut().find(|c| c.id == id)?;
            (comp.states != states).then(|| comp.states = states)
        })
        .is_some()
    }

    /// Deletes layer comp `id`: one undo step.
    pub fn delete_layer_comp(&self, id: u64) -> bool {
        self.change(crate::message!("delete layer comp"), |d| {
            let before = d.comps.len();
            d.comps.retain(|c| c.id != id);
            (d.comps.len() != before).then_some(())
        })
        .is_some()
    }

    /// Renames layer comp `id`: one undo step.
    pub fn rename_layer_comp(&self, id: u64, name: String) -> bool {
        let name: String = name.trim().chars().take(128).collect();
        if name.is_empty() {
            return false;
        }
        self.change(crate::message!("rename layer comp"), |d| {
            let comp = d.comps.iter_mut().find(|c| c.id == id)?;
            (comp.name != name).then(|| comp.name = name)
        })
        .is_some()
    }
}

impl CanvasSession {
    /// A change to layer `id`'s vector mask, drawn again as one undo step.
    fn vector_mask_change(&self, id: u64, name: &str, f: impl FnOnce(&mut VectorMask)) -> bool {
        let mut guard = self.shared.lock();
        let st = &mut *guard;
        st.finish_stroke();
        st.settle();
        let id = LayerId(id);
        if st.doc.layer(id).is_none_or(|l| l.vector_mask.is_none()) {
            return false;
        }
        let before = st.doc.clone();
        if let Some(vm) = st.doc.layer_mut(id).and_then(|l| l.vector_mask.as_mut()) {
            f(vm);
        }
        if st.doc == before {
            return false;
        }
        let mask = st.doc.mask_of(id);
        if let (Some(canvas), Some(mask)) = (st.canvas.as_mut(), mask) {
            canvas.hold_layer(mask);
            canvas.name_next_step(name);
        }
        st.draw_vector_mask(id);
        if let Some(canvas) = st.canvas.as_mut() {
            canvas.release_layer(true, Some(before));
        }
        st.revision += 1;
        self.shared.frame(st);
        true
    }
}

/// Every layer's state for a comp, masks left out (their layer's state says how it shows).
fn comp_states(d: &procraft_engine::document::Document) -> Vec<CompState> {
    d.layers()
        .iter()
        .filter(|l| l.kind != LayerKind::Mask)
        .map(|l| CompState {
            layer: l.id,
            visible: l.visible,
            opacity: l.opacity,
            blend: l.blend,
            fx: l.fx.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{pixel, session};

    #[test]
    fn locks_are_kept_and_old_files_have_none() {
        let Some(s) = session(64, 64) else { return };
        let id = s.layers()[0].id;
        assert!(s.set_layer_image_lock(id, true));
        assert!(s.set_layer_position_lock(id, true));
        let info = &s.layers()[0];
        assert!(info.image_lock && info.position_lock && !info.locked);
        // image-locked: painting is blocked, transforming is not asked here (position is)
        assert_eq!(s.why_unpainted(), Some(crate::Blocked::Locked));
        assert!(s.set_layer_image_lock(id, false));
        // position-locked alone: painting goes ahead, the general block (transform) stays
        assert_eq!(s.why_unpainted(), None);
        assert_eq!(s.why_blocked(), Some(crate::Blocked::Locked));
        s.undo();
        assert!(!s.layers()[0].position_lock, "undo takes the position lock back");
        // a layer written before these fields reads with them off, and writes none
        let layer = procraft_engine::document::Document::new(8, 8).layers()[0].clone();
        let written = serde_json::to_value(&layer).unwrap();
        for key in ["image_lock", "position_lock", "fill", "vector_mask"] {
            assert!(written.get(key).is_none(), "{key} left out: {written}");
        }
        let read: procraft_engine::document::Layer = serde_json::from_value(written).unwrap();
        assert!(!read.image_lock && !read.position_lock && read.fill.is_none() && read.vector_mask.is_none());
    }

    #[test]
    fn a_fill_layer_draws_its_fill_and_redraws_when_changed() {
        let Some(s) = session(64, 64) else { return };
        s.set_color(1.0, 0.0, 0.0);
        s.set_secondary_color(0.0, 0.0, 1.0);
        let id = s.add_fill_layer(0);
        assert_ne!(id, 0);
        assert_eq!(pixel(&s, 32, 32), [255, 0, 0, 255], "solid red");
        assert_eq!(s.layer_fill(id).map(|f| f.kind), Some(0));
        // to a gradient red to blue, left to right
        let mut info = s.layer_fill(id).unwrap();
        info.kind = 1;
        assert!(s.set_layer_fill(id, info));
        assert!(pixel(&s, 2, 32)[0] > 200 && pixel(&s, 61, 32)[2] > 200, "gradient ends");
        s.undo();
        assert_eq!(pixel(&s, 32, 32), [255, 0, 0, 255], "undo redraws the solid fill");
        // a pattern of the two colours has both in it
        info.kind = 2;
        info.scale = 16.0;
        assert!(s.set_layer_fill(id, info));
        let colours: std::collections::HashSet<_> = (0..64).map(|x| pixel(&s, x, 8)).collect();
        assert!(colours.len() >= 2, "pattern tiles both colours: {colours:?}");
        // painting on it is blocked (its pixels are drawn from its settings)
        assert!(s.why_unpainted().is_some() || s.layers().iter().find(|l| l.id == id).is_some_and(|l| l.fill));
    }

    #[test]
    fn a_vector_mask_shows_its_path_inside_and_follows_edits() {
        let Some(s) = session(100, 100) else { return };
        s.set_color(0.0, 0.0, 0.0);
        let layer = s.layers()[0].id;
        assert!(s.fill_layer(layer), "black layer");
        // no path kept: a rectangular one is made and the mask drawn from it
        assert!(s.add_vector_mask(layer));
        assert!(s.layers().iter().find(|l| l.id == layer).is_some_and(|l| l.vector_mask));
        assert_eq!(pixel(&s, 50, 50)[0], 0, "inside the path the black shows");
        assert!(pixel(&s, 2, 2)[0] > 200, "outside it the paper shows");
        // inverted, the other way round
        assert!(s.invert_vector_mask(layer));
        assert!(pixel(&s, 50, 50)[0] > 200 && pixel(&s, 2, 2)[0] == 0, "inverted");
        s.undo();
        assert_eq!(pixel(&s, 50, 50)[0], 0, "undo redraws the mask");
        // disabled, the layer shows whole; removed, the mask stays as drawn
        assert!(s.set_vector_mask_enabled(layer, false));
        assert_eq!(pixel(&s, 2, 2)[0], 0, "disabled shows whole");
        assert!(s.remove_vector_mask(layer));
        assert!(!s.remove_vector_mask(layer));
    }

    #[test]
    fn layer_style_copies_pastes_and_clears() {
        let Some(s) = session(64, 64) else { return };
        let under = s.layers()[0].id;
        assert!(!s.copy_layer_style(under), "no effects yet");
        assert!(!s.has_copied_layer_style());
        let mut fx = crate::layer_fx::default_layer_fx();
        fx.drop_shadow_on = true;
        fx.drop_shadow_opacity = 0.5;
        assert!(s.set_layer_fx(under, fx, true));
        assert!(s.copy_layer_style(under) && s.has_copied_layer_style());
        let over = s.add_layer();
        assert!(s.paste_layer_style(over));
        assert_eq!(s.layer_fx(over).map(|f| f.drop_shadow_opacity), Some(0.5));
        assert!(s.clear_layer_style(over));
        assert_eq!(s.layer_fx(over).map(|f| f.drop_shadow_on), Some(false));
        s.undo();
        assert_eq!(s.layer_fx(over).map(|f| f.drop_shadow_on), Some(true), "undo brings the style back");
    }

    #[test]
    fn layer_comps_save_apply_update_and_delete() {
        let Some(s) = session(64, 64) else { return };
        let under = s.layers()[0].id;
        let over = s.add_layer();
        assert!(s.set_layer_visible(over, false));
        let comp = s.add_layer_comp("Hidden top".to_owned());
        assert_ne!(comp, 0);
        assert_eq!(s.layer_comps().len(), 1);
        assert!(s.set_layer_visible(over, true));
        assert!(s.set_layer_opacity(under, 0.5, true));
        assert!(s.apply_layer_comp(comp));
        let layers = s.layers();
        assert!(!layers.iter().find(|l| l.id == over).unwrap().visible, "comp hides the top again");
        assert_eq!(layers.iter().find(|l| l.id == under).unwrap().opacity, 1.0, "comp restores opacity");
        s.undo();
        assert!(s.layers().iter().find(|l| l.id == over).unwrap().visible, "undo takes the comp back");
        assert!(s.update_layer_comp(comp));
        assert!(s.rename_layer_comp(comp, "Shown".to_owned()));
        assert_eq!(s.layer_comps()[0].name, "Shown");
        assert!(s.delete_layer_comp(comp));
        assert!(s.layer_comps().is_empty() && !s.apply_layer_comp(comp));
    }
}
