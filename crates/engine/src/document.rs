//! The artwork: canvas size, background and layers. Pixels live with the renderer, keyed by
//! [`LayerId`]; this is the structure around them, cheap to clone (undo keeps copies).

use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct LayerId(pub u64);

/// How a layer combines with what is below it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum BlendMode {
    #[default]
    Normal,
    Multiply,
    Darken,
    /// The darker of what is below and the layer laid over it normally, alpha included: it shows
    /// nothing where there is nothing below.
    Shade,
    ColorBurn,
    LinearBurn,
    DarkerColor,
    Lighten,
    Screen,
    ColorDodge,
    Add,
    LighterColor,
    Overlay,
    SoftLight,
    HardLight,
    VividLight,
    LinearLight,
    PinLight,
    HardMix,
    Difference,
    Exclusion,
    Subtract,
    Divide,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

impl BlendMode {
    /// Every mode, in the order the layer panel lists them (grouped: darken, normal, lighten,
    /// contrast, difference, colour).
    pub const ALL: [BlendMode; 27] = [
        BlendMode::Multiply,
        BlendMode::Darken,
        BlendMode::Shade,
        BlendMode::ColorBurn,
        BlendMode::LinearBurn,
        BlendMode::DarkerColor,
        BlendMode::Normal,
        BlendMode::Lighten,
        BlendMode::Screen,
        BlendMode::ColorDodge,
        BlendMode::Add,
        BlendMode::LighterColor,
        BlendMode::Overlay,
        BlendMode::SoftLight,
        BlendMode::HardLight,
        BlendMode::VividLight,
        BlendMode::LinearLight,
        BlendMode::PinLight,
        BlendMode::HardMix,
        BlendMode::Difference,
        BlendMode::Exclusion,
        BlendMode::Subtract,
        BlendMode::Divide,
        BlendMode::Hue,
        BlendMode::Saturation,
        BlendMode::Color,
        BlendMode::Luminosity,
    ];

    /// The highest of the modes' numbers.
    pub const MAX_ID: u32 = 26;

    /// The renderer's number for the mode (stable: shaders switch on it).
    pub fn id(self) -> u32 {
        match self {
            BlendMode::Normal => 0,
            BlendMode::Multiply => 1,
            BlendMode::Darken => 2,
            BlendMode::ColorBurn => 3,
            BlendMode::LinearBurn => 4,
            BlendMode::DarkerColor => 5,
            BlendMode::Lighten => 6,
            BlendMode::Screen => 7,
            BlendMode::ColorDodge => 8,
            BlendMode::Add => 9,
            BlendMode::LighterColor => 10,
            BlendMode::Overlay => 11,
            BlendMode::SoftLight => 12,
            BlendMode::HardLight => 13,
            BlendMode::VividLight => 14,
            BlendMode::LinearLight => 15,
            BlendMode::PinLight => 16,
            BlendMode::HardMix => 17,
            BlendMode::Difference => 18,
            BlendMode::Exclusion => 19,
            BlendMode::Subtract => 20,
            BlendMode::Divide => 21,
            BlendMode::Hue => 22,
            BlendMode::Saturation => 23,
            BlendMode::Color => 24,
            BlendMode::Luminosity => 25,
            BlendMode::Shade => 26,
        }
    }

    pub fn from_id(id: u32) -> Option<BlendMode> {
        BlendMode::ALL.iter().copied().find(|m| m.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            BlendMode::Normal => crate::message!("Normal"),
            BlendMode::Multiply => crate::message!("Multiply"),
            BlendMode::Darken => crate::message!("Darken"),
            BlendMode::Shade => crate::message!("Shade"),
            BlendMode::ColorBurn => crate::message!("Color Burn"),
            BlendMode::LinearBurn => crate::message!("Linear Burn"),
            BlendMode::DarkerColor => crate::message!("Darker Color"),
            BlendMode::Lighten => crate::message!("Lighten"),
            BlendMode::Screen => crate::message!("Screen"),
            BlendMode::ColorDodge => crate::message!("Color Dodge"),
            BlendMode::Add => crate::message!("Add"),
            BlendMode::LighterColor => crate::message!("Lighter Color"),
            BlendMode::Overlay => crate::message!("Overlay"),
            BlendMode::SoftLight => crate::message!("Soft Light"),
            BlendMode::HardLight => crate::message!("Hard Light"),
            BlendMode::VividLight => crate::message!("Vivid Light"),
            BlendMode::LinearLight => crate::message!("Linear Light"),
            BlendMode::PinLight => crate::message!("Pin Light"),
            BlendMode::HardMix => crate::message!("Hard Mix"),
            BlendMode::Difference => crate::message!("Difference"),
            BlendMode::Exclusion => crate::message!("Exclusion"),
            BlendMode::Subtract => crate::message!("Subtract"),
            BlendMode::Divide => crate::message!("Divide"),
            BlendMode::Hue => crate::message!("Hue"),
            BlendMode::Saturation => crate::message!("Saturation"),
            BlendMode::Color => crate::message!("Color"),
            BlendMode::Luminosity => crate::message!("Luminosity"),
        }
    }
}

/// How much a mask's pixel (RGBA, as painted) shows its layer, as a grey byte: its brightness, as
/// the canvas composites it (a colour painted on a mask counts by how light it is).
pub fn mask_grey([r, g, b, _]: [u8; 4]) -> u8 {
    let lit = 299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b);
    u8::try_from((lit + 500) / 1000).unwrap_or(u8::MAX)
}

/// What a layer in the stack is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LayerKind {
    /// Pixels to paint on.
    #[default]
    Paint,
    /// A group: the layers just below it whose parent it is, composited together first.
    Group,
    /// A mask: just above the layer it belongs to (its parent), showing that layer as much as it
    /// is light.
    Mask,
}

/// How lines of text line up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

/// Text a layer holds, still editable: the app draws it into the layer's pixels whenever it
/// changes.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LayerText {
    pub text: String,
    /// The typeface's family and style names.
    pub font: String,
    pub style: String,
    /// Letter height, canvas pixels.
    pub size: f32,
    /// Extra space at the caret between two letters, and between all letters, as a fraction of
    /// the size (within [`TEXT_SPACING_MOST`] either way).
    pub kerning: f32,
    pub tracking: f32,
    /// Extra space between lines, and the letters raised, as a fraction of the size (within
    /// [`text_offset_most`] of it either way).
    pub leading: f32,
    pub baseline: f32,
    pub opacity: f32,
    pub align: TextAlign,
    pub underline: bool,
    pub outline: bool,
    pub strikethrough: bool,
    /// The text's own direction: whether its lines run down in columns rather than across.
    /// A stretch of it can run the other way (see [`TextRun::vertical`]); when every stretch
    /// runs one way this is that way, and when they differ this stays the direction the text
    /// as a whole flows in, the odd stretch standing in it as a column or a row of its own.
    pub vertical: bool,
    pub all_caps: bool,
    /// Character effects (stroke, shadow, glow) and horizontal/vertical scale, as the first
    /// stretch's when the text has runs of its own.
    pub effects: TextEffects,
    /// 0..1 in the document's profile.
    pub color: [f32; 3],
    /// The text box's top left corner, canvas pixels, and how wide it wraps (0: no wrapping).
    pub origin: [f32; 2],
    pub width: f32,
    /// How far the whole text is turned about its box's top left corner, degrees clockwise
    /// (a PSD text layer's transform; 0 for text made here).
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub rotation: f32,
    /// The look of each stretch of the text in turn, covering it all, when it isn't one look
    /// throughout; then the look above is the first stretch's. One look throughout keeps none
    /// (as text was kept before it could have more), the look above being all of it's.
    pub runs: Vec<TextRun>,
    /// How the text lies on the canvas, transformed and still text: its own space (where the
    /// origin, the box and the letters above are laid out) carried onto the canvas by this map,
    /// `[a, b, c, d, e, f]` as [`crate::geom::Affine`] has them. None but the identity for text
    /// only ever moved (a move is the origin's), which isn't written.
    #[serde(skip_serializing_if = "is_identity")]
    pub transform: [f32; 6],
}

/// The map that leaves text where it is laid out.
pub const TEXT_UNMOVED: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// The most a transformed text's map scales or shears it (its linear part's numbers), and moves
/// it, either way.
const TEXT_TURN_MOST: f32 = 1.0e4;
const TEXT_MOVE_MOST: f32 = 1.0e7;
/// The least its map's area scale: text squashed flatter than this is no text to keep.
const TEXT_AREA_LEAST: f32 = 1.0e-8;
/// A map's linear part this near the identity's only moves the text.
const TEXT_UNTURNED: f32 = 1.0e-6;

fn is_identity(m: &[f32; 6]) -> bool {
    *m == TEXT_UNMOVED
}

/// The most kerning and tracking either way, in sizes: five (500%, as the phone's sliders reach).
pub const TEXT_SPACING_MOST: f32 = 5.0;

/// The most leading and raise either way, canvas pixels, for text smaller than it: the phone's
/// sliders reach 500 pixels at any size (a twice-as-wide margin is kept), and text this big or
/// bigger keeps the size itself as its most, as the tablet's sliders reach.
pub const TEXT_OFFSET_MOST_PX: f32 = 1000.0;

/// The most leading or raise either way for text `size` pixels tall, in sizes: a line's extra
/// room stays within [`TEXT_OFFSET_MOST_PX`] or one size, whichever is more, so a line is never
/// further from the next than that and the box no taller than its lines' share of it.
pub fn text_offset_most(size: f32) -> f32 {
    let size = if size.is_finite() { size.clamp(1.0, 4096.0) } else { 64.0 };
    (TEXT_OFFSET_MOST_PX / size).max(1.0)
}

/// `v` within `most` either way; 0 if it is no number.
fn within(v: f32, most: f32) -> f32 {
    if v.is_finite() { v.clamp(-most, most) } else { 0.0 }
}

/// Character effects a stretch of text can carry, as in Photoshop's character panel: a stroke
/// round the letters (its width in canvas pixels, 0 for none, drawn behind the fill so both
/// show; with `outline` on and no width, the old hollow outline), a drop shadow (opacity 0 for
/// none, offset and blur in canvas pixels) and an outer glow (opacity/strength 0 for none,
/// radius in canvas pixels, a true blurred halo, not a stroke). The horizontal and vertical
/// scale stretch the letters (1 is natural, 0.1 to 4).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TextEffects {
    pub scale_x: f32,
    pub scale_y: f32,
    pub stroke_width: f32,
    pub stroke_color: [f32; 3],
    pub shadow_opacity: f32,
    pub shadow_color: [f32; 3],
    pub shadow_dx: f32,
    pub shadow_dy: f32,
    pub shadow_blur: f32,
    pub glow_opacity: f32,
    pub glow_color: [f32; 3],
    pub glow_radius: f32,
    /// OpenType features switched on for these letters, as four-letter tags joined by
    /// commas (`salt,ss01`); empty is the font's defaults. Variation selectors (IVS)
    /// in the text itself need no switch: shaping reads the font's cmap format 14.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub features: String,
}

impl Default for TextEffects {
    fn default() -> Self {
        TextEffects {
            scale_x: 1.0,
            scale_y: 1.0,
            stroke_width: 0.0,
            stroke_color: [0.0; 3],
            shadow_opacity: 0.0,
            shadow_color: [0.0; 3],
            shadow_dx: 4.0,
            shadow_dy: 4.0,
            shadow_blur: 4.0,
            glow_opacity: 0.0,
            glow_color: [1.0, 1.0, 0.0],
            glow_radius: 8.0,
            features: String::new(),
        }
    }
}

impl TextEffects {
    /// The same effects with every number in range.
    pub fn sanitized(mut self) -> TextEffects {
        let scale = |v: f32| if v.is_finite() { v.clamp(0.1, 4.0) } else { 1.0 };
        let px = |v: f32, most: f32| if v.is_finite() { v.clamp(0.0, most) } else { 0.0 };
        let off = |v: f32| if v.is_finite() { v.clamp(-1000.0, 1000.0) } else { 0.0 };
        let alpha = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
        let colour = |c: [f32; 3]| c.map(|v| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 });
        self.scale_x = scale(self.scale_x);
        self.scale_y = scale(self.scale_y);
        self.stroke_width = px(self.stroke_width, 500.0);
        self.stroke_color = colour(self.stroke_color);
        self.shadow_opacity = alpha(self.shadow_opacity);
        self.shadow_color = colour(self.shadow_color);
        self.shadow_dx = off(self.shadow_dx);
        self.shadow_dy = off(self.shadow_dy);
        self.shadow_blur = px(self.shadow_blur, 500.0);
        self.glow_opacity = alpha(self.glow_opacity);
        self.glow_color = colour(self.glow_color);
        self.glow_radius = px(self.glow_radius, 500.0);
        self.features = self.features.split(',')
            .map(str::trim)
            .filter(|t| t.len() == 4 && t.bytes().all(|b| b.is_ascii_alphanumeric()))
            .collect::<Vec<_>>().join(",");
        self
    }
}

/// A stretch of a text layer's characters in a look of its own: its typeface and style, size,
/// spacing, raise, opacity, underline, outline, running down and colour, as [`LayerText`] has
/// them. The alignment and the leading are the whole text's.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TextRun {
    /// How many of the text's characters (Unicode scalar values) it covers.
    pub len: u32,
    pub font: String,
    pub style: String,
    pub size: f32,
    pub kerning: f32,
    pub tracking: f32,
    pub baseline: f32,
    pub opacity: f32,
    pub underline: bool,
    pub outline: bool,
    pub strikethrough: bool,
    pub all_caps: bool,
    /// Whether this stretch runs down in a column. Left out of a file (as every run was
    /// before a stretch could run its own way) it is false; a whole text running down whose
    /// runs all say false is such an old file, and [`LayerText::sanitized`] reads it as the
    /// whole of it running down.
    #[serde(default, skip_serializing_if = "is_false")]
    pub vertical: bool,
    pub color: [f32; 3],
    pub effects: TextEffects,
}

impl Default for TextRun {
    fn default() -> Self {
        LayerText::default().run(0)
    }
}

impl TextRun {
    /// The same look with every number in range.
    pub fn sanitized(mut self) -> TextRun {
        self.size = if self.size.is_finite() { self.size.clamp(1.0, 4096.0) } else { 64.0 };
        self.kerning = within(self.kerning, TEXT_SPACING_MOST);
        self.tracking = within(self.tracking, TEXT_SPACING_MOST);
        self.baseline = within(self.baseline, text_offset_most(self.size));
        self.opacity = if self.opacity.is_finite() { self.opacity.clamp(0.0, 1.0) } else { 1.0 };
        self.color = self.color.map(|c| if c.is_finite() { c.clamp(0.0, 1.0) } else { 0.0 });
        self.effects = std::mem::take(&mut self.effects).sanitized();
        self
    }

    /// Whether `other` looks the same, however long either is.
    pub fn looks_like(&self, other: &TextRun) -> bool {
        TextRun { len: 0, ..self.clone() } == TextRun { len: 0, ..other.clone() }
    }
}

impl Default for LayerText {
    fn default() -> Self {
        LayerText {
            text: String::new(),
            font: String::new(),
            style: String::new(),
            size: 64.0,
            kerning: 0.0,
            tracking: 0.0,
            leading: 0.0,
            baseline: 0.0,
            opacity: 1.0,
            align: TextAlign::Left,
            underline: false,
            outline: false,
            strikethrough: false,
            vertical: false,
            all_caps: false,
            effects: TextEffects::default(),
            color: [0.0; 3],
            origin: [0.0; 2],
            width: 0.0,
            rotation: 0.0,
            runs: Vec::new(),
            transform: TEXT_UNMOVED,
        }
    }
}

impl LayerText {
    /// How its own space lies on the canvas (see [`LayerText::transform`]).
    pub fn matrix(&self) -> crate::geom::Affine {
        let [a, b, c, d, e, f] = self.transform;
        crate::geom::Affine { a, b, c, d, e, f }
    }

    /// The same text carried by `m` too (a canvas map: moved, scaled, turned, sheared or
    /// mirrored), still text; numbers in range as [`LayerText::sanitized`] keeps them.
    pub fn transformed(mut self, m: crate::geom::Affine) -> LayerText {
        let t = self.matrix().then(m);
        self.transform = [t.a, t.b, t.c, t.d, t.e, t.f];
        self.sanitized()
    }

    /// The look above as a stretch `len` characters long.
    pub fn run(&self, len: u32) -> TextRun {
        TextRun {
            len,
            font: self.font.clone(),
            style: self.style.clone(),
            size: self.size,
            kerning: self.kerning,
            tracking: self.tracking,
            baseline: self.baseline,
            opacity: self.opacity,
            underline: self.underline,
            outline: self.outline,
            strikethrough: self.strikethrough,
            all_caps: self.all_caps,
            vertical: self.vertical,
            color: self.color,
            effects: self.effects.clone(),
        }
    }

    /// Each stretch of the text in its look, in order, covering it all: its runs, or one in the
    /// look above when it keeps none (or they don't cover the text).
    pub fn runs(&self) -> Vec<TextRun> {
        let count = self.text.chars().count();
        let covered: usize = self.runs.iter().map(|r| r.len as usize).sum();
        if self.runs.is_empty() || covered != count {
            return vec![self.run(u32::try_from(count).unwrap_or(u32::MAX))];
        }
        // as in [`LayerText::sanitized`]: a whole text running down whose stretches
        // none of them say so is from before a stretch could run its own way
        if self.vertical && self.runs.iter().all(|r| !r.vertical) {
            return self.runs.iter().map(|r| TextRun { vertical: true, ..r.clone() }).collect();
        }
        self.runs.clone()
    }

    /// Sets the look of each stretch of the text in turn (`runs`, covering it): stretches next to
    /// each other that look alike are joined and empty ones dropped, the look above becomes the
    /// first's, and one look throughout keeps none. The text's own direction becomes the
    /// stretches' when they all run one way, and stays as it was when they differ: it is the
    /// direction the text as a whole flows in, the odd stretch standing in it. Runs that don't
    /// cover the text are left out (the look above stays all of it's).
    pub fn set_runs(&mut self, runs: Vec<TextRun>) {
        let count = self.text.chars().count();
        let covered: usize = runs.iter().map(|r| r.len as usize).sum();
        if covered != count {
            self.runs.clear();
            return;
        }
        let mut joined: Vec<TextRun> = Vec::new();
        for run in runs.into_iter().filter(|r| r.len > 0) {
            match joined.last_mut() {
                Some(last) if last.looks_like(&run) => last.len += run.len,
                _ => joined.push(run),
            }
        }
        let flowing_down = self.vertical;
        if let Some(first) = joined.first().cloned() {
            self.set_look(&first);
            // all one way: that is the text's direction; mixed: the flow it had stays
            self.vertical = match joined.iter().map(|r| r.vertical).reduce(|a, b| a && b) {
                Some(true) => true,
                _ if joined.iter().all(|r| !r.vertical) => false,
                _ => flowing_down,
            };
        }
        if joined.len() <= 1 {
            joined.clear();
        }
        self.runs = joined;
    }

    /// The look above becomes `look`'s (its runs as they are).
    pub fn set_look(&mut self, look: &TextRun) {
        self.font = look.font.clone();
        self.style = look.style.clone();
        self.size = look.size;
        self.kerning = look.kerning;
        self.tracking = look.tracking;
        self.baseline = look.baseline;
        self.opacity = look.opacity;
        self.underline = look.underline;
        self.outline = look.outline;
        self.strikethrough = look.strikethrough;
        self.all_caps = look.all_caps;
        self.vertical = look.vertical;
        self.color = look.color;
        self.effects = look.effects.clone();
    }

    /// The same text with every number in range.
    pub fn sanitized(mut self) -> LayerText {
        self.size = if self.size.is_finite() { self.size.clamp(1.0, 4096.0) } else { 64.0 };
        self.kerning = within(self.kerning, TEXT_SPACING_MOST);
        self.tracking = within(self.tracking, TEXT_SPACING_MOST);
        self.leading = within(self.leading, text_offset_most(self.size));
        self.baseline = within(self.baseline, text_offset_most(self.size));
        self.opacity = if self.opacity.is_finite() { self.opacity.clamp(0.0, 1.0) } else { 1.0 };
        self.color = self.color.map(|c| if c.is_finite() { c.clamp(0.0, 1.0) } else { 0.0 });
        self.effects = std::mem::take(&mut self.effects).sanitized();
        self.origin = self.origin.map(|c| if c.is_finite() { c.clamp(-1.0e6, 1.0e6) } else { 0.0 });
        self.width = if self.width.is_finite() { self.width.clamp(0.0, 1.0e6) } else { 0.0 };
        // a map that is no number, or squashes the text flat, leaves it where it is laid out; one
        // that only moves it is kept as its origin moved
        let finite = self.transform.iter().all(|v| v.is_finite());
        let [a, b, c, d, e, f] = self.transform;
        let [a, b, c, d] = [a, b, c, d].map(|v| v.clamp(-TEXT_TURN_MOST, TEXT_TURN_MOST));
        let [e, f] = [e, f].map(|v| v.clamp(-TEXT_MOVE_MOST, TEXT_MOVE_MOST));
        let area = (a * d - b * c).abs();
        let unturned = [a - 1.0, b, c, d - 1.0].iter().all(|v| v.abs() < TEXT_UNTURNED);
        self.transform = if !finite || !area.is_finite() || area < TEXT_AREA_LEAST {
            TEXT_UNMOVED
        } else if unturned {
            let [x, y] = self.origin;
            self.origin = [x + e, y + f].map(|v| if v.is_finite() { v.clamp(-1.0e6, 1.0e6) } else { 0.0 });
            TEXT_UNMOVED
        } else {
            [a, b, c, d, e, f]
        };
        self.text = self.text.chars().take(100_000).collect();
        // (runs that don't cover the text as kept are dropped)
        let mut runs: Vec<TextRun> = std::mem::take(&mut self.runs).into_iter().map(TextRun::sanitized).collect();
        // text running down whose runs none of them say so is from before a stretch could
        // run its own way (an old file, a PSD's whole-text direction): the whole of it runs
        // down, its stretches with it
        if self.vertical && !runs.is_empty() && runs.iter().all(|r| !r.vertical) {
            for run in &mut runs {
                run.vertical = true;
            }
        }
        if !runs.is_empty() {
            self.set_runs(runs);
        }
        self.rotation = if self.rotation.is_finite() { (self.rotation + 180.0).rem_euclid(360.0) - 180.0 } else { 0.0 };
        self
    }

    /// Its look as new text takes it on: the typeface and style, the alignment and whether it
    /// runs down; nothing else (new text is sized by the screen and coloured by the brush).
    pub fn look(&self) -> LayerText {
        LayerText {
            font: self.font.clone(),
            style: self.style.clone(),
            align: self.align,
            vertical: self.vertical,
            ..LayerText::default()
        }
    }

    /// A layer name from the text: its first line, shortened.
    pub fn name(&self) -> Option<String> {
        let line = self.text.lines().map(str::trim).find(|l| !l.is_empty())?;
        Some(line.chars().take(64).collect())
    }
}

/// A layer's mask linked, as a file without the field (from before the chain) has it.
fn mask_linked_default() -> bool {
    true
}

/// Whether `linked` is the linked state a file leaves out.
fn mask_linked_is_default(linked: &bool) -> bool {
    *linked
}

fn is_zero_f32(v: &f32) -> bool {
    *v == 0.0
}

fn is_false(v: &bool) -> bool {
    !*v
}

fn is_true(v: &bool) -> bool {
    *v
}


/// What a fill layer fills with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FillKind {
    #[default]
    Solid,
    Gradient,
    Pattern,
}

/// A fill layer's settings: a solid colour, a two-colour gradient, or a tiled pattern in
/// the two colours. Colours are 0..1 in the document's profile; `angle` is degrees
/// clockwise from pointing right; `scale` is a pattern tile's size in canvas pixels
/// (and a gradient's run as a fraction of the canvas diagonal, 1 = corner to corner).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LayerFill {
    pub kind: FillKind,
    pub color: [f32; 3],
    pub color2: [f32; 3],
    pub angle: f32,
    pub scale: f32,
    /// A built-in pattern (0 checker, 1 dots, 2 stripes, 3 crosshatch).
    pub pattern: u32,
}

impl Default for LayerFill {
    fn default() -> LayerFill {
        LayerFill { kind: FillKind::Solid, color: [0.0; 3], color2: [1.0; 3], angle: 0.0, scale: 64.0, pattern: 0 }
    }
}

impl LayerFill {
    pub fn sanitized(mut self) -> LayerFill {
        let c = |v: [f32; 3]| v.map(|x| if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 });
        self.color = c(self.color);
        self.color2 = c(self.color2);
        self.angle = if self.angle.is_finite() { self.angle.rem_euclid(360.0) } else { 0.0 };
        self.scale = if self.scale.is_finite() { self.scale.clamp(2.0, 4096.0) } else { 64.0 };
        self.pattern = self.pattern.min(3);
        self
    }

    /// The fill drawn over a `width` x `height` canvas: premultiplied RGBA8, opaque.
    pub fn pixels(&self, width: u32, height: u32) -> Vec<u8> {
        let fill = self.sanitized();
        let (w, h) = (width.max(1) as usize, height.max(1) as usize);
        let mut out = vec![0u8; w * h * 4];
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let rad = fill.angle.to_radians();
        let (dx, dy) = (rad.cos(), rad.sin());
        let diag = ((w * w + h * h) as f32).sqrt().max(1.0);
        // a gradient's run: scale 64 (the starting value) is corner to corner
        let run = (diag * fill.scale / 64.0).max(1.0);
        let tile = fill.scale.max(2.0);
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let t = match fill.kind {
                    FillKind::Solid => 0.0,
                    FillKind::Gradient => {
                        let along = (fx - w as f32 / 2.0) * dx + (fy - h as f32 / 2.0) * dy;
                        (along / run + 0.5).clamp(0.0, 1.0)
                    }
                    FillKind::Pattern => {
                        // in the pattern's own turned frame, so angle turns the tile too
                        let (u, v) = (fx * dx + fy * dy, -fx * dy + fy * dx);
                        let (iu, iv) = ((u / tile).floor() as i64, (v / tile).floor() as i64);
                        let (fu, fv) = ((u / tile).fract(), (v / tile).fract());
                        let on = match fill.pattern {
                            1 => (fu - 0.5).powi(2) + (fv - 0.5).powi(2) < 0.09,
                            2 => fu < 0.5,
                            3 => fu < 0.18 || fv < 0.18,
                            _ => (iu + iv).rem_euclid(2) == 0,
                        };
                        if on { 0.0 } else { 1.0 }
                    }
                };
                let i = (y * w + x) * 4;
                for k in 0..3 {
                    out[i + k] = byte(fill.color[k] + (fill.color2[k] - fill.color[k]) * t);
                }
                out[i + 3] = 255;
            }
        }
        out
    }
}

/// A layer's vector mask: the pen paths (kept with the layer, by id) whose insides show
/// it, drawn into its mask layer. `inverted` shows everything but the paths' insides;
/// disabled, the mask shows the layer whole (the paths kept for when it is enabled again).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct VectorMask {
    pub path_ids: Vec<u64>,
    pub inverted: bool,
    #[serde(default = "mask_linked_default", skip_serializing_if = "is_true")]
    pub enabled: bool,
}

