//! Pen-tool paths: a chain of cubic Bézier anchors kept with a layer, as Photoshop keeps a work
//! path with the document. The anchors are the quickshape curve's own model (see
//! [`crate::quickshape::Shape`]): each anchor with the control either side of it and how it sits
//! (smooth, broken or a corner), so a path's outline is that curve's outline and a stroke along it
//! is laid exactly as a snapped curve's is. A path is not paint: stroking or filling it lays paint
//! (on a vector layer, a kept item) and the path itself stays, to be edited and used again.

use crate::geom::Vec2;
use crate::quickshape::{Anchor, Shape, ShapeKind};

/// The most anchors one path keeps, and the most paths one layer keeps: past these a file (or a
/// finger that never lifts) is not a path anyone made.
pub const MOST_ANCHORS: usize = 1024;
pub const MOST_PATHS: usize = 256;

/// One anchor of a pen path: where it is, the Bézier control coming into it and the one going out
/// of it (canvas pixels; a corner's controls lie on the anchor itself until they are pulled out),
/// and how the two controls sit together.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PenAnchor {
    pub pos: [f32; 2],
    pub handle_in: [f32; 2],
    pub handle_out: [f32; 2],
    pub kind: Anchor,
}

impl Default for PenAnchor {
    fn default() -> PenAnchor {
        PenAnchor { pos: [0.0; 2], handle_in: [0.0; 2], handle_out: [0.0; 2], kind: Anchor::Corner }
    }
}

impl PenAnchor {
    /// A corner anchor at `pos`, its controls on it: straight spans either side until dragged out.
    pub fn corner(pos: Vec2) -> PenAnchor {
        PenAnchor { pos: [pos.x, pos.y], handle_in: [pos.x, pos.y], handle_out: [pos.x, pos.y], kind: Anchor::Corner }
    }

    pub fn at(&self) -> Vec2 {
        Vec2::new(self.pos[0], self.pos[1])
    }

    /// The same anchor with every number finite and in range; a control that isn't a number lies
    /// on the anchor (a corner there), as a file that lost it would leave it.
    pub fn sanitized(mut self) -> PenAnchor {
        let coord = |v: f32| if v.is_finite() { v.clamp(-1.0e6, 1.0e6) } else { 0.0 };
        self.pos = self.pos.map(coord);
        for handle in [&mut self.handle_in, &mut self.handle_out] {
            *handle = if handle.iter().all(|v| v.is_finite()) { handle.map(coord) } else { self.pos };
        }
        self
    }
}

/// A pen path kept with a layer: its anchors in order, and whether the last span comes back round
/// to the first anchor. `id` is the path's own, unique in the document, so it can be found again
/// whichever layer it is on; 0 is no path yet.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PenPath {
    pub id: u64,
    pub name: String,
    pub closed: bool,
    pub anchors: Vec<PenAnchor>,
}

impl Default for PenPath {
    fn default() -> PenPath {
        PenPath { id: 0, name: String::new(), closed: false, anchors: Vec::new() }
    }
}

impl PenPath {
    /// The same path with every number in range and no more anchors than one keeps.
    pub fn sanitized(mut self) -> PenPath {
        self.name = self.name.chars().take(128).collect();
        self.anchors.truncate(MOST_ANCHORS);
        self.anchors = self.anchors.into_iter().map(PenAnchor::sanitized).collect();
        self
    }

    /// Whether it can be stroked, filled or selected: a span needs two anchors (a closed path of
    /// two is a lens, filled and selected as one).
    pub fn usable(&self) -> bool {
        self.anchors.len() >= 2
    }

    /// Its nodes as a quickshape curve keeps them: each anchor, then the two controls of the span
    /// it starts, a closed path's last anchor its first again (see [`Shape::closed_curve`]).
    pub fn nodes(&self) -> Vec<Vec2> {
        let n = self.anchors.len();
        if n == 0 {
            return Vec::new();
        }
        let spans = if self.closed { n } else { n - 1 };
        let mut nodes = Vec::with_capacity(spans * 3 + 1);
        for i in 0..spans {
            let (Some(here), Some(next)) = (self.anchors.get(i), self.anchors.get((i + 1) % n)) else { continue };
            nodes.push(here.at());
            nodes.push(Vec2::new(here.handle_out[0], here.handle_out[1]));
            nodes.push(Vec2::new(next.handle_in[0], next.handle_in[1]));
        }
        if let Some(last) = self.anchors.get(if self.closed { 0 } else { n - 1 }) {
            nodes.push(last.at());
        }
        nodes
    }