impl Default for VectorMask {
    fn default() -> VectorMask {
        VectorMask { path_ids: Vec::new(), inverted: false, enabled: true }
    }
}

impl VectorMask {
    pub fn sanitized(mut self) -> VectorMask {
        self.path_ids.retain(|id| *id != 0);
        self.path_ids.dedup();
        self.path_ids.truncate(crate::penpath::MOST_PATHS);
        self
    }
}

/// One layer's state in a layer comp.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CompState {
    pub layer: LayerId,
    pub visible: bool,
    pub opacity: f32,
    pub blend: BlendMode,
    pub fx: Option<crate::fx::LayerFx>,
}

impl Default for CompState {
    fn default() -> CompState {
        CompState { layer: LayerId(0), visible: true, opacity: 1.0, blend: BlendMode::Normal, fx: None }
    }
}

/// A layer comp: a named set of layers' visibility, opacity, blend mode and effects,
/// applied together (Photoshop's Layer Comps).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LayerComp {
    pub id: u64,
    pub name: String,
    pub states: Vec<CompState>,
}

/// The most layer comps a document keeps.
pub const MOST_COMPS: usize = 64;

/// A layer's default name, kept beside the name itself so the app can show it in whatever
/// language it is in now: `key` is the name's template in the app's source language (a
/// `{0}` in it takes `number`), and the layer shows that template translated until it is
/// renamed (`custom`: the name it was given stands, in any language). Clearing a renamed
/// layer's name takes `custom` off again, back to the default it started with, number and
/// all. Two keys are the app's to resolve rather than translate: `@filter` (a filter
/// layer, named after its filter as the plugin offering it calls it now) and `@plugin`
/// (a plugin kind's layer, named after its kind and its number). The name kept with the
/// layer is the default as last shown, so a build that doesn't know this field (it passes
/// over it) and an export that reads names plainly still get the name as it last stood.
/// A file from before this field has none: its names stand as they are, until the app
/// recognises one as a default in some language and marks it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DefaultName {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u64>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub custom: bool,
}

impl DefaultName {
    /// The default `key` (its `{0}` taking `number`), not renamed away from.
    pub fn new(key: &str, number: Option<u64>) -> DefaultName {
        DefaultName { key: key.to_owned(), number, custom: false }
    }

    /// Whether the layer still shows this default (not a name it was given).
    pub fn showing(&self) -> bool {
        !self.custom
    }
}

/// The default-name keys the engine itself names layers with; the app translates them.
pub const DEFAULT_LAYER: &str = "Layer {0}";
pub const DEFAULT_GROUP: &str = "New group";
pub const DEFAULT_MASK: &str = "Layer Mask";
/// A filter layer's default: its filter's name, as the app resolves it now.
pub const DEFAULT_FILTER: &str = "@filter";
/// A plugin kind layer's default: its kind's name and its number, as the app resolves them.
pub const DEFAULT_PLUGIN: &str = "@plugin";

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Layer {
    pub id: LayerId,
    pub name: String,
    /// Its default name, if it was made with one: shown in the app's language until
    /// renamed (see [`DefaultName`]). Left out of the file while none, so older files
    /// and older builds (which pass over a field they don't know, and show the name as
    /// it last stood) open as they did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_name: Option<DefaultName>,
    pub visible: bool,
    pub opacity: f32,
    pub blend: BlendMode,
    /// Painting only changes pixels that already have alpha.
    pub alpha_lock: bool,
    /// Shown only where the nearest unclipped layer below has alpha.
    pub clipped: bool,
    /// No painting or changes.
    pub locked: bool,
    /// Photoshop's lock image pixels: no painting or pixel changes, but it may move.
    #[serde(default, skip_serializing_if = "is_false")]
    pub image_lock: bool,
    /// Photoshop's lock position: it may be painted on, but not moved or transformed.
    #[serde(default, skip_serializing_if = "is_false")]
    pub position_lock: bool,
    /// What colour fills and automatic selections look at instead of the current layer (one
    /// layer at most).
    #[serde(default)]
    pub reference: bool,
    #[serde(default)]
    pub kind: LayerKind,
    /// A mask's layer, or the group a layer is in.
    #[serde(default)]
    pub parent: Option<LayerId>,
    /// A group shown closed in the layers panel.
    #[serde(default)]
    pub collapsed: bool,
    /// A text layer's text, until its pixels are changed some other way.
    #[serde(default)]
    pub text: Option<LayerText>,
    /// Left out of the gallery's thumbnail, the file's preview and the time-lapse's frames (put
    /// in by a private insert or paste).
    #[serde(default)]
    pub private: bool,
    /// Strokes on it follow the drawing guide (drawing assist).
    #[serde(default)]
    pub assisted: bool,
    /// Whether its mask is linked to it, Photoshop's chain between the two thumbnails: linked,
    /// a transform (or liquify) of either carries the other with it; unlinked, each moves on
    /// its own. Kept on the paint layer (a mask's own copy means nothing; its row reads its
    /// layer's), linked as a mask is added, and left out of the file while linked, so a file
    /// from before the chain opens linked, as its masks always moved.
    #[serde(default = "mask_linked_default", skip_serializing_if = "mask_linked_is_default")]
    pub mask_linked: bool,
    /// A layer of a kind a plugin adds (a vector layer, say): what the plugin keeps for it besides
    /// its pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<PluginLayer>,
    /// A filter layer's filter: it has no paint of its own, and shows what is below it run through
    /// a plugin's filter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<LayerFilter>,
    /// Its Photoshop-style layer effects (the fx panel), none while it never had any: saved with
    /// the artwork, undone with the layer, and left out of the file while none, so older files
    /// and older builds (which pass over a field they don't know) open as they did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fx: Option<crate::fx::LayerFx>,
    /// A smart layer's picture as it was brought in, and where it lies on the canvas: its pixels
    /// are that picture drawn through its transform, drawn again from the original whenever the
    /// transform changes, so scaling or turning it loses nothing. Left out of the file while
    /// none, so older files and older builds (which pass over a field they don't know, and show
    /// the layer's pixels as they are) open as they did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smart: Option<SmartImage>,
    /// Photoshop-style smart filters kept under the layer, in the order they are applied.
    /// They belong to a smart or vector layer when added; rasterizing keeps them (and the
    /// picture they make) rather than silently changing the artwork. Left out of the file
    /// while none, so older files and older builds open as they did (the latter showing the
    /// layer's unfiltered pixels).
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "Vec::is_empty")]
    pub smart_filters: Vec<SmartFilter>,
    /// Numbers plugins keep with the layer, each by the plugin's id (a colour label's, say): saved
    /// and undone with it, gone with it, and kept as they are while their plugin is off or gone.
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "BTreeMap::is_empty")]
    pub marks: BTreeMap<String, i64>,
    /// Pen-tool paths kept with the layer (see [`crate::penpath`]): not paint, and left out of
    /// the file while none, so older files and older builds (which pass over a field they don't
    /// know) open as they did.
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<crate::penpath::PenPath>,
    /// A fill layer's fill (solid colour, gradient or pattern): its pixels are drawn from
    /// this whenever it changes, as a text layer's are from its text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<LayerFill>,
    /// A vector mask: pen paths (by id, kept with this layer) whose inside shows the layer.
    /// Its picture is drawn into the layer's mask whenever a path changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vector_mask: Option<VectorMask>,
    /// Paint a transform moved off the canvas, kept to come back as it is moved in again (with
    /// the setting on; saved in a file of its own, never exported).
    #[serde(skip)]
    pub outside: Option<std::sync::Arc<crate::outside::Paint>>,
}

/// What makes a layer a filter layer: the filter it runs over what is below it, as
/// `<plugin id>.<key>`, and the filter's values, each by its control's key. The layer's own pixels
/// stay empty; its mask, opacity, blend mode and clipping say where and how much the filtered
/// picture shows. With its plugin off or gone it shows nothing, its values kept as they are.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LayerFilter {
    pub filter: String,
    #[serde(default)]
    pub values: BTreeMap<String, f32>,
    /// What an editor of its filter's sets (interface 18), each a list of numbers by its key: a
    /// curve's points (x, y, in 0..1), or a gradient's stops (place, red, green, blue, in 0..1).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tables: BTreeMap<String, Vec<f32>>,
}

/// The most values a filter layer keeps, and the longest key and filter name.
pub const MOST_FILTER_VALUES: usize = 16;
const MOST_FILTER_KEY: usize = 64;
const MOST_FILTER_NAME: usize = 256;
/// The most lists an editor sets on a filter layer, and the most numbers in each.
pub const MOST_FILTER_TABLES: usize = 8;
pub const MOST_TABLE_NUMBERS: usize = 512;

impl LayerFilter {
    /// `filter` with `values`, those that are numbers and of keys short enough, the first so many.
    pub fn new(filter: &str, values: impl IntoIterator<Item = (String, f32)>) -> LayerFilter {
        let mut kept = LayerFilter {
            filter: filter.chars().take(MOST_FILTER_NAME).collect(),
            values: BTreeMap::new(),
            tables: BTreeMap::new(),
        };
        for (key, value) in values {
            kept.set(&key, value);
        }
        kept
    }

    /// Sets value `key`; false, changing nothing, for a value that isn't a number, a key too long,
    /// or a new key past the most kept.
    pub fn set(&mut self, key: &str, value: f32) -> bool {
        let fits = value.is_finite()
            && !key.is_empty()
            && key.len() <= MOST_FILTER_KEY
            && (self.values.contains_key(key) || self.values.len() < MOST_FILTER_VALUES);
        if fits {
            self.values.insert(key.to_owned(), value);
        }
        fits
    }

    /// Value `key`, if it keeps one.
    pub fn value(&self, key: &str) -> Option<f32> {
        self.values.get(key).copied()
    }

    /// Sets list `key` (interface 18); false, changing nothing, for one with a number that isn't
    /// one, too many numbers, a key too long, or a new key past the most kept.
    pub fn set_table(&mut self, key: &str, numbers: &[f32]) -> bool {
        let fits = numbers.iter().all(|n| n.is_finite())
            && numbers.len() <= MOST_TABLE_NUMBERS
            && !key.is_empty()
            && key.len() <= MOST_FILTER_KEY
            && (self.tables.contains_key(key) || self.tables.len() < MOST_FILTER_TABLES);
        if fits {
            self.tables.insert(key.to_owned(), numbers.to_vec());
        }
        fits
    }

    /// List `key`, if it keeps one.
    pub fn table(&self, key: &str) -> Option<&[f32]> {
        self.tables.get(key).map(Vec::as_slice)
    }
}

/// One editable filter kept under a smart or vector layer: the filter it runs, as
/// `<plugin id>.<key>`, whether it shows, and its values by control key. The layer's own
/// pixels stay unfiltered; compositing runs these in order over them. With its plugin off
/// or gone the item is kept and simply does not show, as a filter layer's does.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SmartFilter {
    pub filter: String,
    #[serde(default = "smart_filter_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub values: BTreeMap<String, f32>,
}

fn smart_filter_enabled() -> bool {
    true
}

/// The most smart filters one layer keeps.
pub const MOST_SMART_FILTERS: usize = 16;

impl SmartFilter {
    /// `filter` with `values`, those that are numbers and of keys short enough, the first so many.
    pub fn new(filter: &str, values: impl IntoIterator<Item = (String, f32)>) -> SmartFilter {
        let mut kept = SmartFilter {
            filter: filter.chars().take(MOST_FILTER_NAME).collect(),
            enabled: true,
            values: BTreeMap::new(),
        };
        for (key, value) in values {
            kept.set(&key, value);
        }
        kept
    }

    /// Sets value `key`; false, changing nothing, for a value that isn't a number, a key too
    /// long, or a new key past the most kept.
    pub fn set(&mut self, key: &str, value: f32) -> bool {
        let fits = value.is_finite()
            && !key.is_empty()
            && key.len() <= MOST_FILTER_KEY
            && (self.values.contains_key(key) || self.values.len() < MOST_FILTER_VALUES);
        if fits {
            self.values.insert(key.to_owned(), value);
        }
        fits
    }

    /// Value `key`, if it keeps one.
    pub fn value(&self, key: &str) -> Option<f32> {
        self.values.get(key).copied()
    }

    /// The same filter as a [`LayerFilter`], for the renderer's value and reach reading.
    pub fn as_layer_filter(&self) -> LayerFilter {
        LayerFilter { filter: self.filter.clone(), values: self.values.clone(), tables: BTreeMap::new() }
    }
}

/// The most plugins' marks a layer keeps, and the longest id one goes by.
pub const MOST_MARKS: usize = 16;
const MOST_MARK_OWNER: usize = 256;

/// The most pixels a smart layer's picture keeps, and the longest side: past that a picture
/// brought in is an ordinary layer, its pixels scaled to the canvas as before (the original at
/// that size is more memory than the layer it makes, kept for every undo step that holds it).
pub const MOST_SMART_PIXELS: u64 = 64_000_000;
pub const MOST_SMART_SIDE: u32 = 32_768;

/// How a smart layer's picture is drawn at its transform's size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SmartResample {
    Nearest,
    #[default]
    Bilinear,
    Bicubic,
}

/// What makes a layer a smart layer: a picture as it was brought in (its own size, premultiplied
/// RGBA8) and the affine map `[a, b, c, d, e, f]` taking its pixels' corners to canvas pixels
/// (see [`crate::geom::Affine`]). The layer's pixels are the picture drawn through that map
/// ([`SmartImage::render`]); moving, scaling or turning the layer changes the map and draws them
/// again from the original, so nothing is lost however often it is done, and what lies off the
/// canvas comes back as it is moved in again. The picture itself is saved in a file of its own
/// beside the layer's pixels, never in the document's own file; none while its file hasn't been
/// read yet, or couldn't be (the layer then shows its pixels as they are, and is rasterized
/// rather than drawn again from nothing).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SmartImage {
    pub width: u32,
    pub height: u32,
    pub transform: [f32; 6],
    #[serde(skip)]
    pub pixels: Option<std::sync::Arc<Vec<u8>>>,
}

/// By size and place, never by its pixels: a picture may be tens of megabytes, and a
/// `{:?}` of the layer holding it (a log line, a cache key) must not write it out.
impl std::fmt::Debug for SmartImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SmartImage")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("transform", &self.transform)
            .field("pixels", &self.pixels.as_ref().map(|p| p.len()))
            .finish()
    }
}

impl Default for SmartImage {
    fn default() -> Self {
        SmartImage { width: 0, height: 0, transform: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], pixels: None }
    }
}

impl PartialEq for SmartImage {
    /// The same picture in the same place: the pixels by the copy held, not byte by byte (a
    /// document is compared as layers are chosen, and the picture may be tens of megabytes).
    fn eq(&self, other: &SmartImage) -> bool {
        (self.width, self.height, self.transform) == (other.width, other.height, other.transform)
            && match (&self.pixels, &other.pixels) {
                (None, None) => true,
                (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
                _ => false,
            }
    }
}

impl SmartImage {
    /// A picture `width` × `height` (premultiplied RGBA8) lying on the canvas as `transform`
    /// takes it; none if it is no picture (wrong size, or past what a smart layer keeps), or the
    /// map folds it flat.
    pub fn new(
        width: u32,
        height: u32,
        pixels: Vec<u8>,
        transform: crate::geom::Affine,
    ) -> Option<SmartImage> {
        let smart = SmartImage {
            width,
            height,
            transform: [transform.a, transform.b, transform.c, transform.d, transform.e, transform.f],
            pixels: Some(std::sync::Arc::new(pixels)),
        };
        (smart.is_sound() && smart.has_pixels()).then_some(smart)
    }

    /// A picture brought onto a `canvas_width` × `canvas_height` canvas: centred, and scaled
    /// down to fit when it is larger (never up), as pictures brought in are placed.
    pub fn placed(
        width: u32,
        height: u32,
        pixels: Vec<u8>,
        canvas_width: u32,
        canvas_height: u32,
    ) -> Option<SmartImage> {
        if width == 0 || height == 0 || canvas_width == 0 || canvas_height == 0 {
            return None;
        }
        let scale = (canvas_width as f32 / width as f32).min(canvas_height as f32 / height as f32).min(1.0);
        let transform = crate::geom::Affine {
            a: scale,
            d: scale,
            e: (canvas_width as f32 - width as f32 * scale) / 2.0,
            f: (canvas_height as f32 - height as f32 * scale) / 2.0,
            ..crate::geom::Affine::IDENTITY
        };
        SmartImage::new(width, height, pixels, transform)
    }

    /// Where the picture lies: its pixels' corners to canvas pixels.
    pub fn affine(&self) -> crate::geom::Affine {
        let [a, b, c, d, e, f] = self.transform;
        crate::geom::Affine { a, b, c, d, e, f }
    }

    /// The same picture lying as `transform` takes it (the pixels shared, not copied).
    pub fn with_transform(&self, transform: crate::geom::Affine) -> SmartImage {
        SmartImage {
            transform: [transform.a, transform.b, transform.c, transform.d, transform.e, transform.f],
            ..self.clone()
        }
    }

    /// Whether its size and map are ones a smart layer can hold (as read from a file).
    pub fn is_sound(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.width <= MOST_SMART_SIDE
            && self.height <= MOST_SMART_SIDE
            && u64::from(self.width) * u64::from(self.height) <= MOST_SMART_PIXELS
            && self.affine().is_finite()
            && self.affine().determinant().abs() > 1e-12
    }

    /// Whether it holds its picture, whole.
    pub fn has_pixels(&self) -> bool {
        self.pixels
            .as_ref()
            .is_some_and(|p| p.len() == self.width as usize * self.height as usize * 4)
    }

    /// Its corners on the canvas, top left, top right, bottom right, bottom left.
    pub fn corners(&self) -> [crate::geom::Vec2; 4] {
        let (w, h) = (self.width as f32, self.height as f32);
        let at = |x: f32, y: f32| self.affine().apply(crate::geom::Vec2::new(x, y));
        [at(0.0, 0.0), at(w, 0.0), at(w, h), at(0.0, h)]
    }

    /// The picture drawn on a `canvas_width` × `canvas_height` canvas (premultiplied RGBA8, the
    /// canvas's size, clear where the picture isn't): sampled from the original through its map,
    /// so a picture scaled down and up again is as sharp as it was brought in. Drawn smaller
    /// than half size it is first halved by averaging (again, as needed), so fine detail is
    /// averaged in rather than skipped. None without its pixels, or folded flat.
    pub fn render(&self, canvas_width: u32, canvas_height: u32, resample: SmartResample) -> Option<Vec<u8>> {
        self.render_part(canvas_width, canvas_height, crate::geom::IRect::from_size(canvas_width, canvas_height), resample)
    }

    /// [`SmartImage::render`] of only `rect` of the canvas (premultiplied RGBA8, the
    /// rectangle's size): a transform kept writes only where the picture changed, and
    /// drawing the whole canvas to crop that out of it cost a big canvas's worth of
    /// sampling and a canvas-sized buffer every time a picture was moved.
    pub fn render_part(
        &self,
        canvas_width: u32,
        canvas_height: u32,
        rect: crate::geom::IRect,
        resample: SmartResample,
    ) -> Option<Vec<u8>> {
        let pixels = self.pixels.as_ref().filter(|_| self.has_pixels() && self.is_sound())?;
        let (cw, ch) = (canvas_width as usize, canvas_height as usize);
        if cw == 0 || ch == 0 {
            return None;
        }
        // the picture at a size near the one it is drawn at, when that is much smaller
        let (mut w, mut h) = (self.width as usize, self.height as usize);
        let mut held: std::borrow::Cow<'_, [u8]> = std::borrow::Cow::Borrowed(pixels);
        let mut transform = self.affine();
        if resample != SmartResample::Nearest {
            let scale = transform.a.hypot(transform.b).min(transform.c.hypot(transform.d));
            let mut factor = 1.0f32;
            while scale * factor < 0.5 && factor < 64.0 && (w > 1 || h > 1) {
                let (nw, nh) = (w.div_ceil(2), h.div_ceil(2));
                let mut small = vec![0u8; nw * nh * 4];
                for y in 0..nh {
                    for x in 0..nw {
                        let mut sum = [0u32; 4];
                        let mut count = 0u32;
                        for dy in 0..2 {
                            for dx in 0..2 {
                                let (sx, sy) = (x * 2 + dx, y * 2 + dy);
                                if sx < w && sy < h {
                                    let at = (sy * w + sx) * 4;
                                    for (s, &v) in sum.iter_mut().zip(&held[at..at + 4]) {
                                        *s += u32::from(v);
                                    }
                                    count += 1;
                                }
                            }
                        }
                        let at = (y * nw + x) * 4;
                        for (out, s) in small[at..at + 4].iter_mut().zip(sum) {
                            *out = ((s + count / 2) / count.max(1)) as u8;
                        }
                    }
                }
                held = std::borrow::Cow::Owned(small);
                (w, h) = (nw, nh);
                factor *= 2.0;
                transform = crate::geom::Affine::scale(factor).then(self.affine());
            }
        }
        let back = transform.inverse()?;
        // where it can show: its corners' box, a pixel or two to spare for the sampling's reach
        let corners = [(0.0, 0.0), (w as f32, 0.0), (w as f32, h as f32), (0.0, h as f32)]
            .map(|(x, y)| transform.apply(crate::geom::Vec2::new(x, y)));
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for c in corners {
            x0 = x0.min(c.x);
            y0 = y0.min(c.y);
            x1 = x1.max(c.x);
            y1 = y1.max(c.y);
        }
        let rect = rect.intersect(crate::geom::IRect::from_size(canvas_width, canvas_height));
        let clamp_x = |v: f32| v.clamp(rect.x0 as f32, rect.x1 as f32) as usize;
        let clamp_y = |v: f32| v.clamp(rect.y0 as f32, rect.y1 as f32) as usize;
        let (x0, y0) = (clamp_x(x0.floor() - 2.0), clamp_y(y0.floor() - 2.0));
        let (x1, y1) = (clamp_x(x1.ceil() + 2.0), clamp_y(y1.ceil() + 2.0));
        let (rw, rh) = (rect.width() as usize, rect.height() as usize);
        let mut out = vec![0u8; rw * rh * 4];
        if x0 >= x1 || y0 >= y1 {
            return Some(out);
        }
        let source: &[u8] = &held;
        let sample = |x: i64, y: i64| -> [f32; 4] {
            if x < 0 || y < 0 || x >= w as i64 || y >= h as i64 {
                return [0.0; 4];
            }
            let at = (y as usize * w + x as usize) * 4;
            source[at..at + 4].iter().map(|&v| f32::from(v)).collect::<Vec<_>>().try_into().unwrap_or([0.0; 4])
        };
        let rows: Vec<usize> = (y0..y1).collect();
        let drawn = crate::par::side_by_side(&rows, |&y| {
            let mut row = vec![0u8; (x1 - x0) * 4];
            for x in x0..x1 {
                let at = back.apply(crate::geom::Vec2::new(x as f32 + 0.5, y as f32 + 0.5));
                // in the picture's pixel centres' terms: (0, 0) is its first pixel's middle
                let (u, v) = (at.x - 0.5, at.y - 0.5);
                let px: [f32; 4] = match resample {
                    SmartResample::Nearest => sample(u.round() as i64, v.round() as i64),
                    SmartResample::Bilinear => {
                        let (ix, iy) = (u.floor(), v.floor());
                        let (fx, fy) = (u - ix, v - iy);
                        let (ix, iy) = (ix as i64, iy as i64);
                        let mut sum = [0.0f32; 4];
                        for (dx, wx) in [(0, 1.0 - fx), (1, fx)] {
                            for (dy, wy) in [(0, 1.0 - fy), (1, fy)] {
                                let p = sample(ix + dx, iy + dy);
                                for (s, c) in sum.iter_mut().zip(p) {
                                    *s += c * wx * wy;
                                }
                            }
                        }
                        sum
                    }
                    SmartResample::Bicubic => {
                        // Catmull-Rom, as the transform's bicubic is
                        let weights = |t: f32| {
                            let (t2, t3) = (t * t, t * t * t);
                            [
                                -0.5 * t + t2 - 0.5 * t3,
                                1.0 - 2.5 * t2 + 1.5 * t3,
                                0.5 * t + 2.0 * t2 - 1.5 * t3,
                                -0.5 * t2 + 0.5 * t3,
                            ]
                        };
                        let (ix, iy) = (u.floor(), v.floor());
                        let (wx, wy) = (weights(u - ix), weights(v - iy));
                        let (ix, iy) = (ix as i64, iy as i64);
                        let mut sum = [0.0f32; 4];
                        for (dy, wy) in wy.iter().enumerate() {
                            for (dx, wx) in wx.iter().enumerate() {
                                let p = sample(ix + dx as i64 - 1, iy + dy as i64 - 1);
                                for (s, c) in sum.iter_mut().zip(p) {
                                    *s += c * wx * wy;
                                }
                            }
                        }
                        sum
                    }
                };
                let a = px[3].clamp(0.0, 255.0);
                let at = (x - x0) * 4;
                for (out, c) in row[at..at + 4].iter_mut().zip(px) {
                    // premultiplied, as layers hold it: no colour past its alpha (bicubic overshoots)
                    *out = c.clamp(0.0, a).round() as u8;
                }
                row[at + 3] = a.round() as u8;
            }
            row
        });
        for (y, row) in rows.iter().zip(drawn) {
            if let Some(row) = row {
                let at = ((y - rect.y0 as usize) * rw + (x0 - rect.x0 as usize)) * 4;
                out[at..at + row.len()].copy_from_slice(&row);
            }
        }
        Some(out)
    }
}

/// What makes a layer one of a kind a plugin adds: the kind, and the plugin's data for it. The app
/// paints, shows and saves the layer's pixels as any layer's; the data is the plugin's (the items it
/// keeps, say), held here so that undoing a change to the layers brings it back with them, and saved
/// in a file of its own beside the layer's pixels.
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PluginLayer {
    /// `<plugin id>.<key>`, as the plugin's manifest names the kind.
    pub kind: String,
    /// The plugin's data as last kept; none while it has none yet (a new layer), or its file
    /// couldn't be read. Never in the document's own file.
    #[serde(skip)]
    pub data: Option<std::sync::Arc<Vec<u8>>>,
}

/// By kind and size, never by its data, as [`SmartImage`]'s.
impl std::fmt::Debug for PluginLayer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluginLayer")
            .field("kind", &self.kind)
            .field("data", &self.data.as_ref().map(|d| d.len()))
            .finish()
    }
}

impl Layer {
    /// A layer of `kind` as new ones are: shown, opaque, normal, nothing else set.
    pub(crate) fn plain(id: LayerId, kind: LayerKind, name: String, parent: Option<LayerId>) -> Layer {
        Layer {
            id,
            name,
            default_name: None,
            visible: true,
            opacity: 1.0,
            blend: BlendMode::Normal,
            alpha_lock: false,
            clipped: false,
            locked: false,
            image_lock: false,
            position_lock: false,
            reference: false,
            kind,
            parent,
            collapsed: false,
            text: None,
            private: false,
            assisted: false,
            mask_linked: true,
            plugin: None,
            filter: None,
            fx: None,
            smart: None,
            smart_filters: Vec::new(),
            marks: BTreeMap::new(),
            paths: Vec::new(),
            fill: None,
            vector_mask: None,
            outside: None,
        }
    }

    /// The number plugin `owner` keeps with it: 0 for none.
    pub fn mark(&self, owner: &str) -> i64 {
        self.marks.get(owner).copied().unwrap_or(0)
    }

    /// Whether its pixels are drawn from what it holds besides them (its text, a plugin's items,
    /// or a smart layer's picture), or it has none (a filter layer): only that changes them, so
    /// edits to its pixels alone (a fill, an adjustment) wait until it is rasterized. A transform
    /// is the exception for a smart layer: it moves the picture's transform and the pixels are
    /// drawn again from the original (see the core's transform).
    pub fn drawn_from_data(&self) -> bool {
        self.text.is_some() || self.plugin.is_some() || self.filter.is_some() || self.smart.is_some() || self.fill.is_some()
    }

    /// A group as groups are made (normal, fully opaque): its members blend with what is below
    /// it as they would ungrouped. A group given another mode or opacity (by Layer Opacity or a
    /// file) is composited on its own first, then blended.
    pub fn passes_through(&self) -> bool {
        self.kind == LayerKind::Group && self.blend == BlendMode::Normal && self.opacity >= 1.0
    }
}

/// Why a change to a layer would go unseen (see [`Document::unseen`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unseen {
    /// Its own box is off.
    Itself,
    /// A mask whose layer is hidden.
    MaskLayer,
    /// A group it is in is hidden.
    Group,
    /// A group with something hidden in it (a layer, a group or a mask, at any depth).
    Inside,
    /// Left out while another layer is shown alone, and so is every layer picked with it.
    Solo,
}

/// Largest canvas edge, pixels.
pub const MAX_CANVAS_EDGE: u32 = 16384;

/// The largest edge a new canvas or a crop may have here: [`MAX_CANVAS_EDGE`], or the GPU's
/// largest texture where that is less (set as its device is made).
static EDGE_MOST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(MAX_CANVAS_EDGE);

/// The largest edge a new canvas or a crop may have on this device, pixels (a canvas opened from
/// a file is as large as it is, and a GPU that can't hold it refuses it).
pub fn canvas_edge_most() -> u32 {
    EDGE_MOST.load(std::sync::atomic::Ordering::Relaxed)
}

/// The GPU's textures are at most `side` pixels a side: new canvases and crops keep within it.
pub fn set_gpu_texture_most(side: u32) {
    EDGE_MOST.store(side.clamp(1, MAX_CANVAS_EDGE), std::sync::atomic::Ordering::Relaxed);
}

/// Memory the layers' pixels may take unless the device says otherwise, bytes.
pub const LAYER_BUDGET: u64 = 2 * 1024 * 1024 * 1024;

/// Memory the layers' pixels may take on this device, bytes: it sets how many layers a canvas
/// holds.
static BUDGET: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(LAYER_BUDGET);

/// The most layers with pixels any canvas holds, however much memory there is: past that the
/// layers list and each save grow slow for little use.
pub const MOST_LAYERS: usize = 1000;

/// Layers' worth of the budget kept back for the canvas's own work (the composite, a stroke, a
/// layer being changed), as the original keeps four.
const LAYERS_KEPT_BACK: u64 = 4;

/// How many layers with pixels a canvas `width` × `height` holds on this device: what the budget
/// holds once four layers' worth are kept back, at most [`MOST_LAYERS`], one at least.
pub fn layer_cap_for(width: u32, height: u32) -> usize {
    layer_cap_within(BUDGET.load(std::sync::atomic::Ordering::Relaxed), width, height)
}

/// How many layers with pixels a canvas `width` × `height` holds when they may take `budget`
/// bytes: [`layer_room_within`], at most [`MOST_LAYERS`], one at least.
pub fn layer_cap_within(budget: u64, width: u32, height: u32) -> usize {
    layer_room_within(budget, width, height).clamp(1, MOST_LAYERS)
}

/// The layers of a canvas `width` × `height` that `budget` bytes hold once four layers' worth are
/// kept back for the canvas's own work: none when it can't hold even those, so that a canvas this
/// size can't be worked on with the memory there is.
pub fn layer_room_within(budget: u64, width: u32, height: u32) -> usize {
    let bytes = (u64::from(width) * u64::from(height) * 4).max(1);
    let room = budget.saturating_sub(bytes.saturating_mul(LAYERS_KEPT_BACK));
    usize::try_from(room / bytes).unwrap_or(usize::MAX)
}

/// [`layer_room_within`] this device's budget.
pub fn layer_room_for(width: u32, height: u32) -> usize {
    layer_room_within(BUDGET.load(std::sync::atomic::Ordering::Relaxed), width, height)
}

/// The memory layers may take on this device, bytes.
pub fn layer_budget() -> u64 {
    BUDGET.load(std::sync::atomic::Ordering::Relaxed)
}

/// Sets the memory layers may take on this device (256 MiB to 64 GiB).
pub fn set_layer_budget(bytes: u64) {
    BUDGET.store(bytes.clamp(256 << 20, 64 << 30), std::sync::atomic::Ordering::Relaxed);
}

/// Where layers brought into a document go ([`Document::insert_copies`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landing {
    /// Above the current layer (with its mask) or group, in the same group, as a new layer goes.
    AboveCurrent,
    /// At the top of the stack, in no group.
    Top,
    /// Where rows let go in the layers panel go ([`Place`]).
    Row(Place),
}

/// Where rows dragged in the layers panel land, by the rows they were let go by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Just above `id`'s row (over its mask), in the group it is in.
    Above(LayerId),
    /// Just below `id`'s row (under everything in it, for a group), in the group it is in.
    Below(LayerId),
    /// At the bottom of the stack, in no group.
    Bottom,
    /// Onto `id`'s row: into a group at its top; with a layer, both go in a new group where it
    /// was, the rows let go on top.
    Onto(LayerId),
}

/// The most custom pattern pictures a document keeps, the longest side of one, and the most
/// pixels in one: a pattern is a tile, and past this it is more memory than the effect it
/// fills (a bigger picture brought in is halved to fit, as the panel's import does).
pub const MOST_FX_PATTERNS: usize = 64;
pub const MOST_FX_PATTERN_SIDE: u32 = 4096;
pub const MOST_FX_PATTERN_PIXELS: u64 = 16_000_000;

/// A custom pattern picture a layer effect tiles (pattern overlay, a pattern-filled stroke,
/// the bevel's texture): its name, its size, and its premultiplied RGBA8 pixels. It is kept
/// with the document, not the layer, under a stable id taken from its pixels (the same
/// picture brought in twice, or used by many layers, is kept once), and saved in a file of
/// its own beside the artwork (`patterns/<id>.png`), never in the document's own file: the
/// pixels are none while that file hasn't been read yet, or couldn't be (the effect then
/// draws its procedural pattern, as an old file does).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct FxPattern {
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    #[serde(skip)]
    pub pixels: Option<std::sync::Arc<Vec<u8>>>,
}

impl Default for FxPattern {
    fn default() -> Self {
        FxPattern { id: String::new(), name: String::new(), width: 0, height: 0, pixels: None }
    }
}

impl PartialEq for FxPattern {
    /// The same picture under the same name: the pixels by the copy held, not byte by byte
    /// (as a smart layer's picture is compared).
    fn eq(&self, other: &FxPattern) -> bool {
        (self.id.as_str(), self.name.as_str(), self.width, self.height)
            == (other.id.as_str(), other.name.as_str(), other.width, other.height)
            && match (&self.pixels, &other.pixels) {
                (None, None) => true,
                (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
                _ => false,
            }
    }
}

impl FxPattern {
    /// A pattern picture `width` × `height` (premultiplied RGBA8) named `name`, under the id
    /// its pixels make; none if it is no picture (wrong size, or past what a pattern keeps).
    pub fn new(name: &str, width: u32, height: u32, pixels: Vec<u8>) -> Option<FxPattern> {
        let pattern = FxPattern {
            id: fx_pattern_id(width, height, &pixels),
            name: name.trim().chars().take(256).collect(),
            width,
            height,
            pixels: Some(std::sync::Arc::new(pixels)),
        };
        (pattern.is_sound() && pattern.has_pixels()).then_some(pattern)
    }

    /// Whether its size and id are ones a pattern can hold (as read from a file: the id is
    /// also its file's name beside the artwork, so only plain characters stand).
    pub fn is_sound(&self) -> bool {
        !self.id.is_empty()
            && self.id.len() <= 128
            && self.id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            && self.width > 0
            && self.height > 0
            && self.width <= MOST_FX_PATTERN_SIDE
            && self.height <= MOST_FX_PATTERN_SIDE
            && u64::from(self.width) * u64::from(self.height) <= MOST_FX_PATTERN_PIXELS
    }

    /// Whether it holds its picture, whole.
    pub fn has_pixels(&self) -> bool {
        self.pixels
            .as_ref()
            .is_some_and(|p| p.len() == self.width as usize * self.height as usize * 4)
    }

    /// Its picture at canvas pixel (`x`, `y`) tiled, turned by `angle_deg`, scaled by
    /// `scale` (1 is the picture's own size) and shifted by the phase, as straight RGBA
    /// 0..1: what a CPU renderer lays down where the GPU samples the pattern's texture.
    /// None without its pixels.
    pub fn sample(
        &self,
        x: f32,
        y: f32,
        scale: f32,
        angle_deg: f32,
        phase_x: f32,
        phase_y: f32,
    ) -> Option<[f32; 4]> {
        let pixels = self.pixels.as_ref().filter(|_| self.has_pixels())?;
        let (w, h) = (self.width as f32, self.height as f32);
        let scale = scale.clamp(0.01, 10.0);
        let a = angle_deg.to_radians();
        let (sin, cos) = a.sin_cos();
        let (dx, dy) = ((x - phase_x) / scale, (y - phase_y) / scale);
        // half a texel back, so a texel's middle is where the GPU's filtered sampling
        // finds it (its centres at half-texel places)
        let u = (dx * cos + dy * sin).rem_euclid(w) - 0.5;
        let v = (-dx * sin + dy * cos).rem_euclid(h) - 0.5;
        // bilinear over the tile, wrapping at its edges as the GPU's repeat sampling does
        let (x0, y0) = (u.floor(), v.floor());
        let (fx, fy) = (u - x0, v - y0);
        let at = |ix: f32, iy: f32| {
            let ix = (ix as i64).rem_euclid(self.width as i64) as usize;
            let iy = (iy as i64).rem_euclid(self.height as i64) as usize;
            let i = (iy * self.width as usize + ix) * 4;
            [0, 1, 2, 3].map(|k| f32::from(pixels[i + k]) / 255.0)
        };
        let (a, b, c, d) = (at(x0, y0), at(x0 + 1.0, y0), at(x0, y0 + 1.0), at(x0 + 1.0, y0 + 1.0));
        let mut premultiplied = [0.0; 4];
        for k in 0..4 {
            premultiplied[k] =
                (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy;
        }
        let alpha = premultiplied[3];
        Some(if alpha > 0.0 {
            [
                (premultiplied[0] / alpha).clamp(0.0, 1.0),
                (premultiplied[1] / alpha).clamp(0.0, 1.0),
                (premultiplied[2] / alpha).clamp(0.0, 1.0),
                alpha,
            ]
        } else {
            [0.0; 4]
        })
    }
}

/// The stable id a pattern picture's size and pixels make: the same picture, however often
/// it is brought in and whichever layer uses it, is the one pattern kept with the document.
pub fn fx_pattern_id(width: u32, height: u32, pixels: &[u8]) -> String {
    // FNV-1a over the size and the pixels, twice with the words turned, for 128 bits of it
    let hash = |seed: u64| {
        let mut h = seed;
        for v in [width, height] {
            for b in v.to_le_bytes() {
                h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01B3);
            }
        }
        let (words, rest) = pixels.as_chunks::<8>();
        for w in words {
            h = (h ^ u64::from_le_bytes(*w)).wrapping_mul(0x0000_0100_0000_01B3).rotate_left(29);
        }
        for &b in rest {
            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01B3);
        }
        h
    };
    format!("pat-{:016x}{:016x}", hash(0xCBF2_9CE4_8422_2325), hash(0x8422_2325_CBF2_9CE4))
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Document {
    width: u32,
    height: u32,
    /// Background colour, 0..1 in the document's profile.
    pub background: [f32; 3],
    pub background_visible: bool,
    /// Bottom layer first.
    #[serde(deserialize_with = "readable_layers")]
    layers: Vec<Layer>,
    current: LayerId,
    /// Layers picked to act on together with the current one (in the layers panel); not saved.
    #[serde(skip)]
    picked: Vec<LayerId>,
    next_id: u64,
    /// The drawing guide over the canvas.
    #[serde(default, deserialize_with = "or_default")]
    pub guide: crate::guide::Guide,
    /// Dots per inch, for the canvas's printed size and in files that carry one.
    #[serde(default = "default_dpi")]
    pub dpi: f32,
    /// Animation Assist's settings while it is on.
    #[serde(default, deserialize_with = "or_default")]
    pub animation: Option<crate::animation::Animation>,
    /// The colour profile its pixels and colours are in.
    #[serde(default, deserialize_with = "or_default")]
    pub profile: crate::profile::Profile,
    /// A profile of its own: an RGB one its pixels and colours are in, or a CMYK one its colours
    /// print to (its pixels then in Display P3, shown as the press would print them). None for the
    /// built-in profiles.
    #[serde(default, deserialize_with = "crate::cms::lenient", skip_serializing_if = "Option::is_none")]
    pub icc: Option<crate::cms::CanvasIcc>,
    /// The layer shown alone, the others left out of the picture (solo visibility).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solo: Option<LayerId>,
    /// The look of the text last edited (see [`LayerText::look`]), which new text starts with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_style: Option<LayerText>,
    /// How far (quarter turns clockwise, 0..3) the screen was turned from upright when the canvas
    /// was made: a canvas made with the screen on its side, kept as the screen held upright keeps
    /// it, is shown turned so. Its brushes' shapes and moving grains fixed to the canvas lie as
    /// that upright screen has them, turned with it (see `StrokeBuilder::on_canvas_made_turned`).
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "is_upright")]
    pub made_turns: u8,
    /// The custom pattern pictures its layers' effects tile (see [`FxPattern`]), each once
    /// however many layers use it; left out of the file while none, so older files and older
    /// builds (which pass over a field they don't know, and draw the procedural patterns)
    /// open as they did.
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "Vec::is_empty")]
    pub patterns: Vec<FxPattern>,
    /// Layer comps: named sets of layer states (see [`LayerComp`]).
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "Vec::is_empty")]
    pub comps: Vec<LayerComp>,
    /// What new layers, groups and masks are called, as the app's language has them (the layer
    /// name a template with `{0}` for its number); not kept in the file, the names themselves are.
    #[serde(skip, default = "default_names")]
    names: [String; 3],
}

/// A new document's layer, group and mask names before the app says them in its language.
fn default_names() -> [String; 3] {
    ["Layer {0}".to_owned(), "New group".to_owned(), "Layer Mask".to_owned()]
}

/// Whether a canvas was made with the screen upright (see [`Document::made_turns`]).
fn is_upright(turns: &u8) -> bool {
    turns.is_multiple_of(4)
}

/// The layers a file lists, as many as can be read: in a damaged file a layer with fields that
/// can't be read keeps those that can ([`readable_layer`]), and one whose id can't be is left out,
/// rather than the artwork failing to open (the repair mends what that leaves).
fn readable_layers<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Layer>, D::Error> {
    let entries: Vec<serde_json::Value> = serde::Deserialize::deserialize(d)?;
    Ok(entries.into_iter().filter_map(readable_layer).collect())
}

/// A layer as a file lists it; if some of its fields can't be read, it keeps those that can and
/// the rest as a new layer has them, so long as its id (which ties it to its pixels) can be.
fn readable_layer(entry: serde_json::Value) -> Option<Layer> {
    if let Ok(layer) = serde_json::from_value::<Layer>(entry.clone()) {
        return Some(layer);
    }
    let serde_json::Value::Object(fields) = entry else { return None };
    let id: LayerId = serde_json::from_value(fields.get("id")?.clone()).ok()?;
    let mut layer = serde_json::to_value(Layer::plain(id, LayerKind::Paint, "Layer".to_owned(), None)).ok()?;
    for (key, value) in fields {
        let mut tried = layer.clone();
        if let Some(o) = tried.as_object_mut() {
            o.insert(key, value);
        }
        if serde_json::from_value::<Layer>(tried.clone()).is_ok() {
            layer = tried;
        }
    }
    serde_json::from_value(layer).ok()
}

/// A setting as a file keeps it, or its default if it can't be read (the artwork opens without
/// it).
pub fn or_default<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned + Default,
{
    let v: serde_json::Value = serde::Deserialize::deserialize(d)?;
    Ok(serde_json::from_value(v).unwrap_or_default())
}

/// A document's profile settings apart from it.
struct ProfileSettings {
    profile: crate::profile::Profile,
    icc: Option<crate::cms::CanvasIcc>,
}

impl ProfileSettings {
    fn rgb_profile(&self) -> std::sync::Arc<crate::cms::IccProfile> {
        match &self.icc {
            Some(i) if i.0.space == crate::cms::Space::Rgb => i.0.clone(),
            // a CMYK canvas's pixels are in Display P3
            Some(_) => crate::cms::builtin(crate::profile::Profile::DisplayP3),
            None => crate::cms::builtin(self.profile),
        }
    }
}

fn default_dpi() -> f32 {
    crate::formats::DPI as f32
}

impl Document {
    /// A canvas of `width` × `height` pixels (each clamped to 1..=[`MAX_CANVAS_EDGE`]) with a white
    /// background and one empty layer.
    pub fn new(width: u32, height: u32) -> Document {
        let mut doc = Document {
            width: width.clamp(1, MAX_CANVAS_EDGE),
            height: height.clamp(1, MAX_CANVAS_EDGE),
            background: [1.0, 1.0, 1.0],
            background_visible: true,
            layers: Vec::new(),
            current: LayerId(0),
            picked: Vec::new(),
            next_id: 1,
            guide: crate::guide::Guide::new(width.clamp(1, MAX_CANVAS_EDGE), height.clamp(1, MAX_CANVAS_EDGE)),
            dpi: default_dpi(),
            animation: None,
            profile: crate::profile::Profile::Srgb,
            icc: None,
            solo: None,
            text_style: None,
            made_turns: 0,
            patterns: Vec::new(),
            comps: Vec::new(),
            names: default_names(),
        };
        doc.add_layer();
        doc
    }

    /// What new layers (a template with `{0}` for the number), groups and masks are called, in
    /// the app's language. What is already named keeps its name.
    pub fn set_default_names(&mut self, layer: &str, group: &str, mask: &str) {
        self.names = [layer.to_owned(), group.to_owned(), mask.to_owned()];
        // layers still showing one of these defaults show it in this language now:
        // the name kept with each follows, so a plain read of it (an export, an older
        // build) gets the name as it stands. A renamed layer keeps its name.
        for l in &mut self.layers {
            let Some(default) = l.default_name.as_ref().filter(|d| d.showing()) else { continue };
            let shown = match default.key.as_str() {
                DEFAULT_LAYER => Some(self.names[0].replace("{0}", &default.number.unwrap_or(1).to_string())),
                DEFAULT_GROUP => Some(self.names[1].clone()),
                DEFAULT_MASK => Some(self.names[2].clone()),
                _ => None,
            };
            if let Some(shown) = shown {
                l.name = shown;
            }
        }
    }

    /// Layer `id` named by the default `key` (its `{0}` taking `number`), showing
    /// `shown` (that default in the app's language now) until renamed; false if there
    /// is no such layer. How the app names a layer it makes with a default of its own
    /// (a frame, a fill, an inserted picture...), where [`Document::rename`] would
    /// make the name a given one, standing in any language.
    pub fn set_default_name(&mut self, id: LayerId, key: &str, number: Option<u64>, shown: &str) -> bool {
        self.layer_mut(id)
            .map(|l| {
                l.name = shown.chars().take(256).collect();
                l.default_name = Some(DefaultName::new(key, number));
            })
            .is_some()
    }

    /// A canvas of `width` × `height` pixels holding `layers` (bottom first), `current` chosen if
    /// it is one of them; what doesn't fit the rules (masks away from their layers, parents that
    /// aren't groups...) is put right as [`Document::repaired`] does. With no layers it has one.
    pub fn from_layers(width: u32, height: u32, layers: Vec<Layer>, current: LayerId) -> Document {
        let mut doc = Document::new(width, height);
        if layers.is_empty() {
            return doc;
        }
        doc.layers = layers;
        let mut doc = doc.repaired();
        let first = doc.layers.iter().find(|l| l.kind == LayerKind::Paint).map(|l| l.id);
        doc.current = if doc.layer(current).is_some_and(|l| l.kind == LayerKind::Paint) {
            current
        } else {
            first.unwrap_or(current)
        };
        doc
    }

    /// Takes on `other`'s layer numbering where it has gone further, so that no id it handed out
    /// is handed out again here (this document put back in its place by undo, or made to follow
    /// another's layers): a canvas may still hold pixels for that id.
    pub fn keep_ids_from(&mut self, other: &Document) {
        self.next_id = self.next_id.max(other.next_id);
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    /// How many layers with pixels (paint layers and masks) a canvas this size holds.
    pub fn layer_cap(&self) -> usize {
        layer_cap_for(self.width, self.height)
    }

    /// Whether `more` more layers with pixels fit under [`Document::layer_cap`].
    pub fn has_room(&self, more: usize) -> bool {
        self.pixel_layer_ids().count() + more <= self.layer_cap()
    }

    /// The same document on a canvas of `width` × `height` (each clamped to
    /// 1..=[`MAX_CANVAS_EDGE`]); the drawing guide is centred on it again.
    pub fn resized(&self, width: u32, height: u32) -> Document {
        let mut d = self.clone();
        d.width = width.clamp(1, MAX_CANVAS_EDGE);
        d.height = height.clamp(1, MAX_CANVAS_EDGE);
        d.guide.centre = [d.width as f32 / 2.0, d.height as f32 / 2.0];
        d.guide.vanishing.clear();
        // (paint kept off the canvas is cut off with the rest outside the new canvas)
        for layer in &mut d.layers {
            layer.outside = None;
        }
        d
    }

    /// The same document on the canvas `crop` makes: its size, the drawing guide (every kind's
    /// centre, turn, grid size and vanishing points) moved with the picture as the layers are, so
    /// it stays where it was on the picture.
    pub fn cropped(&self, crop: &crate::crop::Crop) -> Document {
        let mut d = self.resized(crop.width, crop.height);
        if let Some(to_new) = crop.to_old.inverse() {
            d.guide = self.guide.clone();
            d.guide.follow(to_new);
            // a smart layer's picture moves with the canvas, as the guide does: drawn again from
            // the original at its new place, what the crop cut off still in the picture
            for layer in &mut d.layers {
                if let Some(smart) = &mut layer.smart {
                    *smart = smart.with_transform(smart.affine().then(to_new));
                }
            }
        } else {
            for layer in &mut d.layers {
                layer.smart = None;
            }
        }
        d
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// Puts the document in built-in profile `profile` with profile `icc` of its own (see
    /// [`Document::icc`]), nothing turned: its colours keep their numbers in it.
    pub fn assign_profile(&mut self, profile: crate::profile::Profile, icc: Option<crate::cms::CanvasIcc>) {
        self.profile = profile;
        self.icc = icc;
    }

    /// Puts the document in profile `to`, its background and text colours turned into it so they
    /// look the same (the layers' pixels are the renderer's).
    pub fn change_profile(&mut self, to: crate::profile::Profile) {
        self.change_to(to, None);
    }

    /// Puts the document in built-in profile `profile` with profile `icc` of its own (see
    /// [`Document::icc`]), its background and text colours turned into the RGB profile its pixels
    /// are then in.
    pub fn change_to(&mut self, profile: crate::profile::Profile, icc: Option<crate::cms::CanvasIcc>) {
        // between built-in profiles: their matrices, exactly
        if self.icc.is_none() && icc.is_none() {
            let from = self.profile;
            self.background = from.convert(self.background, profile);
            for text in self.layers.iter_mut().filter_map(|l| l.text.as_mut()) {
                text.color = from.convert(text.color, profile);
            }
            self.profile = profile;
            return;
        }
        let from = self.rgb_profile();
        let mut next = self.clone_settings();
        next.profile = profile;
        next.icc = icc;
        let to = next.rgb_profile();
        let turn = |c: [f32; 3]| -> [f32; 3] {
            let v = from.convert(&c.map(f64::from), &to);
            [0, 1, 2].map(|k| v.get(k).copied().unwrap_or(0.0) as f32)
        };
        if !std::sync::Arc::ptr_eq(&from, &to) && from != to {
            self.background = turn(self.background);
            for text in self.layers.iter_mut().filter_map(|l| l.text.as_mut()) {
                text.color = turn(text.color);
            }
        }
        self.profile = next.profile;
        self.icc = next.icc;
    }

    /// Just the profile settings, to ask what profile they make.
    fn clone_settings(&self) -> ProfileSettings {
        ProfileSettings { profile: self.profile, icc: self.icc.clone() }
    }

    /// The profile its colours print to, if it is a CMYK canvas.
    pub fn press(&self) -> Option<std::sync::Arc<crate::cms::IccProfile>> {
        self.icc.as_ref().filter(|i| i.0.space == crate::cms::Space::Cmyk).map(|i| i.0.clone())
    }

    /// The RGB profile its pixels and colours are in: its own, else the built-in one.
    pub fn rgb_profile(&self) -> std::sync::Arc<crate::cms::IccProfile> {
        self.clone_settings().rgb_profile()
    }

    /// Its profile's name, as lists show it.
    pub fn profile_name(&self) -> String {
        self.icc.as_ref().map_or_else(|| self.profile.name().to_owned(), |i| i.0.name.clone())
    }

    /// The profile a picture of it carries: the RGB one its colours are in (a CMYK canvas's
    /// pictures show the press's colours in Display P3).
    pub fn picture_icc(&self) -> Vec<u8> {
        match &self.icc {
            Some(i) if i.0.space == crate::cms::Space::Rgb => i.0.bytes.to_vec(),
            Some(_) => crate::icc::icc(crate::profile::Profile::DisplayP3),
            None => crate::icc::icc(self.profile),
        }
    }

    /// The layers whose pixels are colours (paint layers, not masks), bottom first.
    pub fn colour_layer_ids(&self) -> impl Iterator<Item = LayerId> + '_ {
        self.layers.iter().filter(|l| l.kind == LayerKind::Paint).map(|l| l.id)
    }

    /// Bottom layer first.
    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }

    /// Bottom layer first, to change in place (a copy of the document made for drawing
    /// elsewhere, its layers' effects sized for that picture).
    pub fn layers_mut(&mut self) -> &mut [Layer] {
        &mut self.layers
    }

    /// Makes `id` the reference layer (or, not `on`, no layer); false if there is no such layer.
    pub fn set_reference(&mut self, id: LayerId, on: bool) -> bool {
        if self.layer(id).is_none() {
            return false;
        }
        for l in &mut self.layers {
            l.reference = on && l.id == id;
        }
        true
    }