    /// The path as a quickshape curve, for its outline and its handles' editing.
    pub fn shape(&self) -> Shape {
        Shape { kind: ShapeKind::Curve, nodes: self.nodes() }
    }

    /// The path flattened: points along its spans, close enough together that the polyline through
    /// them is the curve to half a pixel (a closed path's last point its first again).
    pub fn outline(&self) -> Vec<Vec2> {
        if self.anchors.len() < 2 {
            return self.anchors.iter().map(PenAnchor::at).collect();
        }
        self.shape().outline()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Layer, LayerId, LayerKind};

    fn anchor(x: f32, y: f32, out: (f32, f32), into: (f32, f32)) -> PenAnchor {
        PenAnchor { pos: [x, y], handle_out: [out.0, out.1], handle_in: [into.0, into.1], kind: Anchor::Smooth }
    }

    fn path(closed: bool) -> PenPath {
        PenPath {
            id: 7,
            name: "Path 1".to_owned(),
            closed,
            anchors: vec![
                anchor(10.0, 50.0, (10.0, 10.0), (10.0, 90.0)),
                anchor(90.0, 50.0, (90.0, 90.0), (90.0, 10.0)),
            ],
        }
    }

    #[test]
    fn an_open_paths_nodes_are_its_anchors_and_the_controls_between_them() {
        let nodes = path(false).nodes();
        assert_eq!(
            nodes,
            vec![Vec2::new(10.0, 50.0), Vec2::new(10.0, 10.0), Vec2::new(90.0, 10.0), Vec2::new(90.0, 50.0)]
        );
        assert!(!path(false).shape().closed_curve());
    }

    #[test]
    fn a_closed_path_comes_back_round_to_its_first_anchor() {
        let closed = path(true);
        assert!(closed.shape().closed_curve());
        let outline = closed.outline();
        assert!(outline.len() > 8, "the curve flattened: {}", outline.len());
        assert_eq!(outline.first(), outline.last());
        // the lens bulges above and below the line between its anchors
        assert!(outline.iter().any(|p| p.y < 30.0) && outline.iter().any(|p| p.y > 70.0));
    }

    #[test]
    fn a_corner_paths_outline_is_straight_between_its_anchors() {
        let corners = PenPath {
            closed: true,
            anchors: vec![
                PenAnchor::corner(Vec2::new(0.0, 0.0)),
                PenAnchor::corner(Vec2::new(100.0, 0.0)),
                PenAnchor::corner(Vec2::new(100.0, 100.0)),
            ],
            ..path(true)
        };
        let outline = corners.outline();
        assert!(
            outline.iter().all(|p| p.x < 0.6 || p.y < 0.6 || p.x > 99.4 || (p.x - p.y).abs() < 0.6),
            "{outline:?}"
        );
    }

    #[test]
    fn paths_are_kept_with_the_layer_and_old_files_have_none() {
        let mut layer = Layer::plain(LayerId(1), LayerKind::Paint, "Layer 1".to_owned(), None);
        // a layer with no paths writes none, as files did before paths
        let plain = serde_json::to_value(&layer).unwrap();
        assert!(plain.get("paths").is_none(), "{plain}");
        let read: Layer = serde_json::from_value(plain).unwrap();
        assert!(read.paths.is_empty());
        // with a path, it is written and read back as it was
        layer.paths.push(path(true));
        let written = serde_json::to_value(&layer).unwrap();
        let read: Layer = serde_json::from_value(written).unwrap();
        assert_eq!(read.paths, vec![path(true)]);
        // a path a file lists badly (no anchors, a control that isn't a number) is mended, not fatal
        let bad: PenPath = serde_json::from_str(r#"{"id":3,"closed":true}"#).unwrap();
        assert!(!bad.sanitized().usable());
        let nan = PenAnchor { handle_in: [f32::NAN, 0.0], ..PenAnchor::corner(Vec2::new(5.0, 6.0)) }.sanitized();
        assert_eq!(nan.handle_in, [5.0, 6.0]);
    }
}