    /// Whether layer `id` is left out of the picture while another is shown alone (solo): all
    /// but that layer with its mask, what is in it (a group shown alone shows its layers as they
    /// are set) and the groups it is in. A mask shown alone shows its layer with it.
    pub fn soloed_out(&self, id: LayerId) -> bool {
        let Some(solo) = self.solo.filter(|s| self.layer(*s).is_some()) else { return false };
        let solo = self.mask_owner(solo).unwrap_or(solo);
        if id == solo || self.mask_of(solo) == Some(id) || self.is_inside(id, solo) {
            return false;
        }
        !(self.layer(id).is_some_and(|l| l.kind == LayerKind::Group) && self.is_inside(solo, id))
    }

    /// Whether what is drawn on layer `id` is seen: it can show ([`Document::shows`]) and isn't
    /// left out while another layer is shown alone.
    pub fn in_picture(&self, id: LayerId) -> bool {
        self.shows(id) && !self.soloed_out(id)
    }

    /// Why a change to layer `id` (a stroke, a transform, an adjustment...) would go unseen, if it
    /// would, as such a change is told: its box is off; a mask on a hidden layer; in a hidden
    /// group; a group with something hidden in it; or left out while another layer is shown
    /// alone, and so is every layer picked with it.
    pub fn unseen(&self, id: LayerId) -> Option<Unseen> {
        let l = self.layer(id)?;
        if !l.visible {
            return Some(Unseen::Itself);
        }
        if self.mask_owner(id).is_some_and(|o| self.layer(o).is_none_or(|o| !o.visible)) {
            return Some(Unseen::MaskLayer);
        }
        if !self.shows(id) {
            return Some(Unseen::Group);
        }
        if l.kind == LayerKind::Group && self.layers.iter().any(|o| !o.visible && self.is_inside(o.id, id)) {
            return Some(Unseen::Inside);
        }
        (self.soloed_out(id) && self.picked().iter().all(|p| self.soloed_out(*p))).then_some(Unseen::Solo)
    }

    /// The layer mask `id` belongs to, if it is a mask.
    fn mask_owner(&self, id: LayerId) -> Option<LayerId> {
        let l = self.layer(id).filter(|l| l.kind == LayerKind::Mask)?;
        l.parent.filter(|p| self.mask_of(*p) == Some(id))
    }

    /// Whether layer `id` can show: it is visible, and so is every group it is in (and a mask's
    /// layer).
    pub fn shows(&self, id: LayerId) -> bool {
        if self.layer(id).is_none_or(|l| !l.visible) {
            return false;
        }
        if let Some(owner) = self.mask_owner(id)
            && self.layer(owner).is_none_or(|l| !l.visible)
        {
            return false;
        }
        let mut at = self.group_of(id);
        for _ in 0..self.layers.len() {
            let Some(g) = at else { return true };
            if self.layer(g).is_none_or(|l| !l.visible) {
                return false;
            }
            at = self.group_of(g);
        }
        true
    }

    /// The reference layer, if one is set.
    pub fn reference(&self) -> Option<LayerId> {
        self.layers.iter().find(|l| l.reference).map(|l| l.id)
    }

    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.layers.iter().find(|l| l.id == id)
    }

    /// Sets layer `id`'s paint kept off the canvas (none: cut off).
    pub fn set_outside(&mut self, id: LayerId, paint: Option<std::sync::Arc<crate::outside::Paint>>) {
        if let Some(layer) = self.layer_mut(id) {
            layer.outside = paint;
        }
    }

    pub fn layer_mut(&mut self, id: LayerId) -> Option<&mut Layer> {
        self.layers.iter_mut().find(|l| l.id == id)
    }

    /// Sets layer `id`'s effects (none takes them off), every number brought into range; false,
    /// changing nothing, if there is no such layer or it holds those already.
    pub fn set_layer_fx(&mut self, id: LayerId, fx: Option<crate::fx::LayerFx>) -> bool {
        let fx = fx.map(crate::fx::LayerFx::sanitized);
        let Some(layer) = self.layer_mut(id) else { return false };
        if layer.fx == fx {
            return false;
        }
        layer.fx = fx;
        true
    }

    /// The custom pattern picture kept under `id`, if the document holds one.
    pub fn fx_pattern(&self, id: &str) -> Option<&FxPattern> {
        self.patterns.iter().find(|p| p.id == id)
    }

    /// Keeps pattern picture `pattern` with the document (its pixels held), for the effects
    /// that name its id: one already kept under that id is the same picture, kept as it is
    /// (its first name stands), and its id is given back either way. None, changing nothing,
    /// for no picture, or a document already holding [`MOST_FX_PATTERNS`] others.
    pub fn keep_fx_pattern(&mut self, pattern: FxPattern) -> Option<String> {
        if !pattern.is_sound() || !pattern.has_pixels() {
            return None;
        }
        if let Some(kept) = self.patterns.iter_mut().find(|p| p.id == pattern.id) {
            if !kept.has_pixels() {
                kept.pixels = pattern.pixels;
                kept.name = pattern.name;
                kept.width = pattern.width;
                kept.height = pattern.height;
            }
            return Some(kept.id.clone());
        }
        if self.patterns.len() >= MOST_FX_PATTERNS {
            return None;
        }
        let id = pattern.id.clone();
        self.patterns.push(pattern);
        Some(id)
    }

    /// The pattern ids its layers' effects name, each once.
    pub fn fx_pattern_ids_used(&self) -> Vec<String> {
        let mut ids: Vec<String> = Vec::new();
        for layer in &self.layers {
            if let Some(fx) = &layer.fx {
                for id in fx.pattern_images() {
                    if !ids.iter().any(|kept| kept == id) {
                        ids.push(id.to_owned());
                    }
                }
            }
        }
        ids
    }

    /// Drops the pattern pictures no layer's effects name (a PSD's patterns come in whole;
    /// only the ones its effects use are the artwork's).
    pub fn retain_used_fx_patterns(&mut self) {
        let used = self.fx_pattern_ids_used();
        self.patterns.retain(|p| used.contains(&p.id));
    }

    /// `mark` kept with layer `id` for plugin `owner` (0 takes it off): false, changing nothing, if
    /// there is no such layer, it holds that already, or it holds [`MOST_MARKS`] of others'.
    pub fn set_mark(&mut self, id: LayerId, owner: &str, mark: i64) -> bool {
        let Some(layer) = self.layer_mut(id) else { return false };
        if layer.mark(owner) == mark || owner.is_empty() || owner.len() > MOST_MARK_OWNER {
            return false;
        }
        if mark == 0 {
            layer.marks.remove(owner);
        } else if layer.marks.len() < MOST_MARKS || layer.marks.contains_key(owner) {
            layer.marks.insert(owner.to_owned(), mark);
        } else {
            return false;
        }
        true
    }

    /// The pen path `id`, and the layer it is kept with, if there is one.
    pub fn pen_path(&self, id: u64) -> Option<(LayerId, &crate::penpath::PenPath)> {
        self.layers.iter().find_map(|l| l.paths.iter().find(|p| p.id == id).map(|p| (l.id, p)))
    }

    /// Keeps pen path `path` (its numbers brought into range) with layer `id`: one already kept
    /// under its id, on whichever layer, is replaced where it is; a new one (id 0, or an id none
    /// has) is given the next free id and kept with `id`. The id it is kept under, or none,
    /// changing nothing, for no such layer or a layer holding as many paths as one keeps.
    pub fn keep_pen_path(&mut self, id: LayerId, path: crate::penpath::PenPath) -> Option<u64> {
        let mut path = path.sanitized();
        if path.id != 0
            && let Some(layer) = self.layers.iter_mut().find(|l| l.paths.iter().any(|p| p.id == path.id))
        {
            if let Some(kept) = layer.paths.iter_mut().find(|p| p.id == path.id) {
                *kept = path.clone();
            }
            return Some(path.id);
        }
        let next = self.layers.iter().flat_map(|l| l.paths.iter().map(|p| p.id)).max().unwrap_or(0) + 1;
        let layer = self.layer_mut(id)?;
        if layer.paths.len() >= crate::penpath::MOST_PATHS {
            return None;
        }
        path.id = next;
        layer.paths.push(path);
        Some(next)
    }

    /// Takes pen path `id` off the layer it is kept with; false if there is none.
    pub fn remove_pen_path(&mut self, id: u64) -> bool {
        for layer in &mut self.layers {
            if let Some(at) = layer.paths.iter().position(|p| p.id == id) {
                layer.paths.remove(at);
                return true;
            }
        }
        false
    }

    pub fn index_of(&self, id: LayerId) -> Option<usize> {
        self.layers.iter().position(|l| l.id == id)
    }

    pub fn current(&self) -> LayerId {
        self.current
    }

    pub fn set_current(&mut self, id: LayerId) -> bool {
        let found = self.layer(id).is_some();
        if found {
            self.current = id;
        }
        found
    }

    /// The layers picked besides the current one, bottom first.
    pub fn picked(&self) -> Vec<LayerId> {
        self.layers.iter().filter(|l| l.id != self.current && self.picked.contains(&l.id)).map(|l| l.id).collect()
    }

    pub fn is_picked(&self, id: LayerId) -> bool {
        id != self.current && self.picked.contains(&id) && self.layer(id).is_some()
    }

    /// Picks layer `id` to act on with the current one, or unpicks it; false for the current
    /// layer or one that isn't there.
    pub fn toggle_pick(&mut self, id: LayerId) -> bool {
        if id == self.current || self.layer(id).is_none() {
            return false;
        }
        match self.picked.iter().position(|p| *p == id) {
            Some(i) => {
                self.picked.remove(i);
            }
            None => self.picked.push(id),
        }
        true
    }

    /// Picks every layer, groups and masks too; false if all already were.
    pub fn pick_all(&mut self) -> bool {
        let all: Vec<LayerId> = self.layers.iter().map(|l| l.id).filter(|id| *id != self.current).collect();
        if all.iter().all(|id| self.picked.contains(id)) {
            return false;
        }
        self.picked = all;
        true
    }

    /// Chooses layers `a` and `b` and every one between them in the list (two rows pinched
    /// together in the panel): the lowest made current, the rest picked. False if either isn't
    /// there.
    pub fn choose_between(&mut self, a: LayerId, b: LayerId) -> bool {
        let (Some(i), Some(j)) = (self.index_of(a), self.index_of(b)) else { return false };
        let Some(span) = self.layers.get(i.min(j)..=i.max(j)) else { return false };
        let ids: Vec<LayerId> = span.iter().map(|l| l.id).collect();
        let Some(&lowest) = ids.first() else { return false };
        self.current = lowest;
        self.picked = ids.into_iter().skip(1).collect();
        true
    }

    /// Unpicks everything; false if nothing was picked.
    pub fn clear_picks(&mut self) -> bool {
        let any = !self.picked().is_empty();
        self.picked.clear();
        any
    }

    /// The current layer and the picked ones, bottom first.
    pub fn chosen(&self) -> Vec<LayerId> {
        self.layers.iter().filter(|l| l.id == self.current || self.picked.contains(&l.id)).map(|l| l.id).collect()
    }

    /// What is chosen as whole items, bottom first: a mask stands for its layer, and what is in a
    /// chosen group goes with it.
    fn chosen_items(&self) -> Vec<LayerId> {
        let mut items: Vec<LayerId> = Vec::new();
        for id in self.chosen() {
            let Some(l) = self.layer(id) else { continue };
            let item = if l.kind == LayerKind::Mask { l.parent } else { Some(id) };
            if let Some(item) = item.filter(|i| !items.contains(i)) {
                items.push(item);
            }
        }
        let groups: Vec<LayerId> =
            items.iter().copied().filter(|g| self.layer(*g).is_some_and(|l| l.kind == LayerKind::Group)).collect();
        items.retain(|id| !groups.iter().any(|g| self.is_inside(*id, *g)));
        items.sort_by_key(|id| self.index_of(*id).unwrap_or(usize::MAX));
        items
    }

    /// Puts what is chosen in a new group where the top of it was (in its group), keeping its
    /// order; the picks are cleared. Returns the group.
    pub fn group_chosen(&mut self) -> Option<LayerId> {
        let items = self.chosen_items();
        let top = *items.last()?;
        let parent = self.group_of(top);
        let top_end = self.unit(top)?.end;
        // lifted out top down, so the ranges below stay where they were
        let mut moved: Vec<Layer> = Vec::new();
        for id in items.iter().rev() {
            let unit = self.unit(*id)?;
            let mut part: Vec<Layer> = self.layers.drain(unit).collect();
            part.append(&mut moved);
            moved = part;
        }
        let group = self.blank_group(parent);
        let gid = group.id;
        for l in &mut moved {
            if items.contains(&l.id) {
                l.parent = Some(gid);
            }
        }
        let at = top_end.saturating_sub(moved.len()).min(self.layers.len());
        self.layers.splice(at..at, moved.into_iter().chain(std::iter::once(group)));
        self.picked.clear();
        self.fix_clips();
        Some(gid)
    }

    /// Copies of what is chosen (each with its mask, or everything in it), together just above
    /// the top of it and in its group, in order; the copies become the current layer and the
    /// picks. Returns each (original, copy) pair of layers whose pixels the renderer copies.
    pub fn duplicate_chosen(&mut self) -> Option<Vec<(LayerId, LayerId)>> {
        let items = self.chosen_items();
        let top = *items.last()?;
        let parent = self.group_of(top);
        let at = self.unit(top)?.end;
        let mut copies: Vec<Layer> = Vec::new();
        let mut pairs = Vec::new();
        let mut made = std::collections::HashMap::new();
        for id in &items {
            let unit = self.unit(*id)?;
            let originals: Vec<Layer> = self.layers.get(unit)?.to_vec();
            for l in &originals {
                let copy = self.new_id();
                made.insert(l.id, copy);
            }
            let renamed = |old: LayerId| made.get(&old).copied().unwrap_or(old);
            for l in &originals {
                let mut c = l.clone();
                c.id = renamed(l.id);
                c.reference = false;
                c.parent = if l.id == *id { parent } else { l.parent.map(renamed) };
                if l.kind != LayerKind::Group {
                    pairs.push((l.id, c.id));
                }
                copies.push(c);
            }
        }
        self.layers.splice(at..at, copies);
        self.current = made.get(&self.current).copied().unwrap_or(self.current);
        self.picked = self.picked.iter().filter_map(|p| made.get(p).copied()).collect();
        self.fix_clips();
        Some(pairs)
    }

    /// What is chosen as whole items, bottom first: a mask stands for its layer, and what is in a
    /// chosen group goes with it.
    pub fn chosen_whole(&self) -> Vec<LayerId> {
        self.chosen_items()
    }

    /// The layers of `items` (each a paint layer with its mask, a group with everything in it; a
    /// mask stands for its layer), bottom first as they lie, each item on its own (in no group):
    /// what copies of them in another document are made from. An item inside another one goes
    /// with it, once.
    pub fn items_layers(&self, items: &[LayerId]) -> Vec<Layer> {
        let mut owners: Vec<LayerId> = Vec::new();
        for id in items {
            let Some(l) = self.layer(*id) else { continue };
            let owner = if l.kind == LayerKind::Mask { l.parent } else { Some(*id) };
            if let Some(owner) = owner.filter(|o| !owners.contains(o) && self.layer(*o).is_some()) {
                owners.push(owner);
            }
        }
        let groups: Vec<LayerId> =
            owners.iter().copied().filter(|g| self.layer(*g).is_some_and(|l| l.kind == LayerKind::Group)).collect();
        owners.retain(|id| !groups.iter().any(|g| self.is_inside(*id, *g)));
        owners.sort_by_key(|id| self.index_of(*id).unwrap_or(usize::MAX));
        let mut out = Vec::new();
        for owner in owners {
            let Some(unit) = self.unit(owner) else { continue };
            for l in self.layers.get(unit).unwrap_or_default() {
                let mut l = l.clone();
                if l.id == owner {
                    l.parent = None;
                }
                out.push(l);
            }
        }
        out
    }

    /// Copies of `layers` (as [`Document::items_layers`] gives them, from this document or
    /// another) put in at `landing` together, in their order, with ids of this document's own; the
    /// top item becomes the current layer and the others the picks. A copy is never the reference
    /// layer. Returns each (given, copy) pair, groups included; none if there is nothing to put in.
    pub fn insert_copies(&mut self, layers: &[Layer], landing: Landing) -> Option<Vec<(LayerId, LayerId)>> {
        let given: Vec<LayerId> = layers.iter().map(|l| l.id).collect();
        // an item is a layer whose parent isn't among them (a mask always has its layer with it)
        let is_item = |l: &Layer| l.kind != LayerKind::Mask && l.parent.is_none_or(|p| !given.contains(&p));
        let fits = |l: &Layer| l.kind != LayerKind::Mask || l.parent.is_some_and(|p| given.contains(&p));
        if !layers.iter().any(is_item) || !layers.iter().all(fits) {
            return None;
        }
        let (mut at, parent) = match landing {
            Landing::AboveCurrent => match self.layer(self.current) {
                Some(c) => {
                    let owner = if c.kind == LayerKind::Mask { c.parent.unwrap_or(c.id) } else { c.id };
                    let top = self.unit(owner).map_or(self.layers.len(), |u| u.end);
                    (top, self.group_of(owner))
                }
                None => (self.layers.len(), None),
            },
            Landing::Top => (self.layers.len(), None),
            Landing::Row(place) => self.slot(place)?,
        };
        at = at.min(self.layers.len());
        let mut made = std::collections::HashMap::new();
        for id in &given {
            let copy = self.new_id();
            made.insert(*id, copy);
        }
        let renamed = |old: LayerId| made.get(&old).copied().unwrap_or(old);
        let mut items = Vec::new();
        let copies: Vec<Layer> = layers
            .iter()
            .map(|l| {
                let mut c = l.clone();
                c.id = renamed(l.id);
                c.reference = false;
                c.parent = if is_item(l) {
                    items.push(c.id);
                    parent
                } else {
                    l.parent.map(renamed)
                };
                c
            })
            .collect();
        self.layers.splice(at..at, copies);
        if let Landing::Row(Place::Onto(target)) = landing {
            self.combine_onto(target, &items);
        }
        if let Some(top) = items.last() {
            self.current = *top;
        }
        self.picked = items.iter().rev().skip(1).copied().collect();
        self.fix_clips();
        Some(given.iter().map(|g| (*g, renamed(*g))).collect())
    }

    /// Where rows let go at `place` go in the stack as it is (those moved already taken out):
    /// the position (0 = bottom) and the group they join. None if the row it names isn't there.
    fn slot(&self, place: Place) -> Option<(usize, Option<LayerId>)> {
        // a mask's row stands for its layer
        let owner = |id: LayerId| {
            let l = self.layer(id)?;
            if l.kind == LayerKind::Mask { l.parent } else { Some(id) }
        };
        Some(match place {
            Place::Above(id) => {
                let id = owner(id)?;
                (self.unit(id)?.end, self.group_of(id))
            }
            Place::Below(id) => {
                let id = owner(id)?;
                (self.unit(id)?.start, self.group_of(id))
            }
            Place::Bottom => (0, None),
            Place::Onto(id) => {
                let id = owner(id)?;
                if self.layer(id)?.kind == LayerKind::Group {
                    // just under its entry: at the top of what is in it
                    (self.index_of(id)?, Some(id))
                } else {
                    (self.unit(id)?.end, self.group_of(id))
                }
            }
        })
    }

    /// Rows let go onto `target`, `items` put in just above it already (in its group): into a
    /// group they are in it at its top already; with a layer, both go in a new group there, it
    /// at the bottom (so clipping nothing). Returns the group.
    fn combine_onto(&mut self, target: LayerId, items: &[LayerId]) -> Option<LayerId> {
        let t = self.layer(target)?;
        // a mask's row stands for its layer
        let target = if t.kind == LayerKind::Mask { t.parent? } else { target };
        if self.layer(target)?.kind == LayerKind::Group {
            return Some(target);
        }
        let top = items.iter().filter_map(|id| self.unit(*id)).map(|u| u.end).max()?;
        let group = self.blank_group(self.group_of(target));
        let gid = group.id;
        self.layers.insert(top, group);
        for id in items.iter().chain(std::iter::once(&target)) {
            if let Some(l) = self.layer_mut(*id) {
                l.parent = Some(gid);
            }
        }
        if let Some(l) = self.layer_mut(target) {
            l.clipped = false;
        }
        Some(gid)
    }

    /// Moves a paint layer (with its mask) or a group (with everything in it) to `place`, as a row
    /// dragged in the layers panel and let go there. False if nothing changed, or `place` names
    /// one of the rows moved.
    pub fn move_to(&mut self, id: LayerId, place: Place) -> bool {
        if self.layer(id).is_none_or(|l| l.kind == LayerKind::Mask) {
            return false;
        }
        self.move_items_to(&[id], place)
    }

    /// Moves what is chosen (each with what goes with it, in its order) together to `place`, as
    /// [`Document::move_to`] moves one.
    pub fn move_chosen_to(&mut self, place: Place) -> bool {
        let items = self.chosen_items();
        self.move_items_to(&items, place)
    }

    /// Moves `items` (bottom first, each with what goes with it) together to `place`.
    fn move_items_to(&mut self, items: &[LayerId], place: Place) -> bool {
        if items.is_empty() {
            return false;
        }
        let named = match place {
            Place::Above(t) | Place::Below(t) | Place::Onto(t) => Some(t),
            Place::Bottom => None,
        };
        // never next to or into a row that goes with them
        if named.is_some_and(|t| {
            items
                .iter()
                .any(|i| *i == t || self.is_inside(t, *i) || self.layer(t).is_some_and(|l| l.parent == Some(*i)))
        }) {
            return false;
        }
        let before = self.layers.clone();
        let mut moved: Vec<Layer> = Vec::new();
        for id in items.iter().rev() {
            let Some(unit) = self.unit(*id) else {
                self.layers = before;
                return false;
            };
            let mut part: Vec<Layer> = self.layers.drain(unit).collect();
            part.append(&mut moved);
            moved = part;
        }
        let Some((at, parent)) = self.slot(place) else {
            self.layers = before;
            return false;
        };
        for l in &mut moved {
            if items.contains(&l.id) {
                l.parent = parent;
            }
        }
        let at = at.min(self.layers.len());
        self.layers.splice(at..at, moved);
        if let Place::Onto(target) = place {
            self.combine_onto(target, items);
        }
        self.fix_clips();
        self.layers != before
    }

    /// Moves what is chosen (each with what goes with it, in its order) together to position `to`
    /// of the stack without them (0 = bottom), joining the group they land in as
    /// [`Document::move_layer`] does.
    pub fn move_chosen(&mut self, to: usize) -> bool {
        let items = self.chosen_items();
        if items.is_empty() {
            return false;
        }
        let mut moved: Vec<Layer> = Vec::new();
        for id in items.iter().rev() {
            let Some(unit) = self.unit(*id) else { return false };
            let mut part: Vec<Layer> = self.layers.drain(unit).collect();
            part.append(&mut moved);
            moved = part;
        }
        let mut to = to.min(self.layers.len());
        // never between a layer and its mask
        if self.layers.get(to).is_some_and(|l| l.kind == LayerKind::Mask) {
            to += 1;
        }
        let parent = self.layers.get(to).and_then(|above| match above.kind {
            LayerKind::Group => Some(above.id),
            _ => self.group_of(above.id),
        });
        for l in &mut moved {
            if items.contains(&l.id) {
                l.parent = parent;
            }
        }
        self.layers.splice(to..to, moved);
        self.fix_clips();
        true
    }

    /// Whether what is chosen (and what is in a chosen group) holds a locked layer.
    pub fn chosen_locked(&self) -> bool {
        let chosen = self.chosen();
        self.layers.iter().any(|l| {
            (chosen.contains(&l.id) || chosen.iter().any(|c| self.is_inside(l.id, *c))) && self.is_locked(l.id)
        })
    }

    /// Removes what is chosen as [`Document::delete_layer`] does (the last paint layer stays); the
    /// picks are cleared. As measured, nothing goes while any of it is locked. False if nothing
    /// went.
    pub fn delete_chosen(&mut self) -> bool {
        if self.chosen_locked() {
            return false;
        }
        let mut any = false;
        for id in self.chosen().into_iter().rev() {
            if self.layer(id).is_some() {
                any |= self.delete_layer(id);
            }
        }
        self.picked.clear();
        any
    }

    /// Merging what is chosen: its bottom item that holds paint, and what is chosen above that
    /// (layers and groups), bottom first, for the renderer to draw into it, each layer's mask (the
    /// bottom one's too) applied to it first. A chosen group goes whole, everything in it merged
    /// with the rest: one at the bottom is flattened into one layer first (see
    /// [`Document::flatten`]), named after its bottom layer, which the rest then merge into. None
    /// unless there is something to merge (a group alone: two layers in it), or if any of it, or
    /// anything in a chosen group, is locked.
    pub fn merge_chosen_plan(&self) -> Option<(LayerId, Vec<LayerId>)> {
        if self.chosen_locked() {
            return None;
        }
        let items = self.chosen_items();
        let painted = |id: LayerId| match self.layer(id).map(|l| l.kind) {
            Some(LayerKind::Paint) => 1,
            Some(LayerKind::Group) => {
                self.contents(id).iter().filter(|c| self.layer(**c).is_some_and(|l| l.kind == LayerKind::Paint)).count()
            }
            _ => 0,
        };
        let at = items.iter().position(|id| painted(*id) > 0)?;
        let lower = *items.get(at)?;
        let uppers: Vec<LayerId> = items
            .get(at + 1..)?
            .iter()
            .copied()
            .filter(|id| self.layer(*id).is_some_and(|l| matches!(l.kind, LayerKind::Group | LayerKind::Paint)))
            .collect();
        (!uppers.is_empty() || painted(lower) > 1).then_some((lower, uppers))
    }

    /// Removes `uppers` (each with everything in it) once they were drawn into `lower`, which
    /// becomes current; the picks are cleared.
    pub fn finish_merge_chosen(&mut self, lower: LayerId, uppers: &[LayerId]) -> bool {
        if self.layer(lower).is_none() {
            return false;
        }
        // their masks go with them; the bottom one's was applied to it
        let mask = self.mask_of(lower);
        for id in uppers.iter().rev() {
            if let Some(unit) = self.unit(*id) {
                self.layers.drain(unit);
            }
        }
        self.layers.retain(|l| Some(l.id) != mask);
        // merged, it shows at full: its opacity went into its pixels (a hidden one's were let go)
        if let Some(l) = self.layer_mut(lower) {
            (l.visible, l.opacity) = (true, 1.0);
        }
        self.current = lower;
        self.picked.clear();
        self.rasterize(lower);
        self.fix_clips();
        true
    }

    fn new_id(&mut self) -> LayerId {
        let id = LayerId(self.next_id);
        self.next_id += 1;
        id
    }

    /// A blank layer of `kind` named `name`, with a new id; `default` is the default
    /// name it was made with, if any (see [`DefaultName`]).
    fn blank(
        &mut self,
        kind: LayerKind,
        name: String,
        parent: Option<LayerId>,
        default: Option<DefaultName>,
    ) -> Layer {
        let mut layer = Layer::plain(self.new_id(), kind, name, parent);
        layer.default_name = default;
        layer
    }

    /// A new group as groups are made: named as the app's language has it, and marked
    /// with that default so it follows the language until renamed.
    fn blank_group(&mut self, parent: Option<LayerId>) -> Layer {
        self.blank(LayerKind::Group, self.names[1].clone(), parent, Some(DefaultName::new(DEFAULT_GROUP, None)))
    }

    /// Adds a text layer above the current one (in its group), named after its text, and makes
    /// it current.
    pub fn add_text_layer(&mut self, text: LayerText) -> LayerId {
        let id = self.add_layer();
        if let Some(l) = self.layer_mut(id) {
            let text = text.sanitized();
            if let Some(name) = text.name() {
                // named after its text, not its default: the name stands in any
                // language (clearing it brings the default back)
                l.name = name;
                if let Some(default) = &mut l.default_name {
                    default.custom = true;
                }
            }
            l.text = Some(text);
        }
        id
    }

    /// Changes a text layer's text (renaming it after the text); false if it isn't one.
    pub fn set_text(&mut self, id: LayerId, text: LayerText) -> bool {
        let Some(l) = self.layer_mut(id).filter(|l| l.text.is_some()) else { return false };
        let text = text.sanitized();
        if let Some(name) = text.name() {
            l.name = name;
            if let Some(default) = &mut l.default_name {
                default.custom = true;
            }
        }
        l.text = Some(text);
        true
    }

    /// Makes a text layer, a smart layer, or a layer of a plugin's kind, an ordinary one, its
    /// pixels kept; false if it wasn't one.
    pub fn rasterize(&mut self, id: LayerId) -> bool {
        let number = self.index_of(id).map(|i| i as u64 + 1);
        self.layer_mut(id).is_some_and(|l| {
            let text = l.text.take().is_some();
            let plugin = l.plugin.take().is_some();
            let smart = l.smart.take().is_some();
            let fill = l.fill.take().is_some();
            if plugin {
                // its kind is gone, so its kind's name can't follow the language any
                // more: the name as shown stands, and clearing it gives a plain
                // layer's default rather than the kind's
                let number = l.default_name.as_ref().and_then(|d| d.number).or(number);
                l.default_name = Some(DefaultName { custom: true, ..DefaultName::new(DEFAULT_LAYER, number) });
            }
            text || plugin || smart || fill
        })
    }

    /// Layer `id` as a smart layer holding `smart` (none: an ordinary layer again, its pixels
    /// kept); false, changing nothing, if it isn't a paint layer, or it holds text, a plugin's
    /// items or a filter already.
    pub fn set_smart(&mut self, id: LayerId, smart: Option<SmartImage>) -> bool {
        let Some(l) = self.layer_mut(id) else { return false };
        if smart.is_some()
            && (l.kind != LayerKind::Paint || l.text.is_some() || l.plugin.is_some() || l.filter.is_some())
        {
            return false;
        }
        l.smart = smart;
        true
    }

    /// Adds a layer of a plugin's `kind` (`<plugin id>.<key>`) above the current one (in its
    /// group), named `name` and with no data yet, and makes it current.
    pub fn add_plugin_layer(&mut self, kind: String, name: &str) -> LayerId {
        let id = self.add_layer();
        if let Some(l) = self.layer_mut(id) {
            l.name = name.chars().take(256).collect();
            // named after its kind and the number it was added with (the plain
            // layer's number, kept): the app resolves the kind's name in its
            // language now (see [`DEFAULT_PLUGIN`])
            let number = l.default_name.as_ref().and_then(|d| d.number);
            l.default_name = Some(DefaultName::new(DEFAULT_PLUGIN, number));
            l.plugin = Some(PluginLayer { kind, data: None });
        }
        id
    }

    /// Adds a filter layer running `filter` above the current one (in its group), named `name`,
    /// and makes it current.
    pub fn add_filter_layer(&mut self, filter: LayerFilter, name: &str) -> LayerId {
        let id = self.add_layer();
        if let Some(l) = self.layer_mut(id) {
            l.name = name.chars().take(256).collect();
            // named after its filter: the app resolves the filter's name in its
            // language now (see [`DEFAULT_FILTER`])
            l.default_name = Some(DefaultName::new(DEFAULT_FILTER, None));
            l.filter = Some(filter);
        }
        id
    }

    /// Layer `id`'s filter value `key` set to `value`; false, changing nothing, if it isn't a
    /// filter layer or the value isn't kept (see [`LayerFilter::set`]).
    pub fn set_filter_value(&mut self, id: LayerId, key: &str, value: f32) -> bool {
        self.layer_mut(id).and_then(|l| l.filter.as_mut()).is_some_and(|f| f.set(key, value))
    }

    /// Layer `id`'s filter list `key` set to `numbers`; false, changing nothing, if it isn't a filter
    /// layer or the list isn't kept (see [`LayerFilter::set_table`]).
    pub fn set_filter_table(&mut self, id: LayerId, key: &str, numbers: &[f32]) -> bool {
        self.layer_mut(id).and_then(|l| l.filter.as_mut()).is_some_and(|f| f.set_table(key, numbers))
    }

    /// Filter layer `id`'s filter put back as `filter` (its values as they were); false, changing
    /// nothing, if it isn't a filter layer.
    pub fn put_filter(&mut self, id: LayerId, filter: LayerFilter) -> bool {
        self.layer_mut(id).and_then(|l| l.filter.as_mut()).map(|f| *f = filter).is_some()
    }

    /// Keeps `data` as the plugin's data for its layer `id`; false if `id` isn't a plugin's layer.
    pub fn set_plugin_data(&mut self, id: LayerId, data: Option<std::sync::Arc<Vec<u8>>>) -> bool {
        self.layer_mut(id).and_then(|l| l.plugin.as_mut()).map(|p| p.data = data).is_some()
    }

    /// Adds an empty layer above the current one (in its group) and makes it current. It is named
    /// after the number of entries the stack will have, so a deleted layer's number comes back.
    pub fn add_layer(&mut self) -> LayerId {
        let number = self.layers.len() as u64 + 1;
        let name = self.names[0].replace("{0}", &number.to_string());
        // above the current layer's mask, or above the current group, in the same group
        let (at, parent) = match self.layer(self.current) {
            Some(c) => {
                let owner = if c.kind == LayerKind::Mask { c.parent.unwrap_or(c.id) } else { c.id };
                let top = self.mask_of(owner).unwrap_or(owner);
                (self.index_of(top).map_or(self.layers.len(), |i| i + 1), self.group_of(owner))
            }
            None => (self.layers.len(), None),
        };
        let layer = self.blank(LayerKind::Paint, name, parent, Some(DefaultName::new(DEFAULT_LAYER, Some(number))));
        let id = layer.id;
        self.layers.insert(at.min(self.layers.len()), layer);
        self.current = id;
        id
    }

    /// The mask of layer `id`, if it has one.
    pub fn mask_of(&self, id: LayerId) -> Option<LayerId> {
        let at = self.index_of(id)?;
        self.layers.get(at + 1).filter(|l| l.kind == LayerKind::Mask && l.parent == Some(id)).map(|l| l.id)
    }

    /// The paint layer whose mask link `id` stands for: itself, or a mask's layer.
    fn mask_link_owner(&self, id: LayerId) -> Option<LayerId> {
        let l = self.layer(id)?;
        match l.kind {
            LayerKind::Mask => l.parent.filter(|p| self.mask_of(*p) == Some(id)),
            LayerKind::Paint => Some(id),
            LayerKind::Group => None,
        }
    }

    /// Whether layer `id` (or the layer mask `id` belongs to) is linked to its mask, so a
    /// transform of either carries the other. True where there is no such layer or mask: a
    /// mask comes linked.
    pub fn mask_linked(&self, id: LayerId) -> bool {
        self.mask_link_owner(id).and_then(|o| self.layer(o)).is_none_or(|l| l.mask_linked)
    }

    /// Links layer `id` to its mask, or unlinks them (`id` may be the mask itself); false,
    /// changing nothing, where there is no layer with a mask to link.
    pub fn set_mask_linked(&mut self, id: LayerId, linked: bool) -> bool {
        let Some(owner) = self.mask_link_owner(id).filter(|o| self.mask_of(*o).is_some()) else {
            return false;
        };
        self.layer_mut(owner).map(|l| l.mask_linked = linked).is_some()
    }

    /// The layers a transform (or liquify) of `targets` actually carries, each once, in the
    /// order first reached: every target, and with a linked pair the other half of it — a
    /// paint layer's mask, or a mask's layer — unless that half is locked against moving.
    /// An unlinked mask
    /// or layer named among the targets moves on its own, as one picked beside its pair does.
    pub fn transform_moved(&self, targets: &[LayerId]) -> Vec<LayerId> {
        let mut moved: Vec<LayerId> = Vec::new();
        let push = |moved: &mut Vec<LayerId>, id: LayerId| {
            if !moved.contains(&id) {
                moved.push(id);
            }
        };
        for &id in targets {
            let Some(l) = self.layer(id) else { continue };
            push(&mut moved, id);
            if !self.mask_linked(id) {
                continue;
            }
            let other = match l.kind {
                LayerKind::Paint => self.mask_of(id),
                LayerKind::Mask => self.mask_link_owner(id),
                LayerKind::Group => None,
            };
            if let Some(other) = other.filter(|o| !self.position_locked(*o)) {
                push(&mut moved, other);
            }
        }
        moved
    }

    /// The group directly holding `id` (for a mask, its layer's group), if any.
    pub fn group_of(&self, id: LayerId) -> Option<LayerId> {
        let l = self.layer(id)?;
        let l = match l.kind {
            LayerKind::Mask => self.layer(l.parent?).filter(|o| o.kind == LayerKind::Paint)?,
            _ => l,
        };
        l.parent.filter(|p| *p != l.id && self.layer(*p).is_some_and(|g| g.kind == LayerKind::Group))
    }

    /// Whether `id` takes no change: it is locked, or a group it is inside is.
    pub fn is_locked(&self, id: LayerId) -> bool {
        self.layer(id).is_some_and(|l| l.locked) || !self.locked_groups(id).is_empty()
    }

    /// Whether `id`'s pixels take no change: locked wholly, image-locked, or a group it
    /// is inside is either. (Position lock alone does not stop painting.)
    pub fn image_locked(&self, id: LayerId) -> bool {
        self.is_locked(id)
            || self.layer(id).is_some_and(|l| l.image_lock)
            || self.group_chain(id).iter().any(|g| self.layer(*g).is_some_and(|l| l.image_lock))
    }

    /// Whether `id` may not move or be transformed: locked wholly, position-locked, or a
    /// group it is inside is either. (Image lock alone does not stop moving.)
    pub fn position_locked(&self, id: LayerId) -> bool {
        self.is_locked(id)
            || self.layer(id).is_some_and(|l| l.position_lock)
            || self.group_chain(id).iter().any(|g| self.layer(*g).is_some_and(|l| l.position_lock))
    }

    /// The groups `id` is inside, innermost first.
    fn group_chain(&self, id: LayerId) -> Vec<LayerId> {
        let mut groups = Vec::new();
        let mut at = self.group_of(id);
        for _ in 0..self.layers.len() {
            let Some(g) = at else { break };
            groups.push(g);
            at = self.group_of(g);
        }
        groups
    }

    /// The locked groups `id` is inside, innermost first.
    pub fn locked_groups(&self, id: LayerId) -> Vec<LayerId> {
        let mut groups = Vec::new();
        let mut at = self.group_of(id);
        for _ in 0..self.layers.len() {
            let Some(g) = at else { break };
            if self.layer(g).is_some_and(|l| l.locked) {
                groups.push(g);
            }
            at = self.group_of(g);
        }
        groups
    }

    /// How many groups `id` is inside.
    pub fn depth(&self, id: LayerId) -> usize {
        let mut depth = 0;
        let mut at = self.group_of(id);
        while let Some(g) = at {
            depth += 1;
            if depth >= self.layers.len() {
                break;
            }
            at = self.group_of(g);
        }
        depth
    }

    /// The deepest any layer sits in groups.
    pub fn max_depth(&self) -> usize {
        self.layers.iter().map(|l| self.depth(l.id)).max().unwrap_or(0)
    }

    /// Whether `id` is somewhere inside group `group`.
    pub fn is_inside(&self, id: LayerId, group: LayerId) -> bool {
        let mut at = self.group_of(id);
        for _ in 0..self.layers.len() {
            match at {
                Some(g) if g == group => return true,
                Some(g) => at = self.group_of(g),
                None => return false,
            }
        }
        false
    }

    /// The layers and groups directly in `group` (None: the top level), bottom first, without
    /// masks.
    pub fn members(&self, group: Option<LayerId>) -> Vec<LayerId> {
        self.layers.iter().filter(|l| l.kind != LayerKind::Mask && self.group_of(l.id) == group).map(|l| l.id).collect()
    }

    /// Everything inside group `id`, at any depth, masks included, bottom first.
    pub fn contents(&self, id: LayerId) -> Vec<LayerId> {
        self.layers.iter().filter(|l| self.is_inside(l.id, id)).map(|l| l.id).collect()
    }

    /// Where a layer sits in the stack with what goes with it: a paint layer with its mask, a
    /// group with everything in it (just below its entry).
    fn unit(&self, id: LayerId) -> Option<std::ops::Range<usize>> {
        let at = self.index_of(id)?;
        let l = self.layers.get(at)?;
        match l.kind {
            LayerKind::Paint => Some(at..at + 1 + usize::from(self.mask_of(id).is_some())),
            LayerKind::Mask => {
                let owner = self.layer(l.parent?).filter(|o| o.kind == LayerKind::Paint)?.id;
                self.unit(owner)
            }
            LayerKind::Group => {
                let mut start = at;
                while start > 0 && self.layers.get(start - 1).is_some_and(|b| self.is_inside(b.id, id)) {
                    start -= 1;
                }
                Some(start..at + 1)
            }
        }
    }

    /// The layer or group just below `id` in the same group, if any.
    pub fn below(&self, id: LayerId) -> Option<LayerId> {
        let start = self.unit(id)?.start;
        let b = self.layers.get(start.checked_sub(1)?)?;
        let b = if b.kind == LayerKind::Mask { b.parent? } else { b.id };
        (self.group_of(b) == self.group_of(id)).then_some(b)
    }

    /// Paint layers in the stack.
    fn paint_count(&self) -> usize {
        self.layers.iter().filter(|l| l.kind == LayerKind::Paint).count()
    }

    /// Adds a mask to paint layer `id` (just above it) and makes it current; the renderer fills it
    /// white. None if the layer can't take one or has one.
    pub fn add_mask(&mut self, id: LayerId) -> Option<LayerId> {
        let at = self.index_of(id)?;
        if self.layer(id)?.kind != LayerKind::Paint || self.mask_of(id).is_some() {
            return None;
        }
        let mask = self.blank(LayerKind::Mask, self.names[2].clone(), Some(id), Some(DefaultName::new(DEFAULT_MASK, None)));
        let new = mask.id;
        // a mask comes linked to its layer, whatever an earlier mask of its was set to
        self.layers[at].mask_linked = true;
        self.layers.insert(at + 1, mask);
        self.current = new;
        Some(new)
    }

    /// Groups layer or group `id` with what is just below it in its group: both go in a new group
    /// there, or, when that is a group, `id` goes in it at its top. Returns the group; None if
    /// nothing is below.
    pub fn combine_down(&mut self, id: LayerId) -> Option<LayerId> {
        if self.layer(id)?.kind == LayerKind::Mask {
            return None;
        }
        let below = self.below(id)?;
        let unit = self.unit(id)?;
        if self.layer(below)?.kind == LayerKind::Group {
            // the group's entry moves up over the layer, which joins it at its top
            let at = self.index_of(below)?;
            let entry = self.layers.remove(at);
            self.layers.insert(unit.end - 1, entry);
            self.layer_mut(id)?.parent = Some(below);
            return Some(below);
        }
        let group = self.blank_group(self.group_of(id));
        let new = group.id;
        self.layers.insert(unit.end, group);
        self.layer_mut(id)?.parent = Some(new);
        let lower = self.layer_mut(below)?;
        lower.parent = Some(new);
        // now at the bottom of the group, it has nothing to clip to
        lower.clipped = false;
        Some(new)
    }

    /// Takes the layers in group `id` out one level and removes the group; its top layer becomes
    /// current.
    pub fn ungroup(&mut self, id: LayerId) -> bool {
        if self.layer(id).is_none_or(|l| l.kind != LayerKind::Group) {
            return false;
        }
        let up = self.group_of(id);
        let members = self.members(Some(id));
        for m in &members {
            if let Some(l) = self.layer_mut(*m) {
                l.parent = up;
            }
        }
        let Some(at) = self.index_of(id) else { return false };
        self.layers.remove(at);
        if self.current == id {
            self.current = members.last().copied().unwrap_or(id);
        }
        self.settle_current(at);
        self.fix_clips();
        true
    }

    /// Replaces group `id` and everything in it with one paint layer where it was, named after its
    /// bottom layer and with the group's opacity, blend and visibility, made current. The renderer
    /// draws the group into it.
    pub fn flatten(&mut self, id: LayerId) -> Option<LayerId> {
        let group = self.layer(id).filter(|l| l.kind == LayerKind::Group)?.clone();
        let unit = self.unit(id)?;
        // named after its bottom layer, default and all: a flattened group whose bottom
        // layer still showed its default goes on showing it, in the app's language
        let named = self.layers.get(unit.clone())?.iter().find(|l| l.kind == LayerKind::Paint);
        let (name, default) = named.map_or_else(
            || (group.name.clone(), group.default_name.clone()),
            |l| (l.name.clone(), l.default_name.clone()),
        );
        let mut layer = self.blank(LayerKind::Paint, name, self.group_of(id), default);
        layer.visible = group.visible;
        layer.opacity = group.opacity;
        layer.blend = group.blend;
        let new = layer.id;
        let start = unit.start;
        self.layers.drain(unit);
        self.layers.insert(start, layer);
        self.current = new;
        self.fix_clips();
        Some(new)
    }

    pub fn set_collapsed(&mut self, id: LayerId, collapsed: bool) -> bool {
        self.layer_mut(id).filter(|l| l.kind == LayerKind::Group).map(|l| l.collapsed = collapsed).is_some()
    }

    /// A copy of `id` just above it (same name and settings), made current. The renderer copies
    /// the pixels.
    pub fn duplicate_layer(&mut self, id: LayerId) -> Option<LayerId> {
        self.duplicate(id).map(|(copy, _)| copy)
    }

    /// A copy of layer or group `id` (with its mask, or everything in it) just above it, made
    /// current; returns the copy and each (original, copy) pair of layers whose pixels the
    /// renderer copies.
    pub fn duplicate(&mut self, id: LayerId) -> Option<(LayerId, Vec<(LayerId, LayerId)>)> {
        if self.layer(id)?.kind == LayerKind::Mask {
            return None;
        }
        let unit = self.unit(id)?;
        let originals: Vec<Layer> = self.layers.get(unit.clone())?.to_vec();
        let mut new_ids = std::collections::HashMap::new();
        for l in &originals {
            let copy = self.new_id();
            new_ids.insert(l.id, copy);
        }
        let renamed = |old: LayerId| new_ids.get(&old).copied().unwrap_or(old);
        let copies: Vec<Layer> = originals
            .iter()
            .map(|l| {
                let mut c = l.clone();
                c.id = renamed(l.id);
                c.reference = false;
                if l.id != id {
                    c.parent = l.parent.map(renamed);
                }
                c
            })
            .collect();
        let pairs = originals.iter().filter(|l| l.kind != LayerKind::Group).map(|l| (l.id, renamed(l.id))).collect();
        let copy = renamed(id);
        self.layers.splice(unit.end..unit.end, copies);
        self.current = copy;
        Some((copy, pairs))
    }

    /// Removes a layer, with its mask, or a group with everything in it; the last paint layer
    /// can't be removed. The layer below (or above) becomes current.
    pub fn delete_layer(&mut self, id: LayerId) -> bool {
        let Some(layer) = self.layer(id) else { return false };
        let mut gone: Vec<LayerId> = match layer.kind {
            LayerKind::Group => self.contents(id),
            LayerKind::Paint => self.mask_of(id).into_iter().collect(),
            LayerKind::Mask => Vec::new(),
        };
        gone.push(id);
        let painted = self.layers.iter().filter(|l| l.kind == LayerKind::Paint && gone.contains(&l.id)).count();
        if self.paint_count() <= painted {
            return false;
        }
        let Some(at) = self.index_of(id) else { return false };
        let below = gone.iter().filter_map(|g| self.index_of(*g)).filter(|&i| i < at).count();
        self.layers.retain(|l| !gone.contains(&l.id));
        self.settle_current(at - below);
        self.fix_clips();
        true
    }

    /// When the current layer is gone, the one now below `at` (or the bottom one) becomes current.
    fn settle_current(&mut self, at: usize) {
        if self.layer(self.current).is_some() {
            return;
        }
        let next = at.saturating_sub(1).min(self.layers.len().saturating_sub(1));
        if let Some(l) = self.layers.get(next) {
            self.current = l.id;
        }
    }

    /// Unclips layers that no longer have a paint layer below them in their group.
    fn fix_clips(&mut self) {
        let stray: Vec<LayerId> =
            self.layers.iter().filter(|l| l.clipped && !self.can_clip(l.id)).map(|l| l.id).collect();
        for id in stray {
            if let Some(l) = self.layer_mut(id) {
                l.clipped = false;
            }
        }
    }

    /// Moves a paint layer (with its mask) or a group (with everything in it) to position `to`
    /// (0 = bottom, counted without them), clamped to the stack. It joins the group it lands in,
    /// or leaves its group.
    pub fn move_layer(&mut self, id: LayerId, to: usize) -> bool {
        if self.layer(id).is_none_or(|l| l.kind == LayerKind::Mask) {
            return false;
        }
        let Some(range) = self.unit(id) else { return false };
        let unit: Vec<Layer> = self.layers.drain(range).collect();
        let mut to = to.min(self.layers.len());
        // never between a layer and its mask
        if self.layers.get(to).is_some_and(|l| l.kind == LayerKind::Mask) {
            to += 1;
        }
        // landing below a group's entry, or among its layers, it joins that group
        let parent = self.layers.get(to).and_then(|above| match above.kind {
            LayerKind::Group => Some(above.id),
            _ => self.group_of(above.id),
        });
        for (k, mut l) in unit.into_iter().enumerate() {
            if l.id == id {
                l.parent = parent;
            }
            self.layers.insert(to + k, l);
        }
        self.fix_clips();
        true
    }

    /// What `id` merges into: for a paint layer, the paint layer just below it in its group; for a
    /// group, what its top layer merges into (see [`Document::group_merge_pair`]). A layer's mask
    /// and the one below's are each applied to its layer first.
    pub fn merge_target(&self, id: LayerId) -> Option<LayerId> {
        // a filter layer takes nothing merged into it; merged down itself, its filter goes into the
        // layer below
        let paint = |id: LayerId| self.layer(id).is_some_and(|l| l.kind == LayerKind::Paint && l.filter.is_none());
        match self.layer(id)?.kind {
            LayerKind::Paint => self.below(id).filter(|b| paint(*b)),
            LayerKind::Group => {
                self.group_merge_pair(id).filter(|(top, into)| paint(*top) && paint(*into)).map(|(_, into)| into)
            }
            LayerKind::Mask => None,
        }
    }

    /// A group's Merge Down: its top paint layer (in a group in it, if that is on top) and the
    /// paint layer just under that in the stack, in the group or not. The group stays, emptied or
    /// not. None for an empty group, or with no paint layer under.
    pub fn group_merge_pair(&self, group: LayerId) -> Option<(LayerId, LayerId)> {
        let mut at = self.index_of(group)?;
        let top = loop {
            at = at.checked_sub(1)?;
            let l = self.layers.get(at)?;
            match l.kind {
                LayerKind::Paint => break l.id,
                LayerKind::Mask => break l.parent?,
                LayerKind::Group => {}
            }
        };
        if !self.is_inside(top, group) {
            return None;
        }
        let start = self.unit(top)?.start;
        let under = self.layers.get(start.checked_sub(1)?)?;
        let under = if under.kind == LayerKind::Mask { self.layer(under.parent?)? } else { under };
        (under.kind == LayerKind::Paint).then_some((top, under.id))
    }

    /// Removes `id` after it was merged down; the layer below becomes current. For a group, its
    /// top layer was merged (see [`Document::group_merge_pair`]): that goes, and the group stays
    /// current.
    pub fn finish_merge_down(&mut self, id: LayerId) -> bool {
        if self.layer(id).is_some_and(|l| l.kind == LayerKind::Group) {
            let Some((top, into)) = self.group_merge_pair(id) else { return false };
            return self.finish_merge_into(top, into, id);
        }
        let Some(below) = self.merge_target(id) else { return false };
        self.finish_merge_into(id, below, below)
    }

    /// Removes paint layer `upper` merged into `lower`, then makes `current` current.
    fn finish_merge_into(&mut self, upper: LayerId, lower: LayerId, current: LayerId) -> bool {
        let Some(unit) = self.unit(upper) else { return false };
        // its mask goes with it; the one below's was applied to that layer
        let mask = self.mask_of(lower);
        self.layers.drain(unit);
        self.layers.retain(|l| Some(l.id) != mask);
        // merged, it shows at full: its opacity went into its pixels (a hidden one's were let go)
        if let Some(l) = self.layer_mut(lower) {
            (l.visible, l.opacity) = (true, 1.0);
        }
        self.current = current;
        // merged into, a text layer's pixels are no longer just its text
        self.rasterize(lower);
        true
    }

    /// Whether paint layer `id` can be clipped: a paint layer is just below it in its group.
    pub fn can_clip(&self, id: LayerId) -> bool {
        // onto a filter layer, which has no paint to show it through, only while that is clipped
        // itself (and so passed over for the one below)
        self.layer(id).is_some_and(|l| l.kind == LayerKind::Paint)
            && self
                .below(id)
                .and_then(|b| self.layer(b))
                .is_some_and(|b| b.kind == LayerKind::Paint && (b.filter.is_none() || b.clipped))
    }

    /// The layer `id` is clipped to: the nearest unclipped paint layer below it in its group.
    pub fn clip_base(&self, id: LayerId) -> Option<LayerId> {
        if !self.layer(id)?.clipped {
            return None;
        }
        let mut at = self.below(id);
        for _ in 0..self.layers.len() {
            let l = self.layer(at?)?;
            if l.kind != LayerKind::Paint {
                return None;
            }
            if !l.clipped {
                return Some(l.id);
            }
            at = self.below(l.id);
        }
        None
    }

    pub fn set_visible(&mut self, id: LayerId, visible: bool) -> bool {
        self.layer_mut(id).map(|l| l.visible = visible).is_some()
    }

    /// Drawing assist on layer `id`: strokes on it follow the drawing guide.
    pub fn set_assisted(&mut self, id: LayerId, on: bool) -> bool {
        self.layer_mut(id).map(|l| l.assisted = on).is_some()
    }

    /// Whether strokes on `id` follow the drawing guide: its Drawing Assist, or for a mask its
    /// layer's (as measured, a mask shows "Assisted" with its layer).
    pub fn is_assisted(&self, id: LayerId) -> bool {
        self.layer(id).is_some_and(|l| {
            l.assisted
                || (l.kind == LayerKind::Mask && l.parent.and_then(|p| self.layer(p)).is_some_and(|o| o.assisted))
        })
    }

    /// The drawing guide as strokes on the current layer follow it: assisted when that layer
    /// has drawing assist.
    pub fn stroke_guide(&self) -> std::borrow::Cow<'_, crate::guide::Guide> {
        let assisted = self.is_assisted(self.current);
        if self.guide.assisted == assisted {
            std::borrow::Cow::Borrowed(&self.guide)
        } else {
            std::borrow::Cow::Owned(crate::guide::Guide { assisted, ..self.guide.clone() })
        }
    }

    pub fn set_private(&mut self, id: LayerId, private: bool) -> bool {
        self.layer_mut(id).map(|l| l.private = private).is_some()
    }

    /// The layers the gallery's thumbnail and the time-lapse leave out (see [`Layer::private`]).
    pub fn private_layers(&self) -> Vec<LayerId> {
        self.layers.iter().filter(|l| l.private).map(|l| l.id).collect()
    }

    pub fn set_opacity(&mut self, id: LayerId, opacity: f32) -> bool {
        let o = if opacity.is_finite() { opacity.clamp(0.0, 1.0) } else { return false };
        self.layer_mut(id).map(|l| l.opacity = o).is_some()
    }

    pub fn set_blend(&mut self, id: LayerId, blend: BlendMode) -> bool {
        self.layer_mut(id).map(|l| l.blend = blend).is_some()
    }

    pub fn set_alpha_lock(&mut self, id: LayerId, on: bool) -> bool {
        self.layer_mut(id).map(|l| l.alpha_lock = on).is_some()
    }

    /// Locks `id`, or unlocks it: its own lock and those of the groups it is in (its row shows
    /// theirs, and its Unlock takes them off).
    pub fn set_locked(&mut self, id: LayerId, on: bool) -> bool {
        if !on {
            for g in self.locked_groups(id) {
                if let Some(l) = self.layer_mut(g) {
                    l.locked = false;
                }
            }
        }
        self.layer_mut(id).map(|l| l.locked = on).is_some()
    }

    /// Clipping needs a paint layer below in the same group.
    pub fn set_clipped(&mut self, id: LayerId, on: bool) -> bool {
        if on && !self.can_clip(id) {
            return false;
        }
        self.layer_mut(id).map(|l| l.clipped = on).is_some()
    }

    /// Layer `id` given the name `name`: it stands in any language from then on, its
    /// default (if it had one) kept behind it. An empty name takes the given name
    /// away again: the layer shows its default once more, in the app's language now
    /// (a layer made without a default, or read from an older file, is given the
    /// default its kind is made with, numbered by where it stands). False if there is
    /// no such layer, or an empty name on a layer already showing its default.
    pub fn rename(&mut self, id: LayerId, name: &str) -> bool {
        let name = name.trim();
        if !name.is_empty() {
            return self
                .layer_mut(id)
                .map(|l| {
                    l.name = name.chars().take(256).collect();
                    if let Some(default) = &mut l.default_name {
                        default.custom = true;
                    }
                })
                .is_some();
        }
        let Some(at) = self.index_of(id) else { return false };
        if self.layers[at].default_name.as_ref().is_some_and(|d| d.showing()) {
            return false;
        }
        let derived = self.derived_default(at);
        let l = &mut self.layers[at];
        match &mut l.default_name {
            Some(default) => default.custom = false,
            None => l.default_name = Some(derived),
        }
        // the name kept with it as its default stands in the language the document
        // was last told; defaults the engine doesn't translate (a frame, a filter)
        // keep the name they last showed until the app resolves them again
        let default = l.default_name.clone().unwrap();
        let shown = match default.key.as_str() {
            DEFAULT_LAYER => Some(self.names[0].replace("{0}", &default.number.unwrap_or(1).to_string())),
            DEFAULT_GROUP => Some(self.names[1].clone()),
            DEFAULT_MASK => Some(self.names[2].clone()),
            _ => None,
        };
        if let Some(shown) = shown {
            self.layers[at].name = shown;
        }
        true
    }

    /// The default a layer at `at` with none of its own is given when its name is
    /// cleared: its kind's, numbered by where it stands in the stack.
    fn derived_default(&self, at: usize) -> DefaultName {
        let l = &self.layers[at];
        let number = Some(at as u64 + 1);
        match l.kind {
            LayerKind::Group => DefaultName::new(DEFAULT_GROUP, None),
            LayerKind::Mask => DefaultName::new(DEFAULT_MASK, None),
            LayerKind::Paint if l.filter.is_some() => DefaultName::new(DEFAULT_FILTER, None),
            LayerKind::Paint if l.plugin.is_some() => DefaultName::new(DEFAULT_PLUGIN, number),
            LayerKind::Paint => match l.fill.map(|f| f.kind) {
                Some(FillKind::Solid) => DefaultName::new("Solid Color Fill", None),
                Some(FillKind::Gradient) => DefaultName::new("Gradient Fill", None),
                Some(FillKind::Pattern) => DefaultName::new("Pattern Fill", None),
                None => DefaultName::new(DEFAULT_LAYER, number),
            },
        }
    }

    /// A document read from a file, made consistent: sizes in range, at least one layer, a current
    /// layer that exists, settings in range, ids that won't collide.
    pub fn repaired(mut self) -> Document {
        self.width = self.width.clamp(1, MAX_CANVAS_EDGE);
        self.height = self.height.clamp(1, MAX_CANVAS_EDGE);
        self.background = self.background.map(|c| if c.is_finite() { c.clamp(0.0, 1.0) } else { 1.0 });
        self.dpi = if self.dpi.is_finite() { self.dpi.clamp(1.0, 9999.0) } else { default_dpi() };
        self.animation = self.animation.map(crate::animation::Animation::repaired);
        let mut seen = std::collections::HashSet::new();
        self.layers.retain(|l| seen.insert(l.id));
        for l in &mut self.layers {
            l.opacity = if l.opacity.is_finite() { l.opacity.clamp(0.0, 1.0) } else { 1.0 };
            // a default name with no key (or one past reading) is none; a layer
            // showing its default with no name kept shows the template as it is
            // until the app resolves it in its language
            if l.default_name.as_ref().is_some_and(|d| d.key.trim().is_empty() || d.key.len() > 128) {
                l.default_name = None;
            }
            if l.name.trim().is_empty() {
                l.name = match l.default_name.as_ref().filter(|d| d.showing()) {
                    Some(d) if !d.key.starts_with('@') => {
                        d.key.replace("{0}", &d.number.unwrap_or(1).to_string())
                    }
                    _ => "Layer".to_owned(),
                };
            }
            // a smart layer is a paint layer holding nothing else drawn from data, its picture a
            // size and a place it can be drawn from; anything else is its pixels alone
            if l.smart.as_ref().is_some_and(|s| {
                !s.is_sound()
                    || l.kind != LayerKind::Paint
                    || l.text.is_some()
                    || l.plugin.is_some()
                    || l.filter.is_some()
            }) {
                l.smart = None;
            }
            if let Some(smart) = &mut l.smart
                && smart.pixels.is_some()
                && !smart.has_pixels()
            {
                smart.pixels = None;
            }
            // smart filters: sound names and values, no more than a layer keeps; only a
            // paint layer holds them (a group or mask that somehow does loses them)
            if l.kind != LayerKind::Paint {
                l.smart_filters.clear();
            }
            l.smart_filters.retain(|f| !f.filter.trim().is_empty() && f.filter.len() <= MOST_FILTER_NAME);
            l.smart_filters.truncate(MOST_SMART_FILTERS);
            for f in &mut l.smart_filters {
                f.values.retain(|key, value| !key.is_empty() && key.len() <= MOST_FILTER_KEY && value.is_finite());
                while f.values.len() > MOST_FILTER_VALUES {
                    let Some(last) = f.values.keys().next_back().cloned() else { break };
                    f.values.remove(&last);
                }
            }
        }
        for l in &mut self.layers {
            if l.kind != LayerKind::Paint {
                l.fill = None;
                l.vector_mask = None;
            }
            if let Some(fill) = l.fill.take() {
                l.fill = Some(fill.sanitized());
            }
            if let Some(vm) = l.vector_mask.take() {
                let vm = vm.sanitized();
                if !vm.path_ids.is_empty() {
                    l.vector_mask = Some(vm);
                }
            }
        }
        self.comps.retain(|c| c.id != 0 && !c.name.trim().is_empty());
        self.comps.truncate(MOST_COMPS);
        for comp in &mut self.comps {
            comp.name = comp.name.trim().chars().take(128).collect();
            for state in &mut comp.states {
                state.opacity = if state.opacity.is_finite() { state.opacity.clamp(0.0, 1.0) } else { 1.0 };
                state.fx = state.fx.take().map(crate::fx::LayerFx::sanitized);
            }
        }
        // pattern pictures: sound ones, each id once, no more than a document keeps; one
        // whose pixels aren't whole keeps its place (its file may yet be read), as a smart
        // layer's picture does
        let mut pattern_ids = std::collections::HashSet::new();
        self.patterns.retain(|p| p.is_sound() && pattern_ids.insert(p.id.clone()));
        self.patterns.truncate(MOST_FX_PATTERNS);
        for p in &mut self.patterns {
            p.name = p.name.trim().chars().take(256).collect();
            if p.pixels.is_some() && !p.has_pixels() {
                p.pixels = None;
            }
        }
        let top = self.layers.iter().map(|l| l.id.0).max().unwrap_or(0);
        self.next_id = self.next_id.max(top + 1);
        // masks only just above their layers; parents only groups that exist
        let ids: Vec<LayerId> = self.layers.iter().map(|l| l.id).collect();
        let kinds: Vec<(LayerId, LayerKind)> = self.layers.iter().map(|l| (l.id, l.kind)).collect();
        let kind_of = |id: LayerId| kinds.iter().find(|(i, _)| *i == id).map(|(_, k)| *k);
        let mut keep = Vec::with_capacity(self.layers.len());
        for (i, l) in self.layers.iter().enumerate() {
            let ok = match l.kind {
                LayerKind::Mask => {
                    let below = i.checked_sub(1).and_then(|b| ids.get(b)).copied();
                    l.parent.is_some() && l.parent == below && below.and_then(kind_of) == Some(LayerKind::Paint)
                }
                _ => true,
            };
            keep.push(ok);
        }
        let mut k = keep.iter();
        self.layers.retain(|_| k.next().copied().unwrap_or(true));
        for l in &mut self.layers {
            if l.kind != LayerKind::Mask
                && (l.parent == Some(l.id) || l.parent.and_then(kind_of) != Some(LayerKind::Group))
            {
                l.parent = None;
            }
        }
        // groups inside themselves are taken out
        for id in ids {
            let mut seen = std::collections::HashSet::new();
            let mut at = Some(id);
            while let Some(a) = at {
                if !seen.insert(a) {
                    if let Some(l) = self.layer_mut(a) {
                        l.parent = None;
                    }
                    break;
                }
                at = self.group_of(a);
            }
        }
        self.tidy();
        if self.paint_count() == 0 {
            self.add_layer();
        }
        self.fix_clips();
        if self.layer(self.current).is_none() {
            self.current = self.layers.last().map_or(LayerId(0), |l| l.id);
        }
        // a layer shown alone that can't show (hidden, or in a hidden group) leaves only the
        // background, the panel's boxes still ticked: such an artwork opens with every layer shown
        if self.solo.is_some_and(|s| !self.shows(s)) {
            self.solo = None;
        }
        // drawing assist was once the guide's, not each layer's: it goes to the current layer
        if self.guide.assisted && !self.layers.iter().any(|l| l.assisted) {
            let current = self.current;
            if let Some(l) = self.layer_mut(current) {
                l.assisted = true;
            }
        }
        let (current, ids): (LayerId, Vec<LayerId>) = (self.current, self.layers.iter().map(|l| l.id).collect());
        self.picked.retain(|p| *p != current && ids.contains(p));
        self
    }

    /// Orders the stack so each group's contents sit just below it and each mask just above its
    /// layer, keeping the order otherwise.
    fn tidy(&mut self) {
        let mut order = Vec::with_capacity(self.layers.len());
        self.emit(None, &mut order, 0);
        let mut old = std::mem::take(&mut self.layers);
        for id in order {
            if let Some(i) = old.iter().position(|l| l.id == id) {
                self.layers.push(old.swap_remove(i));
            }
        }
    }

    /// The ids of `group`'s members in stack order, each group's contents before it.
    fn emit(&self, group: Option<LayerId>, order: &mut Vec<LayerId>, depth: usize) {
        if depth > self.layers.len() {
            return;
        }
        for m in self.members(group) {
            if self.layer(m).is_some_and(|l| l.kind == LayerKind::Group) {
                self.emit(Some(m), order, depth + 1);
                order.push(m);
            } else {
                order.push(m);
                if let Some(mask) = self.layers.iter().find(|l| l.kind == LayerKind::Mask && l.parent == Some(m)) {
                    order.push(mask.id);
                }
            }
        }
    }

    /// Every layer id, for checking what the renderer must keep.
    pub fn layer_ids(&self) -> impl Iterator<Item = LayerId> + '_ {
        self.layers.iter().map(|l| l.id)
    }

    /// The layers with pixels of their own (not groups).
    pub fn pixel_layer_ids(&self) -> impl Iterator<Item = LayerId> + '_ {
        self.layers.iter().filter(|l| l.kind != LayerKind::Group).map(|l| l.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_keeps_the_phones_spacing_and_offsets_and_no_more() {
        let text = |size: f32, v: f32| LayerText {
            size,
            kerning: v,
            tracking: v,
            leading: v,
            baseline: v,
            ..LayerText::default()
        };
        // ±500% kerning and tracking kept, more cut to it
        let t = text(100.0, -5.0).sanitized();
        assert_eq!((t.kerning, t.tracking), (-5.0, -5.0));
        let t = text(100.0, 9.0).sanitized();
        assert_eq!((t.kerning, t.tracking), (5.0, 5.0));
        // ±500 pixels of leading and raise at a 1-point size (1.83 px at 132 dpi): 273 sizes
        let small = 132.0 / 72.0;
        let t = text(small, -500.0 / small).sanitized();
        assert!((t.leading * small + 500.0).abs() < 0.01 && (t.baseline * small + 500.0).abs() < 0.01, "{t:?}");
        // never more than the most in pixels, or one size for big text (the tablet's ±100%)
        for size in [1.0f32, 1.83, 10.0, 183.0, 999.0, 1000.0, 1500.0, 4096.0] {
            let t = text(size, 1e9).sanitized();
            let most = TEXT_OFFSET_MOST_PX.max(size);
            assert!((t.leading * size - most).abs() <= most * 1e-5, "{size}: {t:?}");
            assert!((t.baseline * size - most).abs() <= most * 1e-5, "{size}: {t:?}");
            let t = text(size, -1.0).sanitized();
            assert_eq!((t.leading, t.baseline), (-1.0, -1.0), "one size always kept");
        }
        // a run alike, by its own size
        let run =
            TextRun { size: 2.0, kerning: -7.0, tracking: 0.5, baseline: 400.0, ..TextRun::default() }.sanitized();
        assert_eq!((run.kerning, run.tracking, run.baseline), (-5.0, 0.5, 400.0));
        let run = TextRun { size: 2.0, baseline: 900.0, ..TextRun::default() }.sanitized();
        assert_eq!(run.baseline, 500.0);
        // no numbers are none
        let t = text(f32::NAN, f32::NAN).sanitized();
        assert_eq!((t.size, t.kerning, t.tracking, t.leading, t.baseline), (64.0, 0.0, 0.0, 0.0, 0.0));
        let t = text(f32::INFINITY, f32::NEG_INFINITY).sanitized();
        assert_eq!((t.size, t.kerning, t.leading), (64.0, 0.0, 0.0));
        // a size grown after a wide leading was set keeps the leading within its new most
        let mut t = text(2.0, 400.0).sanitized();
        assert_eq!(t.leading, 400.0);
        t.size = 2000.0;
        let t = t.sanitized();
        assert_eq!(t.leading, 1.0);
        assert_eq!(text_offset_most(f32::NAN), TEXT_OFFSET_MOST_PX / 64.0);
    }

    #[test]
    fn a_stretch_running_down_is_kept_and_old_text_running_down_still_reads_so() {
        // a file from before a stretch could run its own way: its runs say nothing of
        // running down, the whole text does, and it reads as the whole of it down
        let old: LayerText = serde_json::from_str(
            r#"{"text":"abcd","vertical":true,"runs":[{"len":2,"size":30.0},{"len":2,"size":12.0}]}"#,
        )
        .unwrap();
        assert!(old.runs().iter().all(|r| r.vertical), "{:?}", old.runs());
        let old = old.sanitized();
        assert!(old.vertical && old.runs().iter().all(|r| r.vertical));
        assert_eq!(old.runs.len(), 2, "its stretches keep their own looks");
        // a stretch of a horizontal text running down, kept through its file: the
        // text still flows across, the stretch down, and the ones across leave the
        // field out
        let mut t = LayerText { text: "abcd".to_owned(), ..LayerText::default() };
        let base = t.run(0);
        t.set_runs(vec![
            TextRun { len: 1, ..base.clone() },
            TextRun { len: 2, vertical: true, ..base.clone() },
            TextRun { len: 1, ..base },
        ]);
        assert!(!t.vertical);
        let written = serde_json::to_string(&t).unwrap();
        assert_eq!(written.matches("\"vertical\":true").count(), 1, "{written}");
        let back: LayerText = serde_json::from_str(&written).unwrap();
        assert_eq!(back.sanitized(), t);
        // part of a text flowing down set across: it still flows down
        let mut down = LayerText { text: "abcd".to_owned(), vertical: true, ..LayerText::default() };
        let base = down.run(0);
        down.set_runs(vec![
            TextRun { len: 1, ..base.clone() },
            TextRun { len: 2, vertical: false, ..base.clone() },
            TextRun { len: 1, ..base },
        ]);
        assert!(down.vertical);
        assert_eq!(
            down.runs().iter().map(|r| (r.len, r.vertical)).collect::<Vec<_>>(),
            [(1, true), (2, false), (1, true)]
        );
        // all of it one way: that is the text's own direction, one look kept as none
        down.set_runs(vec![TextRun { len: 4, vertical: false, ..down.run(0) }]);
        assert!(!down.vertical && down.runs.is_empty());
    }

    #[test]
    fn a_mask_pixel_counts_by_its_brightness_and_greys_stay_as_they_are() {
        for g in 0..=255u8 {
            assert_eq!(mask_grey([g, g, g, 255]), g);
        }
        assert_eq!(mask_grey([255, 0, 0, 255]), 76);
        assert_eq!(mask_grey([0, 255, 0, 255]), 150);
        assert_eq!(mask_grey([0, 0, 255, 255]), 29);
    }

    #[test]
    fn a_layer_keeps_plugins_marks_through_its_file_and_reads_odd_ones_as_none() {
        const A: &str = "org.example.a";
        let mut d = Document::new(10, 10);
        let id = d.current();
        assert_eq!(d.layer(id).unwrap().mark(A), 0);
        assert!(d.set_mark(id, A, 3));
        assert!(!d.set_mark(id, A, 3), "as it was: nothing changed");
        assert!(!d.set_mark(LayerId(999), A, 1), "no such layer");
        assert!(!d.set_mark(id, "", 1), "no one's");
        // through the file, as it was
        let back: Document = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        assert_eq!(back.layer(id).unwrap().mark(A), 3);
        // taken off, the file holds none
        assert!(d.set_mark(id, A, 0));
        assert!(d.layer(id).unwrap().marks.is_empty());
        assert!(!serde_json::to_string(&d).unwrap().contains("marks"));
        // a layer keeps at most so many plugins' marks; one it keeps already still changes
        for i in 0..MOST_MARKS {
            assert!(d.set_mark(id, &format!("org.example.p{i}"), 1));
        }
        assert!(!d.set_mark(id, A, 1));
        assert!(d.set_mark(id, "org.example.p0", 7));
        // marks that aren't numbers by ids are none, the rest of the layer read as it was
        let mut json: serde_json::Value = serde_json::to_value(&d).unwrap();
        json["layers"][0]["marks"] = serde_json::json!("odd");
        let read: Document = serde_json::from_value(json).unwrap();
        assert!(read.layer(id).unwrap().marks.is_empty());
        assert_eq!(read.layer(id).unwrap().name, d.layer(id).unwrap().name);
    }

    #[test]
    fn new_document_has_one_current_layer() {
        let d = Document::new(0, 99_999);
        assert_eq!((d.width(), d.height()), (1, MAX_CANVAS_EDGE));
        assert_eq!(d.layers().len(), 1);
        assert_eq!(d.layers()[0].name, "Layer 1");
        assert_eq!(d.current(), d.layers()[0].id);
    }

    #[test]
    fn layers_go_above_the_current_one() {
        let mut d = Document::new(10, 10);
        let first = d.current();
        let second = d.add_layer();
        assert!(d.set_current(first));
        let third = d.add_layer();
        let order: Vec<LayerId> = d.layers().iter().map(|l| l.id).collect();
        assert_eq!(order, vec![first, third, second]);
        assert!(!d.set_current(LayerId(999)));
        assert_eq!(d.current(), third);
    }

    #[test]
    fn duplicate_delete_move() {
        let mut d = Document::new(10, 10);
        let a = d.current();
        d.set_opacity(a, 0.5);
        let b = d.duplicate_layer(a).unwrap();
        assert_eq!(d.layer(b).unwrap().opacity, 0.5);
        assert_eq!(d.layer(b).unwrap().name, d.layer(a).unwrap().name);
        assert_eq!(d.current(), b);
        assert!(d.move_layer(b, 0));
        assert_eq!(d.layers()[0].id, b);
        assert!(d.delete_layer(b));
        assert_eq!(d.current(), a);
        assert!(!d.delete_layer(a), "the last layer stays");
    }

    #[test]
    fn clipping_and_merge() {
        let mut d = Document::new(10, 10);
        let base = d.current();
        let mid = d.add_layer();
        let top = d.add_layer();
        assert!(!d.set_clipped(base, true));
        assert!(d.set_clipped(mid, true) && d.set_clipped(top, true));
        assert_eq!(d.clip_base(top), Some(base));
        assert_eq!(d.clip_base(base), None);
        assert_eq!(d.merge_target(top), Some(mid));
        assert_eq!(d.merge_target(base), None);
        assert!(d.finish_merge_down(top));
        assert_eq!(d.current(), mid);
        // moving a clipped layer to the bottom unclips it
        assert!(d.move_layer(mid, 0));
        assert!(!d.layers()[0].clipped);
    }

    #[test]
    fn masks_and_groups() {
        let mut d = Document::new(10, 10);
        let a = d.current();
        let b = d.add_layer();
        // a mask sits just above its layer and becomes current
        let m = d.add_mask(b).unwrap();
        assert_eq!(d.mask_of(b), Some(m));
        assert_eq!(d.current(), m);
        assert!(d.add_mask(b).is_none() && d.add_mask(m).is_none());
        // a new layer goes above the mask, not between
        let c = d.add_layer();
        assert_eq!(d.index_of(c), Some(3));
        assert_eq!(d.layer(c).unwrap().name, "Layer 4", "the mask counts in the number");
        // combine down: c and b (with its mask) in a group above them
        let g = d.combine_down(c).unwrap();
        assert_eq!(d.index_of(g), Some(4));
        assert_eq!(d.contents(g), vec![b, m, c]);
        assert_eq!(d.members(Some(g)), vec![b, c]);
        assert_eq!(d.group_of(m), Some(g));
        // merging needs neighbours in the same group, masked or not; clipping a paint layer below
        assert_eq!(d.merge_target(c), Some(b));
        assert!(d.can_clip(c) && !d.can_clip(b));
        // moved out to the bottom it leaves the group, and its mask comes with it
        assert!(d.move_layer(b, 0));
        assert_eq!(ids(&d), vec![b, m, a, c, g]);
        assert_eq!(d.group_of(b), None);
        assert_eq!(d.contents(g), vec![c]);
        // moved back under the group's entry it joins it
        assert!(d.move_layer(b, 2));
        assert_eq!(d.group_of(b), Some(g));
        // deleting a layer takes its mask; deleting the group takes everything in it
        assert!(d.delete_layer(g));
        assert_eq!(d.layers().len(), 1);
        assert_eq!(d.layers()[0].id, a);
        assert!(!d.delete_layer(a), "the last paint layer stays");
    }

    #[test]
    fn a_mask_is_linked_to_its_layer_until_unlinked() {
        let mut d = Document::new(10, 10);
        let a = d.current();
        let b = d.add_layer();
        // no mask yet: nothing to unlink, and a transform carries the layer alone
        assert!(!d.set_mask_linked(b, false));
        assert_eq!(d.transform_moved(&[b]), vec![b]);
        let m = d.add_mask(b).unwrap();
        // linked as added: transforming either half carries both
        assert!(d.mask_linked(b) && d.mask_linked(m));
        assert_eq!(d.transform_moved(&[b]), vec![b, m]);
        assert_eq!(d.transform_moved(&[m]), vec![m, b]);
        // both named (picked together) still once each
        assert_eq!(d.transform_moved(&[b, m]), vec![b, m]);
        // unlinked (by the mask's id, as the panel's chain does): each moves on its own,
        // unless both are named together
        assert!(d.set_mask_linked(m, false));
        assert!(!d.mask_linked(b) && !d.mask_linked(m));
        assert_eq!(d.transform_moved(&[b]), vec![b]);
        assert_eq!(d.transform_moved(&[m]), vec![m]);
        assert_eq!(d.transform_moved(&[b, m]), vec![b, m]);
        // another layer is untouched by the pair's state
        assert_eq!(d.transform_moved(&[a, b]), vec![a, b]);
        // saved unlinked, and read back so; a file from before the chain (no field) is linked
        let json = serde_json::to_string(&d).unwrap();
        assert!(json.contains("\"mask_linked\":false"), "{json}");
        let back: Document = serde_json::from_str(&json).unwrap();
        assert!(!back.mask_linked(b));
        let old: Document = serde_json::from_str(&json.replace(",\"mask_linked\":false", "")).unwrap();
        assert!(old.mask_linked(b), "an old file's masks move with their layers, as they did");
        // linked again, the field is left out of the file altogether
        assert!(d.set_mask_linked(b, true));
        assert!(!serde_json::to_string(&d).unwrap().contains("mask_linked"));
        // a locked mask stays put while its layer moves, linked or not
        assert!(d.set_locked(m, true));
        assert_eq!(d.transform_moved(&[b]), vec![b]);
        assert!(d.set_locked(m, false));
        // a fresh mask after the old one goes comes linked again
        assert!(d.set_mask_linked(b, false));
        assert!(d.delete_layer(m));
        let m2 = d.add_mask(b).unwrap();
        assert!(d.mask_linked(b) && d.mask_linked(m2));
        assert_eq!(d.transform_moved(&[b]), vec![b, m2]);
    }

    #[test]
    fn the_layer_cap_follows_the_canvas_size() {
        // the default 2 GiB, four layers' worth kept back: (2048 - 4 x 16) MiB / 16 MiB
        assert_eq!(Document::new(2048, 2048).layer_cap(), 124);
        // more than the budget kept back: one layer still
        assert_eq!(Document::new(16384, 16384).layer_cap(), 1);
        let d = Document::new(16384, 16384);
        assert!(!d.has_room(1), "its one layer is all it holds");
        // a small canvas: at most a thousand
        assert_eq!(Document::new(100, 100).layer_cap(), MOST_LAYERS);
    }

    #[test]
    fn the_layer_cap_is_as_measured_on_a_device_of_8_gb() {
        // Maximum Layers on a device of 8 GB, whose layers may take 4000 MiB, as measured: 306 at
        // 1488 x 2266, 894 at 1080 x 1080, the most (1000) at 600 x 600
        let eight_gb = 4000u64 << 20;
        assert_eq!(layer_cap_within(eight_gb, 1488, 2266), 306);
        assert_eq!(layer_cap_within(eight_gb, 1080, 1080), 894);
        assert_eq!(layer_cap_within(eight_gb, 600, 600), 1000);
        // 6103 x 1500: 110 there, and 34 on a device of about 2.8 GB, half of it for layers
        assert_eq!(layer_cap_within(eight_gb, 6103, 1500), 110);
        assert_eq!(layer_cap_within(1_400_000_000, 6103, 1500), 34);
        // no room for a layer once four are kept back: none to bring a file into, though a new
        // canvas still counts one
        assert_eq!(layer_room_within(2 << 30, 16384, 16384), 0);
        assert_eq!(layer_cap_within(2 << 30, 16384, 16384), 1);
        assert_eq!(layer_room_within(2 << 30, 8192, 8192), 4);
    }

    #[test]
    fn text_transformed_keeps_its_map_and_a_move_is_its_origin() {
        use crate::geom::{Affine, Vec2};
        let text = LayerText { text: "Hi".to_owned(), origin: [10.0, 20.0], ..LayerText::default() };
        // only moved: the origin moves, no map kept (nor written)
        let moved = text.clone().transformed(Affine::translate(Vec2::new(5.0, -3.0)));
        assert_eq!((moved.origin, moved.transform), ([15.0, 17.0], TEXT_UNMOVED));
        assert!(!serde_json::to_string(&moved).unwrap().contains("transform"));
        // turned and scaled: the map kept, carrying the text's own space onto the canvas
        let m = Affine::rotate(0.5).then(Affine::scale(2.0)).then(Affine::translate(Vec2::new(7.0, 9.0)));
        let turned = text.clone().transformed(m);
        assert_eq!(turned.origin, [10.0, 20.0]);
        assert_eq!(turned.matrix(), m);
        let p = turned.matrix().apply(Vec2::new(10.0, 20.0));
        assert!((p.x - m.apply(Vec2::new(10.0, 20.0)).x).abs() < 1e-4);
        // kept in a file and read back as it was; read from one written before it had a map, none
        let back: LayerText = serde_json::from_str(&serde_json::to_string(&turned).unwrap()).unwrap();
        assert_eq!(back, turned);
        let old: LayerText = serde_json::from_str(r#"{"text":"Hi","origin":[1.0,2.0]}"#).unwrap();
        assert_eq!(old.transform, TEXT_UNMOVED);
        // turned back again: only where it went is left, as its origin
        let back_again = turned.transformed(m.inverse().unwrap().then(Affine::translate(Vec2::new(1.0, 1.0))));
        assert_eq!(back_again.transform, TEXT_UNMOVED);
        assert!((back_again.origin[0] - 11.0).abs() < 1e-3 && (back_again.origin[1] - 21.0).abs() < 1e-3);
        // a map that is no number, or squashes the text flat, leaves it where it is laid out
        for bad in [[f32::NAN, 0.0, 0.0, 1.0, 0.0, 0.0], [1.0, 1.0, 1.0, 1.0, 0.0, 0.0], [0.0; 6]] {
            let t = LayerText { transform: bad, ..text.clone() }.sanitized();
            assert_eq!((t.transform, t.origin), (TEXT_UNMOVED, [10.0, 20.0]), "{bad:?}");
        }
    }

    #[test]
    fn text_layers_keep_their_text_until_rasterized() {
        let mut d = Document::new(100, 100);
        let base = d.current();
        let text = LayerText {
            text: "\n  Hello there\nsecond".to_owned(),
            size: f32::NAN,
            opacity: 3.0,
            ..LayerText::default()
        };
        let t = d.add_text_layer(text);
        assert_eq!(d.current(), t);
        let layer = d.layer(t).unwrap();
        assert_eq!(layer.name, "Hello there");
        let kept = layer.text.clone().unwrap();
        assert_eq!((kept.size, kept.opacity), (64.0, 1.0));
        assert!(!d.set_text(base, kept.clone()), "an ordinary layer has no text");
        assert!(d.set_text(t, LayerText { text: "Bye".to_owned(), ..kept }));
        assert_eq!(d.layer(t).unwrap().name, "Bye");
        // saved and read back
        let back: Document = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        assert_eq!(back.layer(t).unwrap().text, d.layer(t).unwrap().text);
        // a duplicate is a text layer too; merging another layer into it rasterizes it
        let copy = d.duplicate_layer(t).unwrap();
        assert!(d.layer(copy).unwrap().text.is_some());
        assert!(d.finish_merge_down(copy));
        assert!(d.layer(t).unwrap().text.is_none());
        assert!(!d.rasterize(t));
    }

    #[test]
    fn a_filter_layer_keeps_its_filter_and_values_in_the_file_and_takes_no_paint_or_merge() {
        let mut d = Document::new(100, 100);
        let base = d.current();
        let values = [("value".to_owned(), 0.25), ("touch_x".to_owned(), 50.0), ("bad".to_owned(), f32::NAN)];
        let f = d.add_filter_layer(LayerFilter::new("org.example.f.warm", values), "Warm 2");
        assert_eq!(d.current(), f);
        let layer = d.layer(f).unwrap();
        assert_eq!((layer.kind, layer.name.as_str()), (LayerKind::Paint, "Warm 2"));
        let kept = layer.filter.clone().unwrap();
        assert_eq!((kept.value("value"), kept.value("touch_x"), kept.value("bad")), (Some(0.25), Some(50.0), None));
        assert!(layer.drawn_from_data(), "no fill, adjustment or transform of its pixels");
        // set, within what it keeps
        assert!(d.set_filter_value(f, "value", -0.5));
        assert!(!d.set_filter_value(f, "value", f32::INFINITY));
        assert!(!d.set_filter_value(base, "value", 0.1), "an ordinary layer keeps none");
        for k in 0..20 {
            d.set_filter_value(f, &format!("k{k}"), 1.0);
        }
        assert_eq!(d.layer(f).unwrap().filter.as_ref().unwrap().values.len(), MOST_FILTER_VALUES);
        // the file keeps it; one from before has none, and an ordinary layer writes none
        let text = serde_json::to_string(&d).unwrap();
        let back: Document = serde_json::from_str(&text).unwrap();
        assert_eq!(back.layer(f).unwrap().filter, d.layer(f).unwrap().filter);
        assert!(!serde_json::to_string(d.layer(base).unwrap()).unwrap().contains("filter"));
        // a duplicate runs it too; it neither merges nor is merged into
        let copy = d.duplicate_layer(f).unwrap();
        assert_eq!(d.layer(copy).unwrap().filter, d.layer(f).unwrap().filter);
        assert_eq!(d.merge_target(copy), None);
        let above = d.add_layer();
        assert_eq!(d.merge_target(above), None);
        assert!(!d.rasterize(f), "nothing to rasterize");
        assert!(d.layer(f).unwrap().filter.is_some());
        // an editor's lists (interface 18), kept with it
        assert!(d.set_filter_table(f, "curves.1", &[0.0, 1.0, 1.0, 0.0]));
        assert!(!d.set_filter_table(f, "bad", &[f32::NAN]));
        assert!(!d.set_filter_table(f, "long", &vec![0.5; MOST_TABLE_NUMBERS + 1]));
        let back: Document = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        assert_eq!(back.layer(f).unwrap().filter.as_ref().unwrap().table("curves.1"), Some(&[0.0, 1.0, 1.0, 0.0][..]));
        // put back whole
        assert!(d.put_filter(f, kept.clone()));
        assert_eq!(d.layer(f).unwrap().filter.as_ref(), Some(&kept));
        assert!(!d.put_filter(base, kept));
    }

    #[test]
    fn a_plugin_s_layer_keeps_its_kind_in_the_file_and_its_data_beside_it() {
        let mut d = Document::new(100, 100);
        let base = d.current();
        let v = d.add_plugin_layer("org.example.vectors.vector".to_owned(), "Vector layer 2");
        assert_eq!(d.current(), v);
        assert_eq!(d.layer(v).unwrap().kind, LayerKind::Paint, "pixels to show, as any layer's");
        assert!(!d.set_plugin_data(base, Some(std::sync::Arc::new(vec![1]))), "an ordinary layer has none");
        assert!(d.set_plugin_data(v, Some(std::sync::Arc::new(vec![1, 2, 3]))));
        // the file names the kind, never the data
        let text = serde_json::to_string(&d).unwrap();
        assert!(text.contains("org.example.vectors.vector"));
        let back: Document = serde_json::from_str(&text).unwrap();
        let read = back.layer(v).unwrap().plugin.clone().unwrap();
        assert_eq!((read.kind.as_str(), read.data), ("org.example.vectors.vector", None));
        // a file from before has none, and an ordinary layer writes none
        assert!(!serde_json::to_string(d.layer(base).unwrap()).unwrap().contains("plugin"));
        // a duplicate shares the data until either changes; merged into, or rasterized, it's ordinary
        let copy = d.duplicate_layer(v).unwrap();
        assert_eq!(d.layer(copy).unwrap().plugin, d.layer(v).unwrap().plugin);
        assert!(d.finish_merge_down(copy));
        assert!(d.layer(v).unwrap().plugin.is_none());
        let w = d.add_plugin_layer("org.example.vectors.vector".to_owned(), "Vector layer 3");
        assert!(d.rasterize(w));
        assert!(d.layer(w).unwrap().plugin.is_none() && !d.rasterize(w));
    }

    #[test]
    fn a_smart_layer_keeps_its_picture_and_place_and_draws_from_the_original() {
        // a 4 × 2 picture, red green blue white over black grey yellow cyan, all opaque
        let px: Vec<u8> = [
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
            [255, 255, 255, 255],
            [0, 0, 0, 255],
            [128, 128, 128, 255],
            [255, 255, 0, 255],
            [0, 255, 255, 255],
        ]
        .concat();
        let smart = SmartImage::placed(4, 2, px.clone(), 8, 8).unwrap();
        // centred at its own size: columns 2..6, rows 3..5
        assert_eq!(smart.transform, [1.0, 0.0, 0.0, 1.0, 2.0, 3.0]);
        let drawn = smart.render(8, 8, SmartResample::Bilinear).unwrap();
        assert_eq!(&drawn[(3 * 8 + 2) * 4..(3 * 8 + 3) * 4], &[255, 0, 0, 255]);
        // a part of the canvas drawn on its own is that part of the whole drawing
        let rect = crate::geom::IRect::new(1, 2, 7, 6);
        let part = smart.render_part(8, 8, rect, SmartResample::Bilinear).unwrap();
        assert_eq!(part.len(), 6 * 4 * 4);
        for y in 0..4usize {
            assert_eq!(&part[y * 24..(y + 1) * 24], &drawn[((y + 2) * 8 + 1) * 4..((y + 2) * 8 + 7) * 4], "row {y}");
        }
        assert_eq!(&drawn[0..4], &[0, 0, 0, 0], "clear where the picture isn't");
        // scaled down to half and back up: drawn from the original, it is as it was
        let small = smart.with_transform(smart.affine().then(crate::geom::Affine::scale(0.5)));
        assert!(small.render(8, 8, SmartResample::Bilinear).unwrap().iter().any(|&v| v != 0));
        let back_up = small.with_transform(small.affine().then(crate::geom::Affine::scale(2.0)));
        assert_eq!(back_up.render(8, 8, SmartResample::Bilinear).unwrap(), drawn);
        // turned a quarter turn about its middle, its corners go with it
        let turned = smart.with_transform(
            smart
                .affine()
                .then(crate::geom::Affine::translate(crate::geom::Vec2::new(-4.0, -4.0)))
                .then(crate::geom::Affine::rotate(std::f32::consts::FRAC_PI_2))
                .then(crate::geom::Affine::translate(crate::geom::Vec2::new(4.0, 4.0))),
        );
        let corners = turned.corners();
        assert!((corners[0].x - 5.0).abs() < 1e-4 && (corners[0].y - 2.0).abs() < 1e-4, "{corners:?}");
        assert!(turned.render(8, 8, SmartResample::Bicubic).unwrap().iter().any(|&v| v != 0));
        // no picture, no drawing; a folded map is no smart layer
        let mut gone = smart.clone();
        gone.pixels = None;
        assert!(gone.render(8, 8, SmartResample::Bilinear).is_none());
        assert!(SmartImage::new(4, 2, px.clone(), crate::geom::Affine::scale(0.0)).is_none());
        assert!(SmartImage::new(4, 2, vec![0; 8], crate::geom::Affine::IDENTITY).is_none());

        let mut d = Document::new(8, 8);
        let base = d.current();
        assert!(!serde_json::to_string(d.layer(base).unwrap()).unwrap().contains("smart"));
        assert!(d.set_smart(base, Some(smart)));
        assert!(d.layer(base).unwrap().drawn_from_data());
        // the file keeps its size and place, never its pixels; read back, they are beside it
        let text = serde_json::to_string(&d).unwrap();
        assert!(text.contains("\"smart\""));
        let back: Document = serde_json::from_str(&text).unwrap();
        let read = back.layer(base).unwrap().smart.clone().unwrap();
        assert_eq!((read.width, read.height, read.transform), (4, 2, [1.0, 0.0, 0.0, 1.0, 2.0, 3.0]));
        assert!(read.pixels.is_none());
        // a file from before smart layers opens as an ordinary layer
        let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
        old["layers"][0].as_object_mut().unwrap().remove("smart");
        let old: Document = serde_json::from_value(old).unwrap();
        assert!(old.layer(base).unwrap().smart.is_none());
        // a duplicate shares the picture; rasterized, it is ordinary and stays so
        let copy = d.duplicate_layer(base).unwrap();
        assert_eq!(d.layer(copy).unwrap().smart, d.layer(base).unwrap().smart);
        assert!(d.rasterize(copy));
        assert!(d.layer(copy).unwrap().smart.is_none() && !d.rasterize(copy));
        // merged into, the layer below is ordinary
        assert!(d.finish_merge_down(copy));
        assert!(d.layer(base).unwrap().smart.is_none());
    }

    fn ids(d: &Document) -> Vec<LayerId> {
        d.layers().iter().map(|l| l.id).collect()
    }

    #[test]
    fn a_masked_layer_merges_down_and_both_masks_go() {
        let mut d = Document::new(10, 10);
        let a = d.current();
        let a_mask = d.add_mask(a).unwrap();
        assert!(d.set_current(a));
        let b = d.add_layer();
        let b_mask = d.add_mask(b).unwrap();
        assert_eq!(ids(&d), vec![a, a_mask, b, b_mask]);
        assert_eq!(d.merge_target(b), Some(a));
        assert!(d.finish_merge_down(b));
        assert_eq!((ids(&d), d.current()), (vec![a], a));
        // a group's Merge Down takes its top layer into the one under it, masked or not; the
        // group stays, emptied, and current
        let c = d.add_layer();
        let g = d.combine_down(c).unwrap();
        assert_eq!(ids(&d), vec![a, c, g]);
        let a_mask = d.add_mask(a).unwrap();
        assert_eq!((d.group_merge_pair(g), d.merge_target(g)), (Some((c, a)), Some(a)));
        assert!(d.finish_merge_down(g));
        assert_eq!((ids(&d), d.current()), (vec![a, g], g));
        assert!(d.layer(a_mask).is_none());
    }

    #[test]
    fn a_group_s_merge_down_merges_its_top_layer() {
        let mut d = Document::new(10, 10);
        let a = d.current();
        let b = d.add_layer();
        let c = d.add_layer();
        // b and c in a group above a: c goes into b, in the group
        let g = d.combine_down(c).unwrap();
        assert_eq!(ids(&d), vec![a, b, c, g]);
        assert_eq!(d.group_merge_pair(g), Some((c, b)));
        assert!(d.finish_merge_down(g));
        assert_eq!((ids(&d), d.current()), (vec![a, b, g], g));
        // its last layer goes into a, outside it; then empty, it has nothing to merge
        assert_eq!(d.group_merge_pair(g), Some((b, a)));
        assert!(d.finish_merge_down(g));
        assert_eq!(ids(&d), vec![a, g]);
        assert_eq!(d.merge_target(g), None);
    }

    #[test]
    fn groups_nest_ungroup_and_flatten() {
        let mut d = Document::new(10, 10);
        let a = d.current();
        let b = d.add_layer();
        let g = d.combine_down(b).unwrap();
        assert_eq!(ids(&d), vec![a, b, g]);
        // a layer above the group, combined down, joins it at its top
        assert!(d.set_current(g));
        let c = d.add_layer();
        assert_eq!(d.layer(c).unwrap().name, "Layer 4", "the group counts in the number");
        assert_eq!(d.group_of(c), None);
        assert_eq!(d.combine_down(c), Some(g));
        assert_eq!(ids(&d), vec![a, b, c, g]);
        // inside, combining makes a group in the group
        let inner = d.combine_down(c).unwrap();
        assert_eq!(ids(&d), vec![a, b, c, inner, g]);
        assert_eq!((d.depth(c), d.depth(inner), d.depth(a), d.max_depth()), (2, 1, 1, 2));
        assert_eq!(d.members(Some(g)), vec![a, inner]);
        assert_eq!((d.below(inner), d.merge_target(inner)), (Some(a), Some(b)));
        assert_eq!((d.below(b), d.merge_target(b)), (None, None));
        // a group moves with everything in it
        assert!(d.move_layer(inner, 0));
        assert_eq!(ids(&d), vec![b, c, inner, a, g]);
        assert_eq!(d.group_of(inner), Some(g));
        // ungrouping lifts the members one level; the top one becomes current
        assert!(d.set_current(g));
        assert!(d.ungroup(g));
        assert_eq!(ids(&d), vec![b, c, inner, a]);
        assert_eq!((d.current(), d.group_of(inner), d.depth(c)), (a, None, 1));
        // flattening leaves one layer where the group was, named after its bottom layer
        let flat = d.flatten(inner).unwrap();
        assert_eq!(ids(&d), vec![flat, a]);
        assert_eq!(d.layer(flat).unwrap().name, "Layer 2");
        assert_eq!(d.current(), flat);
        assert!(d.flatten(flat).is_none());
        // a group duplicates with everything in it; a layer with its mask
        let g = d.combine_down(a).unwrap();
        let m = d.add_mask(a).unwrap();
        let (copy, pairs) = d.duplicate(g).unwrap();
        assert_eq!(d.members(Some(copy)).len(), 2);
        assert_eq!(pairs.len(), 3);
        assert!(pairs.contains(&(m, d.mask_of(d.members(Some(copy))[1]).unwrap())));
        assert_eq!(d.index_of(copy), Some(d.layers().len() - 1));
    }

    #[test]
    fn repair_orders_groups_and_breaks_loops() {
        let mut d = Document::new(10, 10);
        let a = d.current();
        let b = d.add_layer();
        let g = d.combine_down(b).unwrap();
        // contents put back under their group, in their order
        let mut scrambled = d.clone();
        scrambled.layers.reverse();
        assert_eq!(ids(&scrambled.repaired()), vec![b, a, g]);
        // two groups inside each other
        assert!(d.set_current(g));
        let c = d.add_layer();
        let e = d.add_layer();
        let h = d.combine_down(e).unwrap();
        assert_eq!(ids(&d), vec![a, b, g, c, e, h]);
        let mut looped = d.clone();
        for l in &mut looped.layers {
            if l.id == g {
                l.parent = Some(h);
            }
            if l.id == h {
                l.parent = Some(g);
            }
        }
        let fixed = looped.repaired();
        assert_eq!(fixed.layers().len(), 6);
        assert!(fixed.max_depth() <= 2);
    }

    #[test]
    fn a_group_shown_alone_shows_what_is_in_it_and_one_that_cant_show_opens_without_solo() {
        let mut d = Document::new(10, 10);
        let below = d.current();
        let a = d.add_layer();
        let b = d.add_layer();
        let m = d.add_mask(b).unwrap();
        assert!(d.set_current(a));
        assert!(d.toggle_pick(b));
        let g = d.group_chosen().unwrap();
        assert!(d.set_current(g));
        let above = d.add_layer();
        d.solo = Some(g);
        for id in [g, a, b, m] {
            assert!(!d.soloed_out(id), "{id:?} is in the group shown alone");
        }
        assert!(d.soloed_out(below) && d.soloed_out(above));
        // nested: the outer group's layers show, the group around it too
        assert!(d.set_current(g));
        assert!(d.toggle_pick(below));
        let outer = d.group_chosen().unwrap();
        assert!(!d.soloed_out(outer) && !d.soloed_out(a) && d.soloed_out(below));
        d.solo = Some(outer);
        assert!(!d.soloed_out(below) && !d.soloed_out(a) && d.soloed_out(above));
        // saved shown alone and showing: kept
        d.solo = Some(g);
        assert_eq!(d.clone().repaired().solo, Some(g));
        // saved shown alone but hidden, or in a hidden group: every layer shows again on opening
        let mut hidden = d.clone();
        hidden.set_visible(g, false);
        assert_eq!(hidden.repaired().solo, None);
        let mut inside = d.clone();
        inside.solo = Some(a);
        assert_eq!(inside.clone().repaired().solo, Some(a));
        inside.set_visible(outer, false);
        let fixed = inside.repaired();
        assert_eq!(fixed.solo, None);
        assert_eq!(fixed.layers().len(), d.layers().len());
    }

    #[test]
    fn what_is_drawn_on_a_layer_is_seen_only_if_nothing_hides_it_or_leaves_it_out() {
        let mut d = Document::new(10, 10);
        let below = d.current();
        let a = d.add_layer();
        let m = d.add_mask(a).unwrap();
        assert!(d.set_current(a));
        let g = d.group_chosen().unwrap();
        for id in [below, a, m, g] {
            assert!(d.in_picture(id), "{id:?}");
        }
        // a group it is in hidden, or for a mask its layer
        d.set_visible(g, false);
        assert!(!d.in_picture(a) && !d.in_picture(m) && d.layer(a).unwrap().visible);
        d.set_visible(g, true);
        d.set_visible(a, false);
        assert!(!d.in_picture(m) && d.layer(m).unwrap().visible);
        d.set_visible(a, true);
        // another layer shown alone
        d.solo = Some(below);
        assert!(d.in_picture(below) && !d.in_picture(a) && !d.in_picture(m));
        // a mask shown alone shows its layer with it (not only the background)
        d.solo = Some(m);
        assert!(d.in_picture(a) && d.in_picture(m) && d.in_picture(g) && !d.in_picture(below));
        // one shown alone on a hidden layer can't show: it opens with every layer shown
        d.set_visible(a, false);
        assert_eq!(d.clone().repaired().solo, None);
    }

    #[test]
    fn a_change_goes_unseen_on_a_hidden_layer_in_a_hidden_group_or_a_group_holding_one() {
        let mut d = Document::new(10, 10);
        let below = d.current();
        let a = d.add_layer();
        let m = d.add_mask(a).unwrap();
        assert!(d.set_current(a));
        let inner = d.group_chosen().unwrap();
        assert!(d.set_current(inner));
        let outer = d.group_chosen().unwrap();
        for id in [below, a, m, inner, outer] {
            assert_eq!(d.unseen(id), None, "{id:?}");
        }
        // hidden itself; a mask on a hidden layer; anything in a hidden group, at any depth
        d.set_visible(a, false);
        assert_eq!(d.unseen(a), Some(Unseen::Itself));
        assert_eq!(d.unseen(m), Some(Unseen::MaskLayer));
        // a group with something hidden in it, at any depth, a mask too
        assert_eq!(d.unseen(inner), Some(Unseen::Inside));
        assert_eq!(d.unseen(outer), Some(Unseen::Inside));
        d.set_visible(a, true);
        d.set_visible(m, false);
        assert_eq!(d.unseen(outer), Some(Unseen::Inside));
        assert_eq!(d.unseen(a), None, "a hidden mask leaves its layer seen");
        d.set_visible(m, true);
        d.set_visible(outer, false);
        assert_eq!(d.unseen(outer), Some(Unseen::Itself));
        for id in [a, m, inner] {
            assert_eq!(d.unseen(id), Some(Unseen::Group), "{id:?}");
        }
        d.set_visible(outer, true);
        // left out while another is shown alone, unless a layer picked with it shows
        d.solo = Some(below);
        assert_eq!(d.unseen(a), Some(Unseen::Solo));
        assert_eq!(d.unseen(below), None);
        assert!(d.set_current(a));
        assert!(d.toggle_pick(below));
        assert_eq!(d.unseen(a), None);
        d.solo = Some(outer);
        assert!(d.set_current(below));
        assert!(d.toggle_pick(a));
        assert_eq!(d.unseen(below), None);
        d.clear_picks();
        assert_eq!(d.unseen(below), Some(Unseen::Solo));
    }

    #[test]
    fn repair_drops_stray_masks_and_parents() {
        let mut d = Document::new(10, 10);
        let a = d.current();
        let m = d.add_mask(a).unwrap();
        let mut broken = d.clone();
        broken.layers.swap(0, 1);
        let fixed = broken.repaired();
        assert!(fixed.layer(m).is_none());
        let mut orphan = d.clone();
        orphan.layers[0].parent = Some(LayerId(999));
        assert_eq!(orphan.repaired().layers()[0].parent, None);
    }

    #[test]
    fn saves_and_repairs() {
        let mut d = Document::new(300, 200);
        let a = d.current();
        d.add_layer();
        d.set_blend(a, BlendMode::Multiply);
        let json = serde_json::to_string(&d).unwrap();
        let back: Document = serde_json::from_str(&json).unwrap();
        assert_eq!(back.clone().repaired(), d);
        // a broken file is made usable
        let broken = json.replace("\"current\":2", "\"current\":77").replace("\"width\":300", "\"width\":0");
        let fixed = serde_json::from_str::<Document>(&broken).unwrap().repaired();
        assert_eq!(fixed.width(), 1);
        assert!(fixed.layer(fixed.current()).is_some());
        let id = fixed.clone().add_layer();
        assert!(fixed.layer(id).is_none(), "new ids don't collide");
    }

    /// What holds in a document the app works on: ids unique; each group's parent a group in it
    /// and each mask's its paint layer just below; no group inside itself; each group's contents
    /// just below it; a paint layer; the current layer in it.
    fn assert_sound(d: &Document, why: &str) {
        let layers = d.layers();
        let ids: Vec<LayerId> = layers.iter().map(|l| l.id).collect();
        let unique: std::collections::HashSet<LayerId> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len(), "{why}: ids repeat");
        for (i, l) in layers.iter().enumerate() {
            assert_ne!(l.parent, Some(l.id), "{why}: {:?} its own parent", l.id);
            if l.kind == LayerKind::Mask {
                let below = i.checked_sub(1).and_then(|b| layers.get(b));
                assert!(
                    below.is_some_and(|b| Some(b.id) == l.parent && b.kind == LayerKind::Paint),
                    "{why}: mask {:?} not over its layer",
                    l.id
                );
            } else if let Some(p) = l.parent {
                assert_eq!(d.layer(p).map(|g| g.kind), Some(LayerKind::Group), "{why}: {:?}'s parent", l.id);
            }
            let mut at = d.group_of(l.id);
            for _ in 0..=layers.len() {
                at = at.and_then(|g| d.group_of(g));
            }
            assert_eq!(at, None, "{why}: {:?} inside a loop of groups", l.id);
            if l.kind == LayerKind::Group {
                let inside = d.contents(l.id);
                assert!(
                    inside.iter().rev().zip((0..i).rev()).all(|(id, j)| layers.get(j).map(|x| x.id) == Some(*id)),
                    "{why}: group {:?}'s contents not just below it",
                    l.id
                );
            }
        }
        assert!(layers.iter().any(|l| l.kind == LayerKind::Paint), "{why}: no paint layer");
        assert!(d.layer(d.current()).is_some(), "{why}: the current layer");
    }

    #[test]
    fn a_document_damaged_anyhow_repairs_into_one_that_holds_together() {
        for seed in 0u64..2000 {
            let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
            let mut next = |n: usize| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state % n.max(1) as u64) as usize
            };
            // a document worked on: layers, masks, groups, moves, copies and deletions
            let mut d = Document::new(64, 64);
            let work = |d: &mut Document, n: usize, next: &mut dyn FnMut(usize) -> usize| {
                for _ in 0..n {
                    let ids: Vec<LayerId> = d.layers().iter().map(|l| l.id).collect();
                    let any = ids.get(next(ids.len())).copied().unwrap_or(LayerId(0));
                    match next(9) {
                        0 | 1 => _ = d.add_layer(),
                        2 => _ = d.add_mask(any),
                        3 => _ = d.combine_down(any),
                        4 => _ = d.set_current(any),
                        5 => _ = d.duplicate_layer(any),
                        6 => _ = d.delete_layer(any),
                        7 => _ = d.move_layer(any, next(ids.len() + 1)),
                        _ => _ = d.ungroup(any),
                    }
                }
            };
            work(&mut d, 4 + next(20), &mut next);
            assert_sound(&d, &format!("seed {seed} worked on"));
            // its file damaged: parents, kinds, ids and the current layer changed, entries dropped,
            // repeated and swapped, groups put inside each other, fields and settings made unreadable
            let mut v = serde_json::to_value(&d).unwrap();
            let top = d.layers().iter().map(|l| l.id.0).max().unwrap_or(0) + 3;
            for _ in 0..1 + next(4) {
                let Some(layers) = v["layers"].as_array_mut() else { break };
                let n = layers.len();
                let i = next(n);
                match next(10) {
                    // a field of a layer, or a setting, no longer readable
                    8 => {
                        if let Some(fields) = layers[i].as_object_mut() {
                            let key = fields.keys().nth(next(fields.len())).cloned().unwrap_or_default();
                            fields.insert(key, "?".into());
                        }
                    }
                    9 => v[["guide", "animation", "profile"][next(3)]] = 7.into(),
                    // two groups inside each other
                    7 => {
                        let j = next(n);
                        let (a, b) = (layers[i]["id"].clone(), layers[j]["id"].clone());
                        layers[i]["kind"] = "Group".into();
                        layers[j]["kind"] = "Group".into();
                        layers[i]["parent"] = b;
                        layers[j]["parent"] = a;
                    }
                    0 => {
                        layers[i]["parent"] =
                            if next(3) == 0 { serde_json::Value::Null } else { (next(top as usize) as u64).into() }
                    }
                    1 => layers[i]["kind"] = ["Paint", "Group", "Mask"][next(3)].into(),
                    2 => layers[i]["id"] = (next(top as usize) as u64).into(),
                    3 if n > 1 => _ = layers.remove(i),
                    4 => {
                        let copy = layers[i].clone();
                        layers.insert(next(n + 1), copy);
                    }
                    5 => layers.swap(i, next(n)),
                    _ => v["current"] = (next(top as usize) as u64).into(),
                }
            }
            let Ok(damaged) = serde_json::from_value::<Document>(v) else { continue };
            let why = format!("seed {seed} repaired");
            // every paint layer and group kept (masks not over their layer may go; of entries
            // sharing an id, the first stands)
            let mut first = std::collections::HashSet::new();
            let kept: Vec<LayerId> = damaged
                .layers()
                .iter()
                .filter(|l| first.insert(l.id) && l.kind != LayerKind::Mask)
                .map(|l| l.id)
                .collect();
            let fixed = damaged.repaired();
            assert_sound(&fixed, &why);
            for id in kept {
                assert!(fixed.layer(id).is_some(), "{why}: {id:?} lost");
            }
            assert_eq!(fixed.clone().repaired(), fixed, "{why}: a second repair changes it");
            // and worked on after
            let mut after = fixed;
            work(&mut after, 10, &mut next);
            assert_sound(&after, &format!("seed {seed} worked on after its repair"));
        }
    }

    #[test]
    fn a_file_with_a_layer_or_setting_it_cant_read_opens_with_the_rest() {
        let mut d = Document::new(40, 30);
        let a = d.current();
        let b = d.add_layer();
        let c = d.add_layer();
        d.guide.assisted = true;
        let mut v = serde_json::to_value(&d).unwrap();
        // the middle layer's opacity and the guide no longer what they should be
        v["layers"][1]["opacity"] = "half".into();
        v["guide"] = 7.into();
        let back = serde_json::from_value::<Document>(v).unwrap().repaired();
        // the middle layer kept with what of it can be read, its opacity as a new layer's
        assert_eq!(ids(&back), vec![a, b, c]);
        assert_eq!(back.layer(b).map(|l| (l.name.as_str(), l.opacity)), d.layer(b).map(|l| (l.name.as_str(), 1.0)));
        assert_eq!(back.guide, crate::guide::Guide::default());
        assert_eq!((back.width(), back.height()), (40, 30));
    }

    #[test]
    fn blend_ids_round_trip_and_settings_validate() {
        for m in BlendMode::ALL {
            assert_eq!(BlendMode::from_id(m.id()), Some(m));
        }
        assert_eq!(BlendMode::ALL.iter().map(|m| m.id()).max(), Some(BlendMode::MAX_ID));
        let mut d = Document::new(10, 10);
        let a = d.current();
        assert!(!d.set_opacity(a, f32::NAN));
        assert!(d.set_opacity(a, 3.0));
        assert_eq!(d.layer(a).unwrap().opacity, 1.0);
        assert!(!d.rename(a, "   "));
        assert!(d.rename(a, " Sketch "));
        assert_eq!(d.layer(a).unwrap().name, "Sketch");
    }

    /// A layer showing its default is named in the language the document is told,
    /// group and mask too; renamed, its name stands through a language change;
    /// cleared, its default comes back, number and all, in the language now.
    #[test]
    fn default_names_follow_the_language_until_renamed_and_come_back_when_cleared() {
        let mut d = Document::new(10, 10);
        let first = d.current();
        let second = d.add_layer();
        let mask = d.add_mask(second).unwrap();
        let group = d.group_chosen().unwrap();
        assert_eq!(names(&d), ["Layer 1", "Layer 2", "Layer Mask", "New group"]);
        d.set_default_names("圖層 {0}", "新組", "圖層蒙版");
        assert_eq!(names(&d), ["圖層 1", "圖層 2", "圖層蒙版", "新組"], "defaults in the new language");
        assert!(d.rename(second, "天空"));
        assert!(d.rename(mask, "蒙版一"));
        d.set_default_names("Layer {0}", "New group", "Layer Mask");
        assert_eq!(names(&d), ["Layer 1", "天空", "蒙版一", "New group"], "renamed names stand");
        assert!(d.rename(second, ""));
        assert!(d.rename(mask, "  "));
        assert_eq!(names(&d), ["Layer 1", "Layer 2", "Layer Mask", "New group"], "cleared: defaults back");
        assert!(!d.rename(first, ""), "already showing its default: nothing to clear");
        d.set_default_names("圖層 {0}", "新組", "圖層蒙版");
        assert_eq!(names(&d), ["圖層 1", "圖層 2", "圖層蒙版", "新組"], "and following again");
        let _ = group;
        // the mark is kept in the file, and a file without it opens with names standing
        let text = serde_json::to_string(&d).unwrap();
        assert!(text.contains("default_name"), "the mark is saved");
        let back: Document = serde_json::from_str(&text).unwrap();
        assert_eq!(back.layer(second).unwrap().default_name, d.layer(second).unwrap().default_name);
        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        for layer in value["layers"].as_array_mut().unwrap() {
            layer.as_object_mut().unwrap().remove("default_name");
        }
        let old: Document = serde_json::from_value(value).unwrap();
        assert_eq!(names(&old), ["圖層 1", "圖層 2", "圖層蒙版", "新組"], "an old file's names stand");
        assert!(old.layers().iter().all(|l| l.default_name.is_none()));
    }

    /// A layer read from a file made before defaults were marked, renamed and then
    /// cleared, is given its kind's default, numbered by where it stands.
    #[test]
    fn clearing_an_unmarked_layer_gives_it_its_kind_s_default() {
        let mut d = Document::new(10, 10);
        let a = d.current();
        let b = d.add_layer();
        for l in d.layers_mut() {
            l.default_name = None;
        }
        assert!(d.rename(b, "Mine"));
        assert!(d.rename(b, ""));
        assert_eq!(d.layer(b).unwrap().name, "Layer 2");
        assert_eq!(
            d.layer(b).unwrap().default_name,
            Some(DefaultName::new(DEFAULT_LAYER, Some(2)))
        );
        assert!(d.rename(a, ""));
        assert_eq!(d.layer(a).unwrap().name, "Layer 1");
    }

    /// A stack of `n` paint layers named 1..n, bottom first; the top one current.
    fn stack(n: usize) -> (Document, Vec<LayerId>) {
        let mut d = Document::new(10, 10);
        let mut ids = vec![d.current()];
        for _ in 1..n {
            ids.push(d.add_layer());
        }
        for (i, id) in ids.iter().enumerate() {
            d.rename(*id, &(i + 1).to_string());
        }
        (d, ids)
    }

    fn names(d: &Document) -> Vec<String> {
        d.layers().iter().map(|l| l.name.clone()).collect()
    }

    fn strings(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| (*n).to_owned()).collect()
    }

    #[test]
    fn picks_toggle_and_never_hold_the_current_layer() {
        let (mut d, ids) = stack(4);
        let [a, b, c, top]: [LayerId; 4] = ids.try_into().unwrap();
        assert!(!d.toggle_pick(top));
        assert!(d.toggle_pick(a) && d.toggle_pick(c));
        assert_eq!(d.picked(), [a, c]);
        assert_eq!(d.chosen(), [a, c, top]);
        assert!(d.toggle_pick(c));
        assert_eq!(d.picked(), [a]);
        assert!(d.pick_all());
        assert_eq!(d.picked(), [a, b, c]);
        assert!(!d.pick_all());
        // a picked layer made current is no longer a pick
        d.set_current(b);
        assert_eq!(d.picked(), [a, c]);
        assert!(d.clear_picks() && !d.clear_picks());
    }

    #[test]
    fn picked_layers_group_where_the_top_one_was() {
        let (mut d, ids) = stack(5);
        let [one, _, three, _, five]: [LayerId; 5] = ids.try_into().unwrap();
        d.set_current(three);
        d.toggle_pick(one);
        d.toggle_pick(five);
        let g = d.group_chosen().unwrap();
        assert_eq!(names(&d), ["2", "4", "1", "3", "5", "New group"]);
        assert!([one, three, five].iter().all(|l| d.group_of(*l) == Some(g)));
        assert_eq!(d.current(), three);
        assert!(d.picked().is_empty());
    }

    #[test]
    fn picked_layers_duplicate_together_above_the_top_one() {
        let (mut d, ids) = stack(4);
        let [one, _, three, _]: [LayerId; 4] = ids.try_into().unwrap();
        d.set_current(three);
        d.toggle_pick(one);
        let pairs = d.duplicate_chosen().unwrap();
        assert_eq!(names(&d), ["1", "2", "3", "1", "3", "4"]);
        assert_eq!(pairs.len(), 2);
        // the copies are what is chosen now
        let copies: Vec<LayerId> = pairs.iter().map(|(_, c)| *c).collect();
        assert_eq!(d.chosen(), copies);
        assert_eq!(d.layer(d.current()).unwrap().name, "3");
    }

    #[test]
    fn items_lifted_out_go_into_another_document_with_what_goes_with_them() {
        // 1, 2 (with a mask), and a group holding 3 and 4
        let (mut d, ids) = stack(4);
        let [one, two, three, four]: [LayerId; 4] = ids.try_into().unwrap();
        let mask = d.add_mask(two).unwrap();
        d.set_current(three);
        d.toggle_pick(four);
        let group = d.group_chosen().unwrap();
        d.set_blend(two, BlendMode::Multiply);
        d.set_opacity(two, 0.4);
        d.set_clipped(two, true);
        d.set_reference(four, true);
        // the mask stands for its layer; the group takes what is in it, once
        let lifted = d.items_layers(&[group, mask, four, LayerId(999)]);
        let lifted_ids: Vec<LayerId> = lifted.iter().map(|l| l.id).collect();
        assert_eq!(lifted_ids, [two, mask, three, four, group]);
        assert!(lifted.iter().all(|l| l.id != one));
        assert_eq!(lifted.iter().find(|l| l.id == group).unwrap().parent, None);
        // into another document above its current layer: new ids, the same settings and shape
        let (mut e, _) = stack(2);
        let below = e.layers()[0].id;
        e.set_current(below);
        let pairs = e.insert_copies(&lifted, Landing::AboveCurrent).unwrap();
        assert_eq!(pairs.len(), 5);
        let copy = |old: LayerId| pairs.iter().find(|(g, _)| *g == old).map(|(_, c)| *c).unwrap();
        assert_eq!(names(&e), ["1", "2", "Layer Mask", "3", "4", "New group", "2"]);
        let two_copy = e.layer(copy(two)).unwrap();
        assert_eq!((two_copy.blend, two_copy.opacity, two_copy.clipped), (BlendMode::Multiply, 0.4, true));
        assert_eq!(e.mask_of(copy(two)), Some(copy(mask)));
        assert_eq!(e.group_of(copy(three)), Some(copy(group)));
        assert_eq!(e.group_of(copy(group)), None);
        // never the reference layer there; the top item current, the other picked
        assert!(e.reference().is_none());
        assert_eq!(e.current(), copy(group));
        assert_eq!(e.picked(), [copy(two)]);
    }

    #[test]
    fn layers_brought_in_land_on_top_or_where_dropped() {
        let (d, ids) = stack(2);
        let lifted = d.items_layers(&[ids[1]]);
        let (mut e, theirs) = stack(3);
        let group = {
            e.set_current(theirs[1]);
            e.group_chosen().unwrap()
        };
        e.set_current(theirs[1]);
        // at the top, in no group
        let pairs = e.insert_copies(&lifted, Landing::Top).unwrap();
        assert_eq!(e.layers().last().map(|l| l.id), Some(pairs[0].1));
        assert_eq!(e.group_of(pairs[0].1), None);
        // dropped onto a group's row, it goes in at its top
        let at = e.index_of(group).unwrap();
        let pairs = e.insert_copies(&lifted, Landing::Row(Place::Onto(group))).unwrap();
        assert_eq!(e.group_of(pairs[0].1), Some(group));
        assert_eq!(e.index_of(pairs[0].1), Some(at));
        // by the row under the group, it goes there, out of it
        let pairs = e.insert_copies(&lifted, Landing::Row(Place::Below(group))).unwrap();
        assert_eq!(e.group_of(pairs[0].1), None);
        assert_eq!(e.index_of(pairs[0].1), Some(e.unit(group).unwrap().start - 1));
        // a mask without its layer, or nothing, isn't put in
        let mut m = Document::new(10, 10);
        let mask = m.add_mask(m.current()).unwrap();
        let alone: Vec<Layer> = m.items_layers(&[mask]).into_iter().filter(|l| l.id == mask).collect();
        assert!(e.insert_copies(&alone, Landing::Top).is_none());
        assert!(e.insert_copies(&[], Landing::Top).is_none());
    }

    #[test]
    fn rows_let_go_by_a_group_go_in_only_among_its_layers_or_onto_its_row() {
        // top down: 4, the group (3, 2), 1
        let (mut d, ids) = stack(4);
        let [one, two, three, four]: [LayerId; 4] = ids.try_into().unwrap();
        d.set_current(three);
        d.toggle_pick(two);
        let group = d.group_chosen().unwrap();
        d.rename(group, "G");
        d.set_current(four);
        assert_eq!(names(&d), ["1", "2", "3", "G", "4"]);
        // under the group's row and its layers, or above the row under it: out of it
        assert!(d.move_to(four, Place::Below(group)));
        assert_eq!((names(&d), d.group_of(four)), (strings(&["1", "4", "2", "3", "G"]), None));
        assert!(d.move_to(four, Place::Above(group)));
        assert!(d.move_to(four, Place::Above(one)));
        assert_eq!((names(&d), d.group_of(four)), (strings(&["1", "4", "2", "3", "G"]), None));
        // by its layers: in it
        assert!(d.move_to(four, Place::Below(two)));
        assert_eq!((names(&d), d.group_of(four)), (strings(&["1", "4", "2", "3", "G"]), Some(group)));
        assert!(d.move_to(four, Place::Above(three)));
        assert_eq!((names(&d), d.group_of(four)), (strings(&["1", "2", "3", "4", "G"]), Some(group)));
        // above the group's row: out of it, over it
        assert!(d.move_to(four, Place::Above(group)));
        assert_eq!((names(&d), d.group_of(four)), (strings(&["1", "2", "3", "G", "4"]), None));
        // onto its row: in it at its top
        assert!(d.move_to(four, Place::Onto(group)));
        assert_eq!((names(&d), d.group_of(four)), (strings(&["1", "2", "3", "4", "G"]), Some(group)));
        assert!(!d.move_to(four, Place::Onto(group)), "where it is already, nothing changes");
        // a group never goes in itself, nor next to its own layers
        assert!(!d.move_to(group, Place::Below(two)));
        assert!(!d.move_to(group, Place::Onto(group)));
        // the whole group moves with what is in it, out of it at the bottom
        assert!(d.move_to(group, Place::Bottom));
        assert_eq!(names(&d), ["2", "3", "4", "G", "1"]);
        // a layer let go onto another: both in a new group there, the layer let go on top
        assert!(d.move_to(two, Place::Onto(one)));
        let new = d.group_of(one).unwrap();
        assert_eq!(d.group_of(two), Some(new));
        assert_eq!(names(&d), ["3", "4", "G", "1", "2", "New group"]);
        assert_eq!(d.group_of(new), None);
        // a mask's row stands for its layer: above it is above the mask
        let mask = d.add_mask(one).unwrap();
        assert!(d.move_to(three, Place::Above(mask)));
        assert_eq!(d.index_of(three), d.index_of(mask).map(|m| m + 1));
        assert_eq!(d.group_of(three), Some(new));
    }

    #[test]
    fn picked_layers_let_go_onto_a_layer_make_a_group_with_it() {
        let (mut d, ids) = stack(4);
        let [one, two, three, four]: [LayerId; 4] = ids.try_into().unwrap();
        d.set_current(four);
        d.toggle_pick(two);
        assert!(d.move_chosen_to(Place::Onto(one)));
        let group = d.group_of(one).unwrap();
        assert_eq!(names(&d), ["1", "2", "4", "New group", "3"]);
        assert!([two, four].iter().all(|id| d.group_of(*id) == Some(group)));
        assert_eq!(d.group_of(three), None);
        // picked again and let go under the group's row: out of it, in their order
        assert!(d.move_chosen_to(Place::Below(group)));
        assert_eq!(names(&d), ["2", "4", "1", "New group", "3"]);
        assert!([two, four].iter().all(|id| d.group_of(*id).is_none()));
    }

    #[test]
    fn picked_layers_move_together() {
        let (mut d, ids) = stack(5);
        let [one, _, three, _, _]: [LayerId; 5] = ids.try_into().unwrap();
        d.set_current(three);
        d.toggle_pick(one);
        // to the top of what is left: 2, 4, 5
        assert!(d.move_chosen(3));
        assert_eq!(names(&d), ["2", "4", "5", "1", "3"]);
        assert!(d.move_chosen(0));
        assert_eq!(names(&d), ["1", "3", "2", "4", "5"]);
    }

    #[test]
    fn picked_layers_delete_and_merge_into_the_bottom_one() {
        let (mut d, ids) = stack(4);
        let [one, two, three, four]: [LayerId; 4] = ids.try_into().unwrap();
        d.set_current(three);
        d.toggle_pick(one);
        assert_eq!(d.merge_chosen_plan(), Some((one, vec![three])));
        assert!(d.finish_merge_chosen(one, &[three]));
        assert_eq!(names(&d), ["1", "2", "4"]);
        assert_eq!(d.current(), one);
        d.toggle_pick(two);
        d.set_locked(four, true);
        d.toggle_pick(four);
        // a locked layer stops a merge, and a delete: nothing goes
        assert_eq!(d.merge_chosen_plan(), None);
        assert!(d.chosen_locked());
        assert!(!d.delete_chosen());
        assert_eq!(names(&d), ["1", "2", "4"]);
        // a locked layer in a chosen group stops it too
        d.set_locked(four, false);
        let group = d.group_chosen().unwrap();
        d.set_current(group);
        d.set_locked(two, true);
        assert!(d.chosen_locked() && !d.delete_chosen());
        d.set_locked(two, false);
        assert!(!d.chosen_locked());
    }

    #[test]
    fn picked_layers_merge_with_their_masks() {
        let (mut d, made) = stack(3);
        let [one, two, three]: [LayerId; 3] = made.try_into().unwrap();
        let one_mask = d.add_mask(one).unwrap();
        let three_mask = d.add_mask(three).unwrap();
        d.set_current(three);
        d.toggle_pick(one);
        assert_eq!(d.merge_chosen_plan(), Some((one, vec![three])));
        assert!(d.finish_merge_chosen(one, &[three]));
        assert_eq!(ids(&d), vec![one, two]);
        assert!(d.layer(one_mask).is_none() && d.layer(three_mask).is_none());
    }

    #[test]
    fn a_group_chosen_at_the_bottom_merges_whole() {
        // 1 and 2 in a group, 3 above it: 3 and 2 chosen take the group whole, the group first
        let (mut d, made) = stack(3);
        let [one, two, three]: [LayerId; 3] = made.try_into().unwrap();
        d.set_current(two);
        d.toggle_pick(one);
        let group = d.group_chosen().unwrap();
        assert!(d.choose_between(three, one));
        assert_eq!(d.merge_chosen_plan(), Some((group, vec![three])));
        // the group alone flattens
        d.set_current(group);
        d.clear_picks();
        assert_eq!(d.merge_chosen_plan(), Some((group, vec![])));
        // a group of one layer, alone, has nothing to merge
        let (mut d, made) = stack(2);
        let [_, two]: [LayerId; 2] = made.try_into().unwrap();
        d.set_current(two);
        let group = d.group_chosen().unwrap();
        d.set_current(group);
        assert_eq!(d.merge_chosen_plan(), None);
        // a locked layer in a chosen group stops it
        let (mut d, made) = stack(3);
        let [one, two, three]: [LayerId; 3] = made.try_into().unwrap();
        d.set_current(two);
        d.toggle_pick(one);
        let group = d.group_chosen().unwrap();
        d.set_locked(one, true);
        assert!(d.choose_between(three, group));
        assert_eq!(d.merge_chosen_plan(), None);
    }

    #[test]
    fn a_custom_pattern_is_kept_once_by_its_pixels_and_its_pixels_stay_out_of_the_file() {
        let pixels = vec![255, 0, 0, 255, 0, 255, 0, 255];
        let mut doc = Document::new(8, 8);
        let first = doc
            .keep_fx_pattern(FxPattern::new("Checks", 2, 1, pixels.clone()).unwrap())
            .unwrap();
        // the same picture brought in again, under another name: the one kept stands
        let again = doc
            .keep_fx_pattern(FxPattern::new("Other", 2, 1, pixels).unwrap())
            .unwrap();
        assert_eq!(first, again);
        assert_eq!(doc.patterns.len(), 1);
        assert_eq!(doc.fx_pattern(&first).unwrap().name, "Checks");
        // a different picture is another pattern; no picture is none
        assert!(doc.keep_fx_pattern(FxPattern::new("Blue", 1, 1, vec![0, 0, 255, 255]).unwrap()).is_some());
        assert_eq!(doc.patterns.len(), 2);
        assert!(FxPattern::new("Wrong", 2, 2, vec![0; 4]).is_none());
        assert!(FxPattern::new("Huge", MOST_FX_PATTERN_SIDE + 1, 1, vec![0; 4]).is_none());
        // tiled sampling: the second pixel, and round the tile again
        let pattern = doc.fx_pattern(&first).unwrap();
        assert_eq!(pattern.sample(1.5, 0.5, 1.0, 0.0, 0.0, 0.0), Some([0.0, 1.0, 0.0, 1.0]));
        assert_eq!(pattern.sample(3.5, 0.5, 1.0, 0.0, 0.0, 0.0), Some([0.0, 1.0, 0.0, 1.0]));
        // the file keeps the pattern's name, size and id, never its pixels
        let json = serde_json::to_string(&doc).unwrap();
        assert!(json.contains(&first) && json.contains("Checks"), "{json}");
        let back: Document = serde_json::from_str(&json).unwrap();
        assert_eq!(back.patterns.len(), 2);
        assert!(!back.patterns[0].has_pixels(), "its picture is the side file's to give back");
        // an old file, with no patterns field, opens with none
        let cut = json.find(r#","patterns":"#).unwrap();
        let old_json = format!("{}}}", &json[..cut]);
        let old: Document = serde_json::from_str(&old_json).unwrap();
        assert!(old.patterns.is_empty());
    }
    #[test]
    fn smart_filters_save_with_the_layer_and_an_old_file_opens_with_none() {
        let mut doc = Document::new(8, 8);
        let id = doc.layers[0].id;
        let mut item = SmartFilter::new(
            "org.example.blur",
            [("radius".to_owned(), 4.0)],
        );
        item.enabled = false;
        doc.layer_mut(id).unwrap().smart_filters.push(item);
        let json = serde_json::to_string(&doc).unwrap();
        assert!(json.contains("smart_filters"), "{json}");
        let back: Document = serde_json::from_str(&json).unwrap();
        let kept = &back.layers[0].smart_filters[0];
        assert_eq!((kept.filter.as_str(), kept.enabled, kept.value("radius")), ("org.example.blur", false, Some(4.0)));
        // a layer with none writes no field, as an old file has none to read
        let plain = serde_json::to_string(&Document::new(8, 8)).unwrap();
        assert!(!plain.contains("smart_filters"), "{plain}");
        let old: Document = serde_json::from_str(&plain).unwrap();
        assert!(old.layers[0].smart_filters.is_empty());
        // repaired: too many, nameless and unusable values are trimmed away
        let mut broken = doc.clone();
        let layer = broken.layer_mut(id).unwrap();
        layer.smart_filters = (0..MOST_SMART_FILTERS + 3)
            .map(|_| SmartFilter::new("org.example.blur", std::iter::empty()))
            .collect();
        layer.smart_filters.push(SmartFilter::new("", std::iter::empty()));
        layer.smart_filters[0].set("radius", f32::NAN);
        let fixed = broken.repaired();
        assert_eq!(fixed.layers[0].smart_filters.len(), MOST_SMART_FILTERS);
        assert_eq!(fixed.layers[0].smart_filters[0].value("radius"), None);
    }

}
