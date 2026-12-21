//! Text drawn in the core: a text layer's text laid out (wrapped, aligned and spaced) and its
//! letters drawn into the layer's pixels, with the fonts each app gives (its bundled face, the
//! system's, the user's own), so both apps draw text alike. Laid out as the Android app's
//! TextRenderer did with the platform's own layout: the box's top at the text's origin less its
//! baseline, each line as tall as the font's ascent and descent plus the leading, the letters
//! spaced by the tracking and kerning (in sizes), an outline as a stroke a twenty-fifth of the
//! size wide.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use cosmic_text::{
    Align, Attrs, Buffer, CacheKey, CacheKeyFlags, Family, FontSystem, LayoutGlyph, Metrics, Shaping, Style,
    SwashCache, SwashContent, Weight, fontdb,
};
use swash::scale::{Render, ScaleContext, Source};
use swash::zeno::{Angle, Cap, Format, Join, Stroke, Transform, Vector};

use procraft_engine::fx::{
    LayerFx, blend_colour, contour_curve, contour_curve_aa, distance_from_alpha, pattern_colour, pattern_value,
    spread_alpha_sigma,
};

use procraft_engine::geom::{Affine, IRect, Vec2};

use crate::text::{TextAlignment, TextInfo};

/// The bundled face, as text layers name it.
const INTER: &str = "inter";
/// An imported font's name in a text layer: this, then its file's path; a family of a collection
/// other than its first, then `#` and where in the file its faces start.
const FILE: &str = "file:";
/// An outline's width, as a fraction of the size.
const OUTLINE: f32 = 0.04;

/// The fonts text is drawn with, the glyphs drawn so far, the names standing for families (the
/// generic ones a platform maps to its own), and the files read in (path to the name of each of
/// its families and where in the file its faces start).
struct Fonts {
    system: FontSystem,
    glyphs: SwashCache,
    strokes: ScaleContext,
    aliases: HashMap<String, String>,
    files: HashMap<String, Vec<(String, u32)>>,
    /// Families handed in as bytes (the app's bundled faces): offered in the
    /// text tool's font list, so a layer set in one shows it chosen there —
    /// matching a PSD font to a bundled face is no use if the list has no
    /// row for it and only its style lights up.
    offered: Vec<String>,
}

/// Where the user's imported fonts are kept, and the typefaces they offer (by name): apart from
/// the fonts, so listing them never waits on text being drawn.
static IMPORTED: Mutex<(Option<std::path::PathBuf>, Vec<TextTypeface>)> = Mutex::new((None, Vec::new()));

fn imported() -> MutexGuard<'static, (Option<std::path::PathBuf>, Vec<TextTypeface>)> {
    IMPORTED.lock().unwrap_or_else(|e| e.into_inner())
}

fn fonts() -> MutexGuard<'static, Fonts> {
    static FONTS: OnceLock<Mutex<Fonts>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            Mutex::new(Fonts {
                system: FontSystem::new_with_locale_and_db("en-US".into(), fontdb::Database::new()),
                glyphs: SwashCache::new(),
                strokes: ScaleContext::new(),
                aliases: HashMap::new(),
                files: HashMap::new(),
                offered: Vec::new(),
            })
        })
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// The family names of faces `ids`.
fn families_of(db: &fontdb::Database, ids: &[fontdb::ID]) -> Vec<String> {
    let mut names: Vec<String> =
        ids.iter().filter_map(|id| db.face(*id)).filter_map(|f| f.families.first().map(|(n, _)| n.clone())).collect();
    names.dedup();
    names
}

/// Adds the fonts in `bytes` (a .ttf, .otf or a collection) to those text is drawn with; the
/// families they are.
#[uniffi::export]
pub fn add_text_font(bytes: Vec<u8>) -> Vec<String> {
    let mut f = fonts();
    let db = f.system.db_mut();
    let ids = db.load_font_source(fontdb::Source::Binary(Arc::new(bytes)));
    let families = families_of(db, &ids);
    for family in &families {
        if !f.offered.contains(family) {
            f.offered.push(family.clone());
        }
    }
    families
}

/// Adds the fonts in the file at `path`; the families they are (none if it can't be read).
#[uniffi::export]
pub fn add_text_font_file(path: String) -> Vec<String> {
    let mut f = fonts();
    add_file(&mut f, &path)
}

/// The family of the file at `path` whose faces start at `start`, as text layers name it.
fn file_family(path: &str, start: u32) -> String {
    if start == 0 { format!("{FILE}{path}") } else { format!("{FILE}{path}#{start}") }
}

fn add_file(f: &mut Fonts, path: &str) -> Vec<String> {
    let db = f.system.db_mut();
    let ids = db.load_font_source(fontdb::Source::File(path.into()));
    // the file's faces under families of their own (their names in text layers), so text set in
    // one draws in this file and not in another font of the same family
    let mut families: Vec<(String, u32)> = Vec::new();
    for id in ids {
        let Some(mut info) = db.face(id).cloned() else { continue };
        let name = info.families.first().map(|(n, _)| n.clone()).unwrap_or_default();
        let start = families.iter().find(|(n, _)| *n == name).map_or(info.index, |&(_, start)| start);
        if !families.iter().any(|(n, _)| *n == name) {
            families.push((name, start));
        }
        db.remove_face(id);
        info.families = vec![(file_family(path, start), fontdb::Language::English_UnitedStates)];
        db.push_face_info(info);
    }
    let names = families.iter().map(|(name, _)| name.clone()).collect();
    if !families.is_empty() {
        f.files.insert(path.to_owned(), families);
    }
    names
}

/// The file a text layer's font names (`file:` then a path): the file of that name in the
/// imported fonts' folder, if it is there. A path anywhere else (another device's, or wherever a
/// received artwork says) is never opened.
fn font_file(font: &str) -> Option<std::path::PathBuf> {
    let path = font.strip_prefix(FILE)?;
    let name = path.rsplit(['/', '\\']).next()?.split('#').next();
    let name = name.filter(|n| !n.is_empty() && *n != "." && *n != "..")?;
    let at = imported().0.clone()?.join(name);
    at.is_file().then_some(at)
}

/// What a font file ends in: TrueType, OpenType, and collections of them.
const FONT_ENDINGS: [&str; 4] = ["ttf", "otf", "ttc", "otc"];

/// Whether `ending` is a font file's.
fn font_ending(ending: &str) -> bool {
    FONT_ENDINGS.iter().any(|e| ending.eq_ignore_ascii_case(e))
}

/// Whether `path` is named as a font file.
fn is_font(path: &std::path::Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(font_ending)
}

/// The font file at `path` read in and offered, in name order, as a typeface named by the file, or
/// a collection's families as typefaces by their own names; its first, none if it isn't a font.
fn offer_file(path: &std::path::Path) -> Option<TextTypeface> {
    let at = path.to_string_lossy().into_owned();
    let families = {
        let mut f = fonts();
        if !f.files.contains_key(&at) {
            add_file(&mut f, &at);
        }
        f.files.get(&at).cloned().unwrap_or_default()
    };
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let alone = families.len() == 1;
    let name = |family: String| if alone { stem.clone() } else { family };
    let offered: Vec<TextTypeface> = families
        .into_iter()
        .map(|(family, start)| TextTypeface { name: name(family), family: file_family(&at, start) })
        .collect();
    let list = &mut imported().1;
    for typeface in &offered {
        if !list.contains(typeface) {
            list.push(typeface.clone());
        }
    }
    list.sort_by_key(|t| t.name.to_lowercase());
    offered.into_iter().next()
}

/// Where the user's imported fonts are kept (a folder of the app's), the fonts already there read
/// in and offered (once a folder).
#[uniffi::export]
pub fn set_text_font_folder(dir: String) {
    let dir = std::path::PathBuf::from(dir);
    if imported().0.replace(dir.clone()).as_ref() == Some(&dir) {
        return;
    }
    let mut kept: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .map(|entries| entries.flatten().map(|e| e.path()).filter(|p| is_font(p)).collect())
        .unwrap_or_default();
    kept.sort_by_key(|p| p.to_string_lossy().to_lowercase());
    for path in kept {
        offer_file(&path);
    }
}

/// A font file the user chose (`bytes`, called `file_name`) kept in the fonts folder and offered:
/// the typeface text can take. None if it isn't a font (nothing is kept) or there is no folder.
#[uniffi::export]
pub fn import_text_font(bytes: Vec<u8>, file_name: String) -> Option<TextTypeface> {
    let dir = imported().0.clone()?;
    let safe: String = file_name.chars().filter(|c| c.is_alphanumeric() || " ._-".contains(*c)).collect();
    // its name and ending as the file's (TrueType unless it says otherwise)
    let (stem, ending) = match safe.rsplit_once('.') {
        Some((stem, ext)) if font_ending(ext) => (stem, ext.to_lowercase()),
        _ => (safe.as_str(), "ttf".to_owned()),
    };
    let stem = stem.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let stem = if stem.is_empty() { "Font" } else { stem };
    std::fs::create_dir_all(&dir).ok()?;
    // a font kept already under that name: the same file is offered again; another takes a name
    // of its own ("Name 2"), nothing kept overwritten
    let mut path = dir.join(format!("{stem}.{ending}"));
    for n in 2.. {
        match std::fs::read(&path) {
            Ok(kept) if kept == bytes => return offer_file(&path),
            Ok(_) => path = dir.join(format!("{stem} {n}.{ending}")),
            Err(_) => break,
        }
    }
    crate::storage::write(&path, bytes).ok()?;
    // a file that isn't a font is dropped (only this new one)
    let offered = offer_file(&path);
    if offered.is_none() {
        let _ = std::fs::remove_file(&path);
    }
    offered
}

/// The generic families text layers name (Android's), each drawn in the first of these the
/// system has: on Android its own, as its font list gives them.
const ANDROID_GENERIC: [(&str, &[&str]); 8] = [
    ("sans-serif", &["Roboto"]),
    ("sans-serif-condensed", &["Roboto Condensed", "Roboto"]),
    ("serif", &["Noto Serif"]),
    ("monospace", &["Droid Sans Mono"]),
    ("serif-monospace", &["Cutive Mono"]),
    ("casual", &["Coming Soon"]),
    ("cursive", &["Dancing Script"]),
    ("sans-serif-smallcaps", &["Carrois Gothic SC", "Roboto"]),
];

/// The same on a computer: Windows', macOS's and Linux's nearest.
const COMPUTER_GENERIC: [(&str, &[&str]); 8] = [
    ("sans-serif", &["Segoe UI", "Helvetica Neue", "DejaVu Sans", "Liberation Sans", "Noto Sans", "Arial"]),
    ("sans-serif-condensed", &["Arial Narrow", "Helvetica Neue", "DejaVu Sans Condensed", "Liberation Sans Narrow"]),
    ("serif", &["Times New Roman", "Times", "DejaVu Serif", "Liberation Serif", "Noto Serif", "Georgia"]),
    ("monospace", &["Consolas", "Menlo", "DejaVu Sans Mono", "Liberation Mono", "Courier New"]),
    ("serif-monospace", &["Courier New", "Courier", "Liberation Mono", "FreeMono"]),
    ("casual", &["Comic Sans MS", "Chalkboard SE", "Comic Neue"]),
    ("cursive", &["Segoe Script", "Snell Roundhand", "Apple Chancery", "URW Chancery L"]),
    ("sans-serif-smallcaps", &["Segoe UI", "Helvetica Neue", "DejaVu Sans", "Liberation Sans", "Arial"]),
];

/// Adds the system's own fonts, the generic families text layers name pointed at those of them
/// it has.
#[uniffi::export]
pub fn add_system_text_fonts() {
    let mut fonts = fonts();
    let db = fonts.system.db_mut();
    db.load_system_fonts();
    // the font library looks nowhere on Android: its fonts are in these folders
    if cfg!(target_os = "android") {
        for dir in ["/system/fonts", "/product/fonts", "/system_ext/fonts"] {
            db.load_fonts_dir(dir);
        }
    }
    let have: std::collections::HashSet<String> =
        db.faces().filter_map(|f| f.families.first().map(|(name, _)| name.clone())).collect();
    let generic = if cfg!(target_os = "android") { ANDROID_GENERIC } else { COMPUTER_GENERIC };
    for (name, choices) in generic {
        if let Some(found) = choices.iter().find(|c| have.contains(**c)) {
            fonts.aliases.insert(name.to_owned(), (*found).to_owned());
        }
    }
}

/// Text layers naming `name` (a platform's generic family, such as "serif") are drawn in
/// `family`.
#[uniffi::export]
pub fn set_text_family_alias(name: String, family: String) {
    fonts().aliases.insert(name, family);
}

/// Every family text can be drawn in, sorted, each once.
#[uniffi::export]
pub fn text_families() -> Vec<String> {
    let f = fonts();
    let mut names: Vec<String> =
        f.system.db().faces().filter_map(|face| face.families.first().map(|(n, _)| n.clone())).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names
}

/// The family a text layer's font name stands for.
fn family_name(f: &mut Fonts, font: &str) -> String {
    if font == INTER {
        return "Inter".to_owned();
    }
    if font.starts_with(FILE) {
        // an imported font, as kept in the fonts folder; missing, the sans serif
        if let Some(at) = font_file(font).map(|p| p.to_string_lossy().into_owned()) {
            if !f.files.contains_key(&at) {
                add_file(f, &at);
            }
            // a family the file has, else its first
            let start = font.rsplit_once('#').and_then(|(_, start)| start.parse().ok()).unwrap_or(0);
            if let Some(families) = f.files.get(&at) {
                let start = if families.iter().any(|&(_, s)| s == start) { start } else { 0 };
                return file_family(&at, start);
            }
        }
        return f.aliases.get("sans-serif").cloned().unwrap_or_else(|| "sans-serif".to_owned());
    }
    if let Some(alias) = f.aliases.get(font) {
        return alias.clone();
    }
    // a name from elsewhere (a PSD's PostScript family, say) that no face is
    // filed under exactly: the nearest face by name, so text imported before
    // matching existed still draws in its own font where the device has it
    match_font_in(f, font, "").map(|(family, _)| family).unwrap_or_else(|| font.to_owned())
}

/// How far a face of `weight` and `italic` is from the weight and slant asked for.
fn face_apart(weight: u16, italic: bool, want_weight: u16, want_italic: bool) -> u32 {
    u32::from(weight.abs_diff(want_weight)) + if italic == want_italic { 0 } else { 350 }
}

/// The nearest face filed under `family` to the weight and slant asked for: its weight
/// and whether it slants, none where no face is filed under that family.
fn nearest_face(f: &Fonts, family: &str, want_weight: u16, want_italic: bool) -> Option<(u16, bool)> {
    f.system
        .db()
        .faces()
        .filter(|face| face.families.iter().any(|(name, _)| name == family))
        .min_by_key(|face| face_apart(face.weight.0, face.style != fontdb::Style::Normal, want_weight, want_italic))
        .map(|face| (face.weight.0, face.style != fontdb::Style::Normal))
}

/// The family a run is drawn in at the weight and slant it asks for. An imported font's
/// faces are filed under their file, each weight commonly a file of its own, so a run
/// naming the regular file and asking for Bold (the B button changes the style, not the
/// file) is drawn in the bold file of the same family where the user imported one,
/// rather than in the regular face with the button lit and nothing changed.
fn family_for(f: &mut Fonts, font: &str, want_weight: u16, want_italic: bool) -> String {
    let family = family_name(f, font);
    if !font.starts_with(FILE) {
        return family;
    }
    let apart = |face: Option<(u16, bool)>| {
        face.map_or(u32::MAX, |(weight, italic)| face_apart(weight, italic, want_weight, want_italic))
    };
    let mine = apart(nearest_face(f, &family, want_weight, want_italic));
    if mine <= 150 {
        return family;
    }
    // the family this file declares, and the other files declaring it
    let declared = f
        .files
        .iter()
        .find_map(|(path, families)| {
            families
                .iter()
                .find(|(_, start)| file_family(path, *start) == family)
                .map(|(name, _)| name.clone())
        });
    let Some(declared) = declared else { return family };
    let mut best: Option<(u32, String)> = None;
    for (path, families) in &f.files {
        for (name, start) in families {
            if *name != declared {
                continue;
            }
            let other = file_family(path, *start);
            let score = apart(nearest_face(f, &other, want_weight, want_italic));
            if score < mine && best.as_ref().is_none_or(|(s, _)| score < *s) {
                best = Some((score, other));
            }
        }
    }
    best.map_or(family, |(_, other)| other)
}

/// A font name with case, spaces and separators taken out, for comparing a
/// Photoshop PostScript name ("ChiuKongGothicCL") with a face's family
/// ("ChiuKong Gothic CL").
fn font_key(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The family and style a PSD text layer's font comes in as, matched against
/// the fonts text can be drawn in (bundled, system and the user's imported):
/// by PostScript name, then family, nearest weight and slant. None where no
/// face answers to the name — the caller keeps the name and says a
/// substitute is used, so importing the font later can still match it.
pub(crate) fn match_imported_font(font: &str, style: &str) -> Option<(String, String)> {
    match_font_in(&mut fonts(), font, style)
}

fn match_font_in(f: &mut Fonts, font: &str, style: &str) -> Option<(String, String)> {
    let want_family = font_key(font);
    if want_family.is_empty() || font.starts_with(FILE) {
        return None;
    }
    // Photoshop tacks "Std"/"MT" onto some families (AdobeFanHeitiStd,
    // ArialMT); a face filed without the suffix is the same font
    let trimmed = ["std", "mt"].iter().find_map(|suf| want_family.strip_suffix(suf)).unwrap_or(&want_family);
    let (want_weight, want_italic) = weight_and_slant(style);
    let want_ps = font_key(&format!("{font}{style}"));
    let mut best: Option<(u32, String, String)> = None;
    let consider = |score: u32, family: String, face_style: String, best: &mut Option<(u32, String, String)>| {
        if best.as_ref().is_none_or(|(s, _, _)| score < *s) {
            *best = Some((score, family, face_style));
        }
    };
    for face in f.system.db().faces() {
        let weight = face.weight.0;
        let italic = face.style != fontdb::Style::Normal;
        let apart = u32::from(weight.abs_diff(want_weight)) + if italic == want_italic { 0 } else { 350 };
        let stored = face.families.first().map(|(n, _)| n.clone()).unwrap_or_default();
        // an imported file's faces are filed under the file; its own style
        // name is the face's, the file holding that one weight only
        let face_style = if stored.starts_with(FILE) {
            style_name(weight, italic)
        } else if style.is_empty() {
            style_name(weight, italic)
        } else {
            style.to_owned()
        };
        let ps = &face.post_script_name;
        if !ps.is_empty() {
            let key = font_key(ps);
            if key == want_ps || key == want_family {
                consider(apart, stored.clone(), face_style.clone(), &mut best);
                continue;
            }
        }
        for (name, _) in &face.families {
            let key = font_key(name);
            if key == want_family || key == trimmed {
                consider(1000 + apart, stored.clone(), face_style.clone(), &mut best);
            }
        }
    }
    // imported files: matched by the family the file itself declares
    for (path, families) in &f.files {
        for (name, start) in families {
            let key = font_key(name);
            if key == want_family || key == trimmed {
                consider(1000, file_family(path, *start), style.to_owned(), &mut best);
            }
        }
    }
    best.map(|(_, family, style)| (family, style))
}

/// A face's weight and slant as a style name ("Bold Italic").
fn style_name(weight: u16, italic: bool) -> String {
    let name = match weight {
        0..=150 => "Thin",
        151..=250 => "ExtraLight",
        251..=350 => "Light",
        351..=450 => "Regular",
        451..=550 => "Medium",
        551..=650 => "SemiBold",
        651..=750 => "Bold",
        751..=850 => "Heavy",
        _ => "Black",
    };
    if italic && name != "Regular" {
        format!("{name} Italic")
    } else if italic {
        "Italic".to_owned()
    } else {
        name.to_owned()
    }
}

/// A typeface the text tool offers: the name shown, and the family text layers name.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TextTypeface {
    pub name: String,
    pub family: String,
}

/// The typefaces every platform offers (each draws the generic ones in its own fonts), then the
/// bundled Inter, then the user's imported fonts by name.
#[uniffi::export]
pub fn text_typefaces() -> Vec<TextTypeface> {
    let imported = imported().1.clone();
    // the bundled faces handed in as bytes (Inter is already listed under
    // its own name), so the font list has a row for each and a layer set
    // in one — a PSD's matched font, say — shows the font chosen, not
    // only its style
    let mut bundled: Vec<TextTypeface> = fonts()
        .offered
        .iter()
        .filter(|family| family.as_str() != "Inter")
        .map(|family| TextTypeface { name: family.clone(), family: family.clone() })
        .collect();
    bundled.sort_by_key(|t| t.name.to_lowercase());
    bundled.dedup();
    [
        ("Sans Serif", "sans-serif"),
        ("Sans Serif Condensed", "sans-serif-condensed"),
        ("Serif", "serif"),
        ("Monospace", "monospace"),
        ("Serif Monospace", "serif-monospace"),
        ("Casual", "casual"),
        ("Cursive", "cursive"),
        ("Small Caps", "sans-serif-smallcaps"),
        ("Inter", INTER),
    ]
    .into_iter()
    .map(|(name, family)| TextTypeface { name: name.to_owned(), family: family.to_owned() })
    .chain(bundled)
    .chain(imported)
    .collect()
}

/// The styles each typeface offers, by name, lightest first, each upright then slanting.
#[uniffi::export]
pub fn text_styles() -> Vec<String> {
    ["Thin", "Light", "Regular", "Medium", "Bold", "Black"]
        .into_iter()
        .flat_map(|w| [w.to_owned(), if w == "Regular" { "Italic".to_owned() } else { format!("{w} Italic") }])
        .collect()
}

/// A style the text tool offers: its name (as [`text_styles`] gives it), its weight (100 to 900)
/// and whether it slants.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TextStyleFace {
    pub name: String,
    pub weight: u16,
    pub italic: bool,
}

/// The styles each typeface offers with each one's weight and slant, so an app finds the regular
/// and medium ones (and draws each name in its own weight) by these rather than by names of its
/// own, which may not match the core's.
#[uniffi::export]
pub fn text_style_faces() -> Vec<TextStyleFace> {
    text_styles()
        .into_iter()
        .map(|name| {
            let (weight, italic) = weight_and_slant(&name);
            TextStyleFace { name, weight, italic }
        })
        .collect()
}

/// A style's weight and whether it slants, by its name ("Thin" to "Black Italic").
fn weight_and_slant(style: &str) -> (u16, bool) {
    let italic = style.ends_with("Italic");
    let weight = match style.split_whitespace().next().unwrap_or("") {
        "Thin" => 100,
        "Light" => 300,
        "Medium" => 500,
        "SemiBold" | "DemiBold" => 600,
        "Bold" => 700,
        "ExtraBold" | "Heavy" => 800,
        "Black" => 900,
        _ => 400,
    };
    (weight, italic)
}

/// What is drawn: upper case if asked, one letter a line where it runs down (a blank line
/// between the text's own lines), a stretch running the other way standing as a line of its
/// own among them.
fn shown(t: &TextInfo) -> String {
    shown_mapped(t).0
}

/// A letter that stands across in a vertical column as part of its word (tate-chu-yoko): an
/// English letter, an Arabic digit or English punctuation (fullwidth letters and digits too).
fn inline_char(c: char) -> bool {
    c.is_ascii_graphic() || matches!(c, 'Ａ'..='Ｚ' | 'ａ'..='ｚ' | '０'..='９')
}

fn inline_letter(letter: &str) -> bool {
    let mut chars = letter.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => inline_char(c),
        _ => false,
    }
}

/// Whether a line of the shown vertical text stands across as a whole, upright and reading
/// left to right in its column: an English word, a number or English punctuation (a lone
/// English letter or digit stands upright in its cell, as a single letter in a column does).
fn vertical_inline(text: &str) -> bool {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => c.is_ascii_graphic() && !c.is_ascii_alphanumeric(),
        (Some(_), Some(_)) => text.chars().all(inline_char),
        _ => false,
    }
}

/// The text as drawn, character by character: upper case where its stretch asks, each with
/// the character of the text as typed it shows and whether its stretch runs down.
fn shown_chars(t: &TextInfo) -> Vec<(char, usize, bool)> {
    let flags: Vec<(bool, bool)> =
        t.each_run().iter().flat_map(|r| std::iter::repeat_n((r.all_caps, r.vertical), r.len as usize)).collect();
    let mut chars = Vec::with_capacity(t.text.len());
    for (i, c) in t.text.chars().enumerate() {
        let (caps, vertical) = flags.get(i).copied().unwrap_or((t.all_caps, t.vertical));
        if caps {
            chars.extend(c.to_uppercase().map(|u| (u, i, vertical)));
        } else {
            chars.push((c, i, vertical));
        }
    }
    chars
}

/// Which way the text's stretches run: any of it down, any of it across (its line breaks
/// neither). Text with no letters at all runs the way the whole of it says.
fn directions(t: &TextInfo) -> (bool, bool) {
    let (mut down, mut across) = (false, false);
    for (c, _, vertical) in shown_chars(t) {
        if c != '\n' && c != '\r' {
            if vertical {
                down = true;
            } else {
                across = true;
            }
        }
    }
    if !down && !across {
        (t.vertical, !t.vertical)
    } else {
        (down, across)
    }
}

/// A piece of the shown text laid out as one line of it: a stretch running across, one
/// letter's cell in a column, a word standing across in a column (see [`vertical_inline`]),
/// or nothing (an empty line of the text, or the break between two of them, kept so the
/// columns and the caret keep their places).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UnitKind {
    Across,
    Cell,
    Inline,
    Empty,
}

struct Unit {
    text: String,
    /// For each of its characters, the character of the text as typed it shows.
    sources: Vec<usize>,
    kind: UnitKind,
    /// Which of the text's own lines it is part of.
    paragraph: usize,
    /// The character of the text as typed it starts at (an empty one's place).
    at: usize,
}

/// The shown text in pieces (see [`Unit`]), in reading order, for text some of which runs
/// down: each stretch running across a piece of its own, each letter running down a cell
/// of its own but an English word, a number or English punctuation standing across in the
/// column as one piece, and a blank piece between the text's own lines (and for an empty
/// one of them).
fn units(t: &TextInfo) -> Vec<Unit> {
    use unicode_segmentation::UnicodeSegmentation;
    let chars = shown_chars(t);
    // its own lines, each with where it starts in the text as typed and the break after it
    let mut paragraphs: Vec<(usize, Vec<(char, usize, bool)>, Option<usize>)> = Vec::new();
    let (mut start, mut line) = (0usize, Vec::new());
    for (c, source, vertical) in chars {
        if c == '\n' {
            paragraphs.push((start, std::mem::take(&mut line), Some(source)));
            start = source + 1;
        } else {
            line.push((c, source, vertical));
        }
    }
    paragraphs.push((start, line, None));
    let mut out: Vec<Unit> = Vec::new();
    for (paragraph, (start, mut line, break_at)) in paragraphs.into_iter().enumerate() {
        if paragraph > 0 {
            // the break before it, as a blank piece
            let at = out.last().map_or(start, |_| start.saturating_sub(1));
            out.push(Unit { text: String::new(), sources: Vec::new(), kind: UnitKind::Empty, paragraph, at });
        }
        if line.last().is_some_and(|(c, _, _)| *c == '\r') {
            line.pop();
        }
        if line.is_empty() {
            out.push(Unit { text: String::new(), sources: Vec::new(), kind: UnitKind::Empty, paragraph, at: start });
            continue;
        }
        let mut i = 0usize;
        while i < line.len() {
            let vertical = line[i].2;
            let mut j = i + 1;
            while j < line.len() && line[j].2 == vertical {
                j += 1;
            }
            let stretch = &line[i..j];
            if !vertical {
                out.push(Unit {
                    text: stretch.iter().map(|c| c.0).collect(),
                    sources: stretch.iter().map(|c| c.1).collect(),
                    kind: UnitKind::Across,
                    paragraph,
                    at: stretch[0].1,
                });
            } else {
                // a letter a cell (a letter with its marks, or an emoji as joined, as
                // one), an English word, a number or English punctuation standing
                // across in the column as a whole
                let text: String = stretch.iter().map(|c| c.0).collect();
                let letters: Vec<&str> = text.graphemes(true).collect();
                // where each letter starts among the stretch's characters
                let mut starts: Vec<usize> = Vec::with_capacity(letters.len());
                let mut at = 0usize;
                for letter in &letters {
                    starts.push(at);
                    at += letter.chars().count();
                }
                let mut k = 0usize;
                while k < letters.len() {
                    let mut end = k + 1;
                    if inline_letter(letters[k]) {
                        while end < letters.len() && inline_letter(letters[end]) {
                            end += 1;
                        }
                    }
                    let piece: String = letters[k..end].concat();
                    // a lone English letter or digit stands upright in its cell
                    let kind = if vertical_inline(&piece) { UnitKind::Inline } else { UnitKind::Cell };
                    let from = starts[k];
                    let count = piece.chars().count();
                    out.push(Unit {
                        sources: stretch[from..from + count].iter().map(|c| c.1).collect(),
                        at: stretch[from].1,
                        text: piece,
                        kind,
                        paragraph,
                    });
                    k = end;
                }
            }
            i = j;
        }
        let _ = break_at;
    }
    out
}

/// What is drawn (see [`shown`]), and for each of its characters the character of the text it
/// shows (a break between pieces running down takes the next letter's, those between the
/// text's lines its own line break's).
fn shown_mapped(t: &TextInfo) -> (String, Vec<usize>) {
    let (down, _) = directions(t);
    if !down {
        return shown_chars(t).into_iter().map(|(c, source, _)| (c, source)).unzip();
    }
    let pieces = units(t);
    let (mut out, mut from) = (String::new(), Vec::new());
    for (i, piece) in pieces.iter().enumerate() {
        if i > 0 {
            out.push('\n');
            let before = &pieces[i - 1];
            from.push(if piece.kind == UnitKind::Empty {
                piece.at
            } else if before.kind == UnitKind::Empty {
                before.at
            } else {
                piece.at
            });
        }
        out.push_str(&piece.text);
        from.extend(&piece.sources);
    }
    (out, from)
}

/// Text laid out: its lines, the box's size, how the lines align, and how each of its runs looks
/// drawn (see [`RunLook`]). Vertical text's columns too (empty ones included, so the caret has
/// somewhere to stand in them), in the text's own line order: the first rightmost. `vertical`
/// is the way the text as a whole flows; `mixed` when some of it runs the other way, each
/// line saying which way it runs itself.
struct Laid {
    lines: Vec<Line>,
    width: f32,
    height: f32,
    align: TextAlignment,
    looks: Vec<RunLook>,
    vertical: bool,
    mixed: bool,
    columns: Vec<Column>,
    /// Where the caret stands in an empty line of mixed text: the character it is before
    /// and the box its line takes (left, top, width, height), and whether that line's
    /// column runs down.
    empty_places: Vec<(usize, [f32; 4], bool)>,
}

/// A column of vertical text: where its left edge stands from the box's left, how wide it is, and
/// where its letters start from the box's top (the alignment's doing; an empty column's is where
/// its first letter would stand).
struct Column {
    left: f32,
    width: f32,
    top: f32,
}

/// A run of text as drawn: its colour and opacity, its size, a stroke round its letters this wide
/// (outlined), its font's ascent and descent, its underline (offset below the baseline and
/// thickness) when underlined, and how far up its letters are raised (pixels) beside the first
/// run's (which raises the whole box).
struct RunLook {
    colour: [f32; 3],
    opacity: f32,
    size: f32,
    /// A hollow outline's stroke (the outline on, no stroke width of its own): no fill.
    stroke: Option<f32>,
    ascent: f32,
    descent: f32,
    underline: Option<(f32, f32)>,
    strikethrough: Option<(f32, f32)>,
    raise: f32,
    effects: procraft_engine::document::TextEffects,
    /// A stroke this wide round the letters in their own colour, making them bold where
    /// the family has no bold face to draw them in (0: a face of the weight asked for
    /// stands, or none was asked for).
    embolden: f32,
    /// The letters slant where the family has no italic face to draw them in.
    slant: bool,
}

/// A line as laid out: its baseline, top and bottom from the box's top (as tall as the tallest of
/// the fonts its letters are in), where its letters start and how wide they run, which of the
/// text's own lines it is part of (a long one wraps onto several), which column of vertical text
/// it stands in, and its glyphs (each with where its letters are in that line, in bytes, and its
/// run as its metadata). `turned` stands beside the glyphs: a vertical punctuation mark the
/// font has no vertical form for, drawn turned a quarter turn clockwise in its cell.
struct Line {
    baseline: f32,
    top: f32,
    bottom: f32,
    start: f32,
    width: f32,
    paragraph: usize,
    column: usize,
    glyphs: Vec<LayoutGlyph>,
    turned: Vec<bool>,
    /// How much each glyph is squeezed across to stand in its column (1: as drawn), beside
    /// the glyphs: a word standing across in a column longer than the column is wide is
    /// compressed into it (see [`vertical_inline`]).
    glyph_scale: Vec<f32>,
    /// A letter's cell in a column running down: its start and width are its column's, its
    /// top and bottom its place down it, and the caret stands across it.
    vertical: bool,
    /// An English word, number or English punctuation standing across in a column,
    /// upright and reading left to right, about a letter's height tall however long it
    /// is (see [`vertical_inline`]); its start and width are the word's own, squeezed
    /// into the column where it is longer than the column is wide.
    inline: bool,
}

/// Lays `t` out with fonts `f`, each run in its own look.
fn lay_out(f: &mut Fonts, t: &TextInfo) -> Laid {
    let runs = t.each_run();
    let first_raise = runs.first().map_or(0.0, |r| r.baseline * r.size.max(1.0));
    let leading = t.leading * t.size.max(1.0);
    let align = t.align;
    // no font read in yet (an app draws text before giving any): nothing to lay out, rather than
    // the layout's panic for want of a font
    if f.system.db().is_empty() {
        let size = t.size.max(1.0);
        let (ascent, descent) = (size * 0.97, size * 0.24);
        let looks = runs
            .iter()
            .map(|r| RunLook {
                colour: r.color,
                opacity: r.opacity,
                size: r.size.max(1.0),
                stroke: None,
                ascent,
                descent,
                underline: None,
                strikethrough: None,
                raise: 0.0,
                effects: r.effects.clone(),
                embolden: 0.0,
                slant: false,
            })
            .collect();
        return Laid {
            lines: Vec::new(),
            width: t.width.max(1.0),
            height: ascent + descent,
            align,
            looks,
            vertical: t.vertical,
            mixed: false,
            columns: Vec::new(),
            empty_places: Vec::new(),
        };
    }
    // each run's family, weight and slant, and how it looks drawn
    let faces: Vec<(String, u16, bool)> = runs
        .iter()
        .map(|r| {
            let (weight, italic) = weight_and_slant(&r.style);
            (family_for(f, &r.font, weight, italic), weight, italic)
        })
        .collect();
    let looks: Vec<RunLook> = runs
        .iter()
        .zip(&faces)
        .map(|(r, (family, weight, italic))| {
            let size = r.size.max(1.0);
            // the font's own ascent and descent, as a line's height before the leading
            let (ascent, descent, underline) = font_metrics(f, family, *weight, *italic, size);
            // the face that will actually stand for it: where the family has none of
            // the weight or slant asked for (a user's font imported at one weight, say,
            // and Bold or Italic picked), the letters are made bold or slanting
            // themselves rather than the pick lighting up and changing nothing
            let actual = nearest_face(f, family, *weight, *italic);
            let embolden = match actual {
                Some((face_weight, _)) if *weight >= 600 && face_weight + 150 < *weight => {
                    size * 0.05 * (f32::from(*weight - face_weight) / 300.0).clamp(0.5, 1.5)
                }
                _ => 0.0,
            };
            let slant = *italic && actual.is_some_and(|(_, face_italic)| !face_italic);
            RunLook {
                colour: r.color.map(|c| c.clamp(0.0, 1.0)),
                opacity: r.opacity.clamp(0.0, 1.0),
                size,
                // the hollow outline only when no stroke width is set: with one, the stroke
                // is drawn behind the fill and both show
                stroke: (r.outline && r.effects.stroke_width <= 0.0).then(|| (size * OUTLINE).max(1.0)),
                ascent: ascent * r.effects.scale_y,
                descent: descent * r.effects.scale_y,
                underline: r.underline.then_some((underline.0 * r.effects.scale_y, underline.1)),
                strikethrough: r.strikethrough.then_some((-ascent * 0.35 * r.effects.scale_y, underline.1)),
                raise: r.baseline * size - first_raise,
                effects: r.effects.clone(),
                embolden,
                slant,
            }
        })
        .collect();
    let attrs: Vec<Attrs> = runs
        .iter()
        .zip(&faces)
        .zip(&looks)
        .enumerate()
        .map(|(i, ((r, (family, weight, italic)), look))| {
            let mut attrs = Attrs::new()
                .family(Family::Name(family))
                .weight(Weight(*weight))
                .style(if *italic { Style::Italic } else { Style::Normal })
                .letter_spacing(r.tracking + r.kerning)
                .metrics(Metrics::new(look.size, (look.ascent + look.descent).max(1.0)))
                .metadata(i);
            // the small capitals family: lower case as small capitals where the font has them (a
            // computer's stand-ins for Android's small-capitals face do)
            {
                // the letters' OpenType switches (salt, ss01, liga, …), and the small
                // capitals family: lower case as small capitals where the font has them
                let mut features = cosmic_text::FontFeatures::new();
                if r.font == "sans-serif-smallcaps" {
                    features.enable(cosmic_text::FeatureTag::SMALL_CAPS);
                }
                for tag in r.effects.features.split(',') {
                    let tag = tag.trim().as_bytes();
                    if let Ok(tag) = <[u8; 4]>::try_from(tag) {
                        features.enable(cosmic_text::FeatureTag::new(&tag));
                    }
                }
                // vertical text takes the font's own vertical forms (vert): brackets and
                // quotes turned to stand in the column, ellipsis running down it, point
                // marks at the column's right where the font puts them there. A run that
                // asked for vrt2 itself keeps that instead, never both.
                if r.vertical && !r.effects.features.split(',').any(|tag| tag.trim() == "vrt2") {
                    features.enable(cosmic_text::FeatureTag::new(b"vert"));
                }
                if !features.features.is_empty() {
                    attrs = attrs.font_features(features);
                }
            }
            attrs
        })
        .collect();
    let Some(first) = attrs.first() else {
        return Laid {
            lines: Vec::new(),
            width: t.width.max(1.0),
            height: 1.0,
            align,
            looks,
            vertical: t.vertical,
            mixed: false,
            columns: Vec::new(),
            empty_places: Vec::new(),
        };
    };
    let first_look = looks.first().map_or((t.size.max(1.0), 0.0, 0.0), |l| (l.size, l.ascent, l.descent));
    // some of it running down and some across: each stretch laid out its own way and
    // the pieces stood together in the direction the text as a whole flows
    let (down, across) = directions(t);
    if down && across {
        return lay_out_mixed(f, t, &runs, looks, &attrs, first, leading, first_look);
    }
    let vertical = down;
    // the shown text in stretches of one run each
    let (text, sources) = shown_mapped(t);
    let run_of: Vec<usize> =
        runs.iter().enumerate().flat_map(|(i, r)| std::iter::repeat_n(i, r.len as usize)).collect();
    let run_at = |source: usize| run_of.get(source).copied().unwrap_or(0).min(attrs.len().saturating_sub(1));
    let mut spans: Vec<(std::ops::Range<usize>, usize)> = Vec::new();
    for ((at, c), source) in text.char_indices().zip(&sources) {
        let run = run_at(*source);
        match spans.last_mut() {
            Some((range, last)) if *last == run => range.end = at + c.len_utf8(),
            _ => spans.push((at..at + c.len_utf8(), run)),
        }
    }
    // a line with no letters is as tall as the run of the line break before it
    let breaks: Vec<usize> = std::iter::once(0)
        .chain(text.chars().zip(&sources).filter(|(c, _)| *c == '\n').map(|(_, s)| run_at(*s)))
        .collect();
    let aligned = match align {
        TextAlignment::Left => Align::Left,
        TextAlignment::Center => Align::Center,
        TextAlignment::Right => Align::Right,
        TextAlignment::Justify => Align::Justified,
    };
    let line_height = (first_look.1 + first_look.2).max(1.0);
    let mut buffer = Buffer::new(&mut f.system, Metrics::new(first_look.0, line_height));
    // without a width of its own, it is as wide as its longest line
    buffer.set_size(None, None);
    let pieces = spans.iter().filter_map(|(range, run)| Some((text.get(range.clone())?, attrs.get(*run)?.clone())));
    buffer.set_rich_text(pieces, first, Shaping::Advanced, Some(aligned));
    // a line break at the end starts a line, empty (as Android's layout has it), in the break's run
    if text.ends_with(['\n', '\r', '\u{85}', '\u{2029}']) {
        let run = sources.last().map_or(0, |s| run_at(*s));
        let mut line = cosmic_text::BufferLine::new(
            "",
            cosmic_text::LineEnding::None,
            cosmic_text::AttrsList::new(attrs.get(run).unwrap_or(first)),
            Shaping::Advanced,
        );
        line.set_align(Some(aligned));
        buffer.lines.push(line);
    }
    buffer.shape_until_scroll(&mut f.system, false);
    let natural = buffer.layout_runs().map(|r| r.line_w).fold(0.0f32, f32::max).ceil().max(1.0);
    // vertical text's width is its columns', worked out below; the buffer is left as
    // wide as its longest line so a word standing across in a column never wraps
    let width = if t.width > 0.0 && !vertical { t.width } else { natural };
    buffer.set_size(Some(width), None);
    buffer.shape_until_scroll(&mut f.system, false);
    // the letter spacing half before each letter and half after, as Android's layout spaces them
    // (the layout here puts it all after)
    let half = |g: &LayoutGlyph| runs.get(g.metadata).map_or(0.0, |r| (r.tracking + r.kerning) * r.size / 2.0);
    let mut lines: Vec<Line> = Vec::new();
    for run in buffer.layout_runs() {
        let (ascent, descent) = if run.glyphs.is_empty() {
            breaks
                .get(run.line_i)
                .and_then(|r| looks.get(*r))
                .map_or((first_look.1, first_look.2), |l| (l.ascent, l.descent))
        } else {
            run.glyphs
                .iter()
                .filter_map(|g| looks.get(g.metadata))
                .fold((0.0f32, 0.0f32), |(a, d), l| (a.max(l.ascent), d.max(l.descent)))
        };
        // as Android's layout: every line its ascent and descent, the leading between lines only
        // (the last line takes none, more or less)
        // running down, the tracking spaces the letters down their column
        let tracked = if vertical {
            lines
                .last()
                .and_then(|l| l.glyphs.last())
                .and_then(|g| runs.get(g.metadata))
                .map_or(0.0, |r| (r.tracking + r.kerning) * r.size)
        } else {
            0.0
        };
        let baseline = match lines.last() {
            Some(last) => last.baseline + (last.bottom - last.baseline + leading + ascent + tracked).max(1.0),
            None => ascent,
        };
        let mut glyphs: Vec<LayoutGlyph> = run
            .glyphs
            .iter()
            .map(|g| {
                let mut g = g.clone();
                g.x += half(&g);
                g
            })
            .collect();
        // the horizontal scale stretches each letter and the room it takes
        let scale_of = |g: &LayoutGlyph| looks.get(g.metadata).map_or(1.0, |l| l.effects.scale_x);
        let mut line_width = run.line_w;
        if glyphs.iter().any(|g| (scale_of(g) - 1.0).abs() > f32::EPSILON) {
            let advances: Vec<f32> = glyphs
                .iter()
                .enumerate()
                .map(|(i, g)| glyphs.get(i + 1).map_or(g.w, |next| next.x - g.x) * scale_of(g))
                .collect();
            let scaled: f32 = advances.iter().sum();
            // justified, the room between letters takes up the rest of the box
            let spread = if align == TextAlignment::Justify && scaled > 0.0 && scaled < width {
                width / scaled
            } else {
                1.0
            };
            let base = match align {
                TextAlignment::Center => (width - scaled * spread) / 2.0,
                TextAlignment::Right => width - scaled * spread,
                _ => glyphs.first().map_or(0.0, |g| g.x),
            };
            let mut x = base;
            for (g, advance) in glyphs.iter_mut().zip(&advances) {
                g.x = x;
                g.w *= scale_of(g);
                x += advance * spread;
            }
            line_width = scaled * spread;
        }
        // a word standing across in its column takes about a letter's height down it,
        // however long it is; squeezed into the column's width below, where it is longer
        let inline = vertical
            && text
                .split('\n')
                .nth(run.line_i)
                .is_some_and(vertical_inline);
        let top = baseline - ascent;
        let bottom = baseline + descent;
        lines.push(Line {
            baseline,
            top,
            bottom,
            start: glyphs.first().map_or(0.0, |g| g.x),
            width: line_width,
            paragraph: run.line_i,
            column: 0,
            turned: vec![false; glyphs.len()],
            glyph_scale: vec![1.0; glyphs.len()],
            vertical: vertical && !inline,
            inline,
            glyphs,
        });
    }
    if vertical {
        vertical_punctuation(f, &mut lines, &text, &looks);
        let assigned = line_columns(&lines, &text, &sources, t);
        return vertical_columns(lines, assigned, t.text.split('\n').count(), align, looks, leading, first_look);
    }
    let height = lines.last().map_or(first_look.1 + first_look.2, |l| l.bottom).max(1.0);
    Laid {
        lines,
        width,
        height,
        align,
        looks,
        vertical: false,
        mixed: false,
        columns: Vec::new(),
        empty_places: Vec::new(),
    }
}

/// A piece of text shaped on its own: its glyphs (their places in the piece, in bytes,
/// their runs as metadata), how wide it runs, and its fonts' ascent and descent.
struct Shaped {
    glyphs: Vec<LayoutGlyph>,
    width: f32,
    ascent: f32,
    descent: f32,
}

/// Shapes `text` (its characters showing `sources` of the text as typed, each in its run's
/// look) as lines of its own, wrapped at `wrap` pixels where that is given. The letter
/// spacing stands half before each letter and half after, and the horizontal scale
/// stretches each letter and the room it takes, as the whole text's layout has them.
#[allow(clippy::too_many_arguments)]
fn shape_piece(
    f: &mut Fonts,
    text: &str,
    sources: &[usize],
    runs: &[procraft_engine::document::TextRun],
    looks: &[RunLook],
    attrs: &[Attrs],
    first: &Attrs,
    run_of: &[usize],
    wrap: Option<f32>,
) -> Vec<Shaped> {
    let run_at = |source: usize| run_of.get(source).copied().unwrap_or(0).min(attrs.len().saturating_sub(1));
    let mut spans: Vec<(std::ops::Range<usize>, usize)> = Vec::new();
    for ((at, c), source) in text.char_indices().zip(sources) {
        let run = run_at(*source);
        match spans.last_mut() {
            Some((range, last)) if *last == run => range.end = at + c.len_utf8(),
            _ => spans.push((at..at + c.len_utf8(), run)),
        }
    }
    let first_look = looks.first().map_or((1.0, 1.0), |l| (l.ascent, l.descent));
    let mut buffer = Buffer::new(&mut f.system, Metrics::new(looks.first().map_or(1.0, |l| l.size), 1.0));
    buffer.set_size(None, None);
    let pieces = spans.iter().filter_map(|(range, run)| Some((text.get(range.clone())?, attrs.get(*run)?.clone())));
    buffer.set_rich_text(pieces, first, Shaping::Advanced, Some(Align::Left));
    buffer.shape_until_scroll(&mut f.system, false);
    if let Some(wrap) = wrap.filter(|w| *w > 0.0) {
        buffer.set_size(Some(wrap), None);
        buffer.shape_until_scroll(&mut f.system, false);
    }
    let half = |g: &LayoutGlyph| runs.get(g.metadata).map_or(0.0, |r| (r.tracking + r.kerning) * r.size / 2.0);
    buffer
        .layout_runs()
        .map(|run| {
            let (ascent, descent) = if run.glyphs.is_empty() {
                sources
                    .first()
                    .and_then(|s| looks.get(run_at(*s)))
                    .map_or(first_look, |l| (l.ascent, l.descent))
            } else {
                run.glyphs
                    .iter()
                    .filter_map(|g| looks.get(g.metadata))
                    .fold((0.0f32, 0.0f32), |(a, d), l| (a.max(l.ascent), d.max(l.descent)))
            };
            let mut glyphs: Vec<LayoutGlyph> = run
                .glyphs
                .iter()
                .map(|g| {
                    let mut g = g.clone();
                    g.x += half(&g);
                    g
                })
                .collect();
            let scale_of = |g: &LayoutGlyph| looks.get(g.metadata).map_or(1.0, |l| l.effects.scale_x);
            let mut width = run.line_w;
            if glyphs.iter().any(|g| (scale_of(g) - 1.0).abs() > f32::EPSILON) {
                let advances: Vec<f32> = glyphs
                    .iter()
                    .enumerate()
                    .map(|(i, g)| glyphs.get(i + 1).map_or(g.w, |next| next.x - g.x) * scale_of(g))
                    .collect();
                width = advances.iter().sum();
                let mut x = glyphs.first().map_or(0.0, |g| g.x);
                for (g, advance) in glyphs.iter_mut().zip(&advances) {
                    g.x = x;
                    g.w *= scale_of(g);
                    x += advance;
                }
            }
            Shaped { glyphs, width: width.max(0.0), ascent, descent }
        })
        .collect()
}

/// Text some of which runs down and some across, laid out: each stretch its own way (a
/// stretch running down a column of cells, a word in it standing across the column; a
/// stretch running across a row of letters), and the stretches stood together in the
/// direction the text as a whole flows. Flowing across, a column stands in its line like
/// a tall letter, the line growing to hold it and the letters after it following it;
/// flowing down, a row stands across its column, the column widening to hold it and the
/// columns after it moving over. A line break starts the next line or column as it does
/// in text running one way throughout.
#[allow(clippy::too_many_arguments)]
fn lay_out_mixed(
    f: &mut Fonts,
    t: &TextInfo,
    runs: &[procraft_engine::document::TextRun],
    looks: Vec<RunLook>,
    attrs: &[Attrs],
    first: &Attrs,
    leading: f32,
    first_look: (f32, f32, f32),
) -> Laid {
    let pieces = units(t);
    let run_of: Vec<usize> =
        runs.iter().enumerate().flat_map(|(i, r)| std::iter::repeat_n(i, r.len as usize)).collect();
    let paragraphs = t.text.split('\n').count().max(1);
    // where each of the text's own lines starts, as the core counts characters
    let mut starts: Vec<usize> = vec![0];
    for (i, c) in t.text.chars().enumerate() {
        if c == '\n' {
            starts.push(i + 1);
        }
    }
    let tracking_of = |piece: &Unit| {
        piece
            .sources
            .last()
            .and_then(|s| run_of.get(*s))
            .and_then(|r| runs.get(*r))
            .map_or(0.0, |r| (r.tracking + r.kerning) * r.size)
    };
    // a piece shaped, its glyphs' places in the piece as shown
    let shape = |f: &mut Fonts, piece: &Unit, wrap: Option<f32>| {
        shape_piece(f, &piece.text, &piece.sources, runs, &looks, attrs, first, &run_of, wrap)
    };
    // one line of a shaped piece, standing with its top at `top` and its letters from
    // `left`, in the box the line takes (`start`, `width`)
    let line_of = |shaped: Shaped, piece: usize, paragraph: usize, kind: UnitKind, top: f32, start: f32, width: f32| {
        let mut glyphs = shaped.glyphs;
        for g in &mut glyphs {
            g.x += left_of(kind, start, width, shaped.width);
        }
        Line {
            baseline: top + shaped.ascent,
            top,
            bottom: top + shaped.ascent + shaped.descent,
            start,
            width,
            paragraph: piece,
            column: paragraph,
            turned: vec![false; glyphs.len()],
            glyph_scale: vec![1.0; glyphs.len()],
            vertical: kind == UnitKind::Cell,
            inline: kind == UnitKind::Inline,
            glyphs,
        }
    };
    // where a shaped piece's letters start in the box its line takes: centred in a
    // column, at its left running across
    fn left_of(kind: UnitKind, start: f32, width: f32, shaped_width: f32) -> f32 {
        match kind {
            UnitKind::Cell | UnitKind::Inline => start + (width - shaped_width) / 2.0,
            _ => start,
        }
    }
    // a word standing across in a column, squeezed into the column's width where it is
    // longer than that: its line, with the squeeze beside its glyphs
    let inline_line = |mut shaped: Shaped, piece: usize, paragraph: usize, top: f32, left: f32, column: f32| {
        let squeeze = if shaped.width > column && shaped.width > 0.0 { column / shaped.width } else { 1.0 };
        let block = shaped.width * squeeze;
        let block_left = left + (column - block) / 2.0;
        let mut glyph_scale = Vec::with_capacity(shaped.glyphs.len());
        for g in &mut shaped.glyphs {
            g.x = block_left + g.x * squeeze;
            g.w *= squeeze;
            glyph_scale.push(squeeze);
        }
        Line {
            baseline: top + shaped.ascent,
            top,
            bottom: top + shaped.ascent + shaped.descent,
            start: block_left,
            width: block,
            paragraph: piece,
            column: paragraph,
            turned: vec![false; shaped.glyphs.len()],
            glyph_scale,
            vertical: false,
            inline: true,
            glyphs: shaped.glyphs,
        }
    };

    let mut lines: Vec<Line> = Vec::new();
    let mut empty_places: Vec<(usize, [f32; 4], bool)> = Vec::new();
    let (width, height, columns) = if t.vertical {
        // flowing down: each of the text's own lines a column, the first rightmost, a
        // stretch running across standing across its column
        struct Entry {
            piece: usize,
            kind: UnitKind,
            shaped: Shaped,
            gap_after: f32,
        }
        let mut columns: Vec<(f32, f32, Vec<Entry>)> = Vec::new(); // width, height, entries
        for paragraph in 0..paragraphs {
            let mut entries: Vec<Entry> = Vec::new();
            for (i, piece) in pieces.iter().enumerate().filter(|(_, p)| p.paragraph == paragraph) {
                if piece.kind == UnitKind::Empty {
                    continue;
                }
                let mut shaped = shape(f, piece, None).into_iter().next().unwrap_or(Shaped {
                    glyphs: Vec::new(),
                    width: 0.0,
                    ascent: first_look.1,
                    descent: first_look.2,
                });
                let mut gap_after = leading + if piece.kind == UnitKind::Across { 0.0 } else { tracking_of(piece) };
                // a space between words standing across in the column is a word gap,
                // not a whole letter's cell with its leading (OK SD1 stood far apart)
                if !piece.text.is_empty() && piece.text.chars().all(|c| c == ' ' || c == '\t') {
                    shaped.ascent *= 0.15;
                    shaped.descent *= 0.15;
                    gap_after *= 0.25;
                }
                entries.push(Entry { piece: i, kind: piece.kind, shaped, gap_after });
            }
            let column_width = entries
                .iter()
                .map(|e| match e.kind {
                    // a word across the column asks for a letter's width of it
                    UnitKind::Inline => e
                        .shaped
                        .glyphs
                        .iter()
                        .filter_map(|g| looks.get(g.metadata))
                        .map(|l| l.size)
                        .fold(first_look.0, f32::max),
                    _ => e.shaped.width,
                })
                .fold(first_look.0 * 0.5, f32::max);
            let height = if entries.is_empty() {
                first_look.1 + first_look.2
            } else {
                entries.iter().map(|e| e.shaped.ascent + e.shaped.descent).sum::<f32>()
                    + entries[..entries.len() - 1].iter().map(|e| e.gap_after).sum::<f32>()
            };
            columns.push((column_width, height, entries));
        }
        let gap = (first_look.0 * 0.25 + leading).max(1.0);
        let width =
            (columns.iter().map(|c| c.0).sum::<f32>() + gap * columns.len().saturating_sub(1) as f32).max(1.0);
        let height = columns.iter().map(|c| c.1).fold(1.0f32, f32::max);
        let mut placed: Vec<Column> = Vec::new();
        let mut taken = 0.0f32;
        for (paragraph, (column_width, column_height, entries)) in columns.into_iter().enumerate() {
            let left = width - taken - column_width;
            taken += column_width + gap;
            let top = match t.align {
                TextAlignment::Center => (height - column_height) / 2.0,
                TextAlignment::Right => height - column_height,
                _ => 0.0,
            };
            placed.push(Column { left, width: column_width, top });
            if entries.is_empty() {
                empty_places.push((
                    starts.get(paragraph).copied().unwrap_or(0),
                    [left, top, column_width, column_height],
                    true,
                ));
            }
            let mut y = top;
            for entry in entries {
                let cell_height = entry.shaped.ascent + entry.shaped.descent;
                let line = match entry.kind {
                    UnitKind::Inline => inline_line(entry.shaped, entry.piece, paragraph, y, left, column_width),
                    UnitKind::Cell => line_of(entry.shaped, entry.piece, paragraph, entry.kind, y, left, column_width),
                    _ => {
                        // across its column, centred in it where the column is wider
                        let start = left + (column_width - entry.shaped.width).max(0.0) / 2.0;
                        let width = entry.shaped.width;
                        line_of(entry.shaped, entry.piece, paragraph, entry.kind, y, start, width)
                    }
                };
                lines.push(line);
                y += cell_height + entry.gap_after;
            }
        }
        (width, height, placed)
    } else {
        // flowing across: each of the text's own lines a row (wrapped at the box's
        // width where it has one), a stretch running down standing in its row as a
        // column of its own, the row as tall as the tallest thing in it
        struct Item {
            width: f32,
            height: f32,
            lines: Vec<Line>,
        }
        let mut rows: Vec<(f32, f32, Vec<Item>, Option<usize>)> = Vec::new(); // width, height, items, empty line
        for paragraph in 0..paragraphs {
            let mut items: Vec<Item> = Vec::new();
            let mut i = 0usize;
            let mine: Vec<(usize, &Unit)> =
                pieces.iter().enumerate().filter(|(_, p)| p.paragraph == paragraph).collect();
            while i < mine.len() {
                let (piece_index, piece) = mine[i];
                match piece.kind {
                    UnitKind::Empty => i += 1,
                    UnitKind::Across => {
                        // a word at a time, so the row can wrap between words; a word
                        // wider than the box wraps by letters in its turn
                        let chars: Vec<(usize, char)> = piece.text.char_indices().collect();
                        let mut from = 0usize; // among the piece's characters
                        while from < chars.len() {
                            let mut to = from;
                            while to < chars.len() && !chars[to].1.is_whitespace() {
                                to += 1;
                            }
                            while to < chars.len() && chars[to].1.is_whitespace() {
                                to += 1;
                            }
                            if to == from {
                                to = from + 1;
                            }
                            let byte_from = chars[from].0;
                            let byte_to = chars.get(to).map_or(piece.text.len(), |c| c.0);
                            let word = &piece.text[byte_from..byte_to];
                            let sources = &piece.sources[from..to.min(piece.sources.len())];
                            let wrap = (t.width > 0.0).then_some(t.width);
                            let shaped_lines =
                                shape_piece(f, word, sources, runs, &looks, attrs, first, &run_of, wrap);
                            let width = shaped_lines.iter().map(|s| s.width).fold(0.0f32, f32::max);
                            let height = shaped_lines.iter().map(|s| s.ascent + s.descent).sum::<f32>()
                                + leading * shaped_lines.len().saturating_sub(1) as f32;
                            let mut y = 0.0f32;
                            let mut item_lines = Vec::new();
                            for mut shaped in shaped_lines {
                                for g in &mut shaped.glyphs {
                                    g.start += byte_from;
                                    g.end += byte_from;
                                }
                                let cell_height = shaped.ascent + shaped.descent;
                                item_lines.push(line_of(
                                    shaped,
                                    piece_index,
                                    paragraph,
                                    UnitKind::Across,
                                    y,
                                    0.0,
                                    width,
                                ));
                                y += cell_height + leading;
                            }
                            items.push(Item { width, height, lines: item_lines });
                            from = to;
                        }
                        i += 1;
                    }
                    UnitKind::Cell | UnitKind::Inline => {
                        // the whole stretch running down, one column
                        let mut cells: Vec<(usize, &Unit, Shaped)> = Vec::new();
                        while i < mine.len() && matches!(mine[i].1.kind, UnitKind::Cell | UnitKind::Inline) {
                            let (index, cell) = mine[i];
                            let shaped = shape(f, cell, None).into_iter().next().unwrap_or(Shaped {
                                glyphs: Vec::new(),
                                width: 0.0,
                                ascent: first_look.1,
                                descent: first_look.2,
                            });
                            cells.push((index, cell, shaped));
                            i += 1;
                        }
                        let column_width = cells
                            .iter()
                            .map(|(_, cell, shaped)| match cell.kind {
                                UnitKind::Inline => shaped
                                    .glyphs
                                    .iter()
                                    .filter_map(|g| looks.get(g.metadata))
                                    .map(|l| l.size)
                                    .fold(first_look.0, f32::max),
                                _ => shaped.width,
                            })
                            .fold(first_look.0 * 0.5, f32::max);
                        let mut y = 0.0f32;
                        let mut item_lines = Vec::new();
                        let last = cells.len() - 1;
                        for (n, (index, cell, shaped)) in cells.into_iter().enumerate() {
                            let word_gap = !cell.text.is_empty()
                                && cell.text.chars().all(|c| c == ' ' || c == '\t');
                            let cell_height = (shaped.ascent + shaped.descent)
                                * if word_gap { 0.15 } else { 1.0 };
                            let line = match cell.kind {
                                UnitKind::Inline => inline_line(shaped, index, paragraph, y, 0.0, column_width),
                                _ => line_of(shaped, index, paragraph, cell.kind, y, 0.0, column_width),
                            };
                            item_lines.push(line);
                            y += cell_height;
                            if n < last {
                                y += (leading + tracking_of(cell)) * if word_gap { 0.25 } else { 1.0 };
                            }
                        }
                        items.push(Item { width: column_width, height: y, lines: item_lines });
                    }
                }
            }
            if items.is_empty() {
                rows.push((0.0, first_look.1 + first_look.2, Vec::new(), Some(paragraph)));
                continue;
            }
            // the row, wrapped at the box's width where it has one
            let mut row: Vec<Item> = Vec::new();
            let mut row_width = 0.0f32;
            for item in items {
                if t.width > 0.0 && !row.is_empty() && row_width + item.width > t.width {
                    let height = row.iter().map(|it| it.height).fold(0.0f32, f32::max);
                    rows.push((row_width, height, std::mem::take(&mut row), None));
                    row_width = 0.0;
                }
                row_width += item.width;
                row.push(item);
            }
            if !row.is_empty() {
                let height = row.iter().map(|it| it.height).fold(0.0f32, f32::max);
                rows.push((row_width, height, row, None));
            }
        }
        let width = if t.width > 0.0 {
            t.width
        } else {
            rows.iter().map(|r| r.0).fold(1.0f32, f32::max)
        };
        let height = (rows.iter().map(|r| r.1).sum::<f32>() + leading * rows.len().saturating_sub(1) as f32).max(1.0);
        let mut y = 0.0f32;
        for (row_width, row_height, items, empty) in rows {
            let offset = match t.align {
                TextAlignment::Center => (width - row_width) / 2.0,
                TextAlignment::Right => width - row_width,
                _ => 0.0,
            };
            if let Some(paragraph) = empty {
                empty_places.push((
                    starts.get(paragraph).copied().unwrap_or(0),
                    [offset, y, width, row_height],
                    false,
                ));
            }
            let mut x = offset;
            for item in items {
                for mut line in item.lines {
                    line.top += y;
                    line.bottom += y;
                    line.baseline += y;
                    line.start += x;
                    for g in &mut line.glyphs {
                        g.x += x;
                    }
                    lines.push(line);
                }
                x += item.width;
            }
            y += row_height + leading;
        }
        (width, height, Vec::new())
    };
    vertical_punctuation(f, &mut lines, &shown(t), &looks);
    Laid {
        lines,
        width,
        height,
        align: t.align,
        looks,
        vertical: t.vertical,
        mixed: true,
        columns,
        empty_places,
    }
}

/// Point marks whose vertical place is at the column's right: the font's vert form puts
/// them there, and a centred form (Traditional Chinese fonts centre 。、， in the cell)
/// stays centred; only a form standing at the cell's left and foot — the horizontal
/// mainland form, in a font with no vert for it — is moved right and up to where its
/// vert form would stand. `left`, `right` and `top` are the ink's edges in ems from the
/// glyph's origin (top above the baseline); the shift is in ems, right and up.
fn vertical_point_shift(c: char, left: f32, right: f32, top: f32) -> Option<(f32, f32)> {
    let centre = (left + right) / 2.0;
    if centre >= 0.35 {
        return None;
    }
    match c {
        // 。、， and the fullwidth full stop: ink to the cell's top right corner
        '。' | '、' | '，' | '．' => Some(((0.95 - right).clamp(0.0, 0.75), (0.82 - top).clamp(0.0, 0.75))),
        // ！？：；: centred on the column's right side, their tops near the cell's top
        '！' | '？' | '：' | '；' => Some(((0.72 - centre).clamp(0.0, 0.75), (0.80 - top).clamp(0.0, 0.30))),
        _ => None,
    }
}

/// Marks that stand turned a quarter turn clockwise in a vertical column: brackets,
/// quotes and book marks, dashes, the ellipsis, the wave and the fullwidth strokes.
/// The font's vert form does this itself; where it has none, the mark is drawn turned.
fn vertical_turns(c: char) -> bool {
    matches!(
        c,
        '「' | '」' | '『' | '』' | '（' | '）' | '〈' | '〉' | '《' | '》' | '【' | '】' | '〔' | '〕'
            | '〖' | '〗' | '〘' | '〙' | '〚' | '〛' | '［' | '］' | '｛' | '｝' | '—' | '–' | '―'
            | '…' | '‥' | '～' | '〜' | '＿' | '／' | '＼' | '｜' | '“' | '”' | '‘' | '’' | '«'
            | '»' | '‹' | '›'
    )
}

/// Vertical punctuation the font's vert forms leave standing as horizontal text has it,
/// put right in its cell: point marks at the left and foot moved to the right (see
/// [`vertical_point_shift`]), and marks that stand turned (see [`vertical_turns`]) drawn
/// turned about their cell's middle where the font substituted no vertical form for
/// them — the glyph is still the character's own. The shown text is `text`, a letter a
/// line; `looks` are the runs' looks, for a cell's height.
fn vertical_punctuation(f: &mut Fonts, lines: &mut [Line], text: &str, looks: &[RunLook]) {
    let paragraphs: Vec<&str> = text.split('\n').collect();
    // (line, glyph, shift right in ems, shift up in ems, drawn turned)
    let mut fixes: Vec<(usize, usize, f32, f32, bool)> = Vec::new();
    for (li, line) in lines.iter().enumerate() {
        if !line.vertical {
            continue;
        }
        let Some(paragraph) = paragraphs.get(line.paragraph) else { continue };
        for (gi, g) in line.glyphs.iter().enumerate() {
            let Some(piece) = paragraph.get(g.start..g.end) else { continue };
            let mut chars = piece.chars();
            let (Some(c), None) = (chars.next(), chars.next()) else { continue };
            if vertical_turns(c) {
                // substituted already (a vert form): it stands as the font drew it
                let own = f
                    .system
                    .get_font(g.font_id, g.font_weight)
                    .map(|font| font.as_swash().charmap().map(c));
                if own != Some(g.glyph_id) || g.glyph_id == 0 {
                    continue;
                }
                let look = looks.get(g.metadata);
                let size = g.font_size.max(1.0);
                // the cell's middle in ems from the glyph's origin: half its advance
                // across, and between the run's ascent and descent down
                let cx = g.w.max(0.0) / (2.0 * size);
                let cy = look.map_or(0.38, |l| (l.ascent - l.descent) / (2.0 * l.size.max(1.0)));
                // turning about the cell's middle, not the origin: the origin moves
                // by (cx - cy, cy + cx) as the glyph turns clockwise
                fixes.push((li, gi, cx - cy, cy + cx, true));
            } else if matches!(c, '。' | '、' | '，' | '．' | '！' | '？' | '：' | '；') {
                let Some((image, _, _)) = glyph_image(f, g, 0.0, 0.0, None, (1.0, 1.0), false) else {
                    continue;
                };
                let size = g.font_size.max(1.0);
                let left = image.placement.left as f32 / size;
                let right = (image.placement.left + image.placement.width as i32) as f32 / size;
                let top = image.placement.top as f32 / size;
                if let Some((dx, dy)) = vertical_point_shift(c, left, right, top) {
                    fixes.push((li, gi, dx, dy, false));
                }
            }
        }
    }
    for (li, gi, dx, dy, turned) in fixes {
        if let Some(line) = lines.get_mut(li) {
            if let Some(g) = line.glyphs.get_mut(gi) {
                g.x_offset += dx;
                g.y_offset += dy;
            }
            if turned {
                if let Some(mark) = line.turned.get_mut(gi) {
                    *mark = true;
                }
            }
        }
    }
}

/// Vertical text's lines gathered into columns: each of the text's own lines is a column of
/// letters running down, the first column rightmost and each line break (Enter) starting the
/// next column to its left, as vertical writing goes. `assigned` says which column each line
/// stands in and `count` how many columns there are, an empty line's (or a last line break's)
/// column kept empty between its neighbours rather than lost. The alignment sets the columns'
/// letters at the top, middle or bottom of the tallest column. The leading widens the gap
/// between columns as well as spacing the letters.
fn vertical_columns(
    lines: Vec<Line>,
    assigned: Vec<Option<usize>>,
    count: usize,
    align: TextAlignment,
    looks: Vec<RunLook>,
    leading: f32,
    first_look: (f32, f32, f32),
) -> Laid {
    let mut columns: Vec<Vec<Line>> = (0..count.max(1)).map(|_| Vec::new()).collect();
    let mut last = 0usize;
    for (mut line, column) in lines.into_iter().zip(assigned) {
        // the blank lines between the text's own lines are the breaks between columns, no column
        // of their own
        if line.glyphs.is_empty() {
            continue;
        }
        let column = column.unwrap_or(last).min(columns.len().saturating_sub(1));
        last = column;
        line.column = column;
        if let Some(standing) = columns.get_mut(column) {
            standing.push(line);
        }
    }
    let size = first_look.0.max(1.0);
    let col_width = |column: &[Line]| {
        column
            .iter()
            .flat_map(|l| {
                l.glyphs.iter().map(move |g| {
                    // a word standing across in the column asks for a letter's width
                    // of it, however long it is: the letters round it set the column's
                    // width, and it is squeezed into that
                    if l.inline { g.font_size.max(1.0) } else { g.w.max(0.0) }
                })
            })
            .fold(0.0f32, f32::max)
            .max(size * 0.5)
    };
    let col_height = |column: &[Line]| match (column.first(), column.last()) {
        (Some(first), Some(last)) => last.bottom - first.top,
        _ => first_look.1 + first_look.2,
    };
    let widths: Vec<f32> = columns.iter().map(|c| col_width(c)).collect();
    let gap = (size * 0.25 + leading).max(1.0);
    let width = (widths.iter().sum::<f32>() + gap * (columns.len().saturating_sub(1)) as f32).max(1.0);
    let height = columns.iter().map(|c| col_height(c)).fold(1.0f32, f32::max);
    let mut out: Vec<Line> = Vec::new();
    let mut placed: Vec<Column> = Vec::new();
    let mut taken = 0.0f32;
    for (column, &w) in columns.into_iter().zip(&widths) {
        // the first column rightmost: this one's left edge
        let left = width - taken - w;
        taken += w + gap;
        let top = match align {
            TextAlignment::Center => (height - col_height(&column)) / 2.0,
            TextAlignment::Right => height - col_height(&column),
            _ => 0.0,
        };
        placed.push(Column { left, width: w, top });
        let shift_y = column.first().map_or(top, |first| top - first.top);
        for mut line in column {
            line.baseline += shift_y;
            line.top += shift_y;
            line.bottom += shift_y;
            if line.inline {
                // the word upright across its column, reading left to right, squeezed
                // into the column's width where it is longer than that (a short one
                // stands as it is, centred)
                let start = line.glyphs.first().map_or(0.0, |g| g.x);
                let natural = line
                    .glyphs
                    .iter()
                    .map(|g| g.x + g.w.max(0.0))
                    .fold(start, f32::max)
                    - start;
                let squeeze = if natural > w && natural > 0.0 { w / natural } else { 1.0 };
                let block = natural * squeeze;
                let block_left = left + (w - block) / 2.0;
                for (g, scale) in line.glyphs.iter_mut().zip(&mut line.glyph_scale) {
                    g.x = block_left + (g.x - start) * squeeze;
                    g.w *= squeeze;
                    *scale = squeeze;
                }
                line.start = block_left;
                line.width = block;
            } else {
                for g in &mut line.glyphs {
                    // each letter centred in its column
                    g.x = left + (w - g.w.max(0.0)) / 2.0;
                }
                line.start = left;
                line.width = w;
            }
            out.push(line);
        }
    }
    Laid {
        lines: out,
        width,
        height,
        align,
        looks,
        vertical: true,
        mixed: false,
        columns: placed,
        empty_places: Vec::new(),
    }
}

/// Which column of vertical text each laid-out line stands in: its first letter's own line of
/// the text (a blank line between columns, none). The shown text and where each of its
/// characters came from in the text as typed are `shown` and `sources` (see [`shown_mapped`]).
fn line_columns(lines: &[Line], shown: &str, sources: &[usize], t: &TextInfo) -> Vec<Option<usize>> {
    let mut column_of: Vec<usize> = Vec::new();
    let mut column = 0usize;
    for c in t.text.chars() {
        column_of.push(column);
        if c == '\n' {
            column += 1;
        }
    }
    let starts = paragraph_starts(shown);
    lines
        .iter()
        .map(|line| {
            line.glyphs
                .first()
                .and_then(|g| glyph_range(shown, &starts, sources, line.paragraph, g))
                .and_then(|(start, _)| column_of.get(start).copied())
        })
        .collect()
}

/// Where each of the shown text's paragraphs (its lines) starts: in bytes and in characters.
fn paragraph_starts(text: &str) -> Vec<(usize, usize)> {
    let mut starts = vec![(0, 0)];
    for (chars, (byte, c)) in text.char_indices().enumerate() {
        if c == '\n' {
            starts.push((byte + 1, chars + 1));
        }
    }
    starts
}

/// The characters of the text as typed that glyph `g` of the shown text's paragraph `paragraph`
/// shows, first to past the last (capitals can show one letter as several, a letter with its
/// marks as one glyph): none when it shows none that can be found.
fn glyph_range(
    shown: &str,
    starts: &[(usize, usize)],
    sources: &[usize],
    paragraph: usize,
    g: &LayoutGlyph,
) -> Option<(usize, usize)> {
    let &(byte, chars) = starts.get(paragraph)?;
    let rest = shown.get(byte..)?;
    let piece = rest.get(g.start..g.end)?;
    let first = chars + rest.get(..g.start)?.chars().count();
    if piece.is_empty() {
        let source = *sources.get(first)?;
        return Some((source, source + 1));
    }
    let shown_sources = sources.get(first..first + piece.chars().count())?;
    Some((*shown_sources.iter().min()?, shown_sources.iter().max()? + 1))
}

/// The characters of the text as typed that a laid-out line's glyphs show, first to past the
/// last: none when none of them can be found.
fn line_range(shown: &str, starts: &[(usize, usize)], sources: &[usize], line: &Line) -> Option<(usize, usize)> {
    line.glyphs
        .iter()
        .filter_map(|g| glyph_range(shown, starts, sources, line.paragraph, g))
        .fold(None, |range: Option<(usize, usize)>, (start, end)| {
            Some(range.map_or((start, end), |(first, last)| (first.min(start), last.max(end))))
        })
}

/// The font `family` (`weight`, `italic`) at `size`: its ascent, descent and underline (offset
/// below the baseline, thickness), pixels; a sans serif's if there is no such font.
fn font_metrics(f: &mut Fonts, family: &str, weight: u16, italic: bool, size: f32) -> (f32, f32, (f32, f32)) {
    let fallback = (size * 0.97, size * 0.24, (size * 0.1, (size / 14.0).max(1.0)));
    let query = fontdb::Query {
        families: &[fontdb::Family::Name(family), fontdb::Family::SansSerif],
        weight: fontdb::Weight(weight),
        stretch: fontdb::Stretch::Normal,
        style: if italic { fontdb::Style::Italic } else { fontdb::Style::Normal },
    };
    let Some(id) = f.system.db().query(&query) else { return fallback };
    let Some(font) = f.system.get_font(id, Weight(weight)) else { return fallback };
    let m = font.as_swash().metrics(&[]);
    let per_unit = size / f32::from(m.units_per_em.max(1));
    let underline = (-m.underline_offset * per_unit, (m.stroke_size * per_unit).max(1.0));
    (m.ascent * per_unit, m.descent * per_unit, underline)
}

/// `info` with every number in range and its runs covering its text, as a text layer keeps it:
/// what the calls an app makes with text of its own lay out and draw (a size or a box worked out
/// by the app can be anything).
fn sane(info: TextInfo) -> TextInfo {
    TextInfo::from(&procraft_engine::document::LayerText::from(info).sanitized())
}

/// The text's box on the canvas: its left, top, width and height (pixels); turned text's
/// box is the upright box its turned corners span.
#[uniffi::export]
pub fn text_box(info: TextInfo) -> Vec<f32> {
    let info = sane(info);
    let laid = lay_out(&mut fonts(), &info);
    let (x, y) = (info.x, info.y - info.baseline * info.size);
    if info.rotation == 0.0 {
        return vec![x, y, laid.width, laid.height];
    }
    let corners = [(0.0, 0.0), (laid.width, 0.0), (0.0, laid.height), (laid.width, laid.height)]
        .map(|(dx, dy)| turned(info.rotation, dx, dy));
    let left = corners.iter().map(|c| c.0).fold(f32::MAX, f32::min);
    let top = corners.iter().map(|c| c.1).fold(f32::MAX, f32::min);
    let right = corners.iter().map(|c| c.0).fold(f32::MIN, f32::max);
    let bottom = corners.iter().map(|c| c.1).fold(f32::MIN, f32::max);
    vec![x + left, y + top, right - left, bottom - top]
}

/// The text's box corners on the canvas (top left, top right, bottom right, bottom
/// left, x and y in turn), turned with the text where it is turned: the box an app
/// draws round text being edited, so its sides and handles stand where the letters
/// do instead of round the upright rectangle that merely contains them.
#[uniffi::export]
pub fn text_box_corners(info: TextInfo) -> Vec<f32> {
    let info = sane(info);
    let laid = lay_out(&mut fonts(), &info);
    let (x, y) = (info.x, info.y - info.baseline * info.size);
    [(0.0, 0.0), (laid.width, 0.0), (laid.width, laid.height), (0.0, laid.height)]
        .iter()
        .flat_map(|(dx, dy)| {
            let (cx, cy) = turned(info.rotation, *dx, *dy);
            [x + cx, y + cy]
        })
        .collect()
}

/// Point (`dx`, `dy`) from the box's corner, turned `degrees` clockwise about it.
fn turned(degrees: f32, dx: f32, dy: f32) -> (f32, f32) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    (dx * cos - dy * sin, dx * sin + dy * cos)
}

/// `rgba` (premultiplied, `w` × `h`) turned `degrees` clockwise about (`ox`, `oy`), sampled
/// bilinearly: how turned text is drawn, its letters laid out upright then turned whole.
fn rotate_rgba(rgba: &[u8], w: usize, h: usize, degrees: f32, ox: f32, oy: f32) -> Vec<u8> {
    if degrees == 0.0 {
        return rgba.to_vec();
    }
    let (sin, cos) = degrees.to_radians().sin_cos();
    let mut out = vec![0u8; rgba.len()];
    for y in 0..h {
        for x in 0..w {
            // where this pixel stood before the turn
            let (dx, dy) = (x as f32 + 0.5 - ox, y as f32 + 0.5 - oy);
            let (sx, sy) = (ox + dx * cos + dy * sin - 0.5, oy - dx * sin + dy * cos - 0.5);
            let (x0, y0) = (sx.floor(), sy.floor());
            let (fx, fy) = (sx - x0, sy - y0);
            let mut px = [0.0f32; 4];
            for (cx, cy, weight) in [
                (x0, y0, (1.0 - fx) * (1.0 - fy)),
                (x0 + 1.0, y0, fx * (1.0 - fy)),
                (x0, y0 + 1.0, (1.0 - fx) * fy),
                (x0 + 1.0, y0 + 1.0, fx * fy),
            ] {
                if cx >= 0.0 && cy >= 0.0 && (cx as usize) < w && (cy as usize) < h {
                    let at = (cy as usize * w + cx as usize) * 4;
                    for k in 0..4 {
                        px[k] += f32::from(rgba[at + k]) * weight;
                    }
                }
            }
            let at = (y * w + x) * 4;
            for k in 0..4 {
                out[at + k] = px[k].round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// A premultiplied RGBA8 picture `w` × `h` pixels, painted into a coverage at a time.
struct Picture {
    rgba: Vec<u8>,
    w: i32,
    h: i32,
}

impl Picture {
    fn new(w: u32, h: u32) -> Picture {
        let (w, h) = (w.clamp(1, i32::MAX as u32), h.clamp(1, i32::MAX as u32));
        let bytes = (w as usize).saturating_mul(h as usize).saturating_mul(4);
        Picture { rgba: vec![0; bytes], w: w as i32, h: h as i32 }
    }

    /// Pixel (x, y) covered `a` (0..1) by `colour` (sRGB 0..1), over what is there.
    fn over(&mut self, x: i32, y: i32, colour: [f32; 3], a: f32) {
        let a = a.clamp(0.0, 1.0);
        if a <= 0.0 || x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let at = (y as usize * self.w as usize + x as usize) * 4;
        let Some(px) = self.rgba.get_mut(at..at + 4) else { return };
        for (v, c) in px.iter_mut().zip(colour.iter().chain(std::iter::once(&1.0))) {
            *v = (c * a * 255.0 + f32::from(*v) * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
        }
    }

    /// Pixel (x, y) covered `a` by `colour` laid over it by blend mode `mode`, premultiplied
    /// as the shaders' `blend` lays a source over a backdrop.
    fn over_blend(&mut self, x: i32, y: i32, colour: [f32; 3], a: f32, mode: u32) {
        let a = a.clamp(0.0, 1.0);
        if a <= 0.0 || x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let at = (y as usize * self.w as usize + x as usize) * 4;
        let Some(px) = self.rgba.get_mut(at..at + 4) else { return };
        let ba = f32::from(px[3]) / 255.0;
        let straight = if ba > 0.0 {
            [0, 1, 2].map(|i| (f32::from(px[i]) / 255.0 / ba).clamp(0.0, 1.0))
        } else {
            [0.0; 3]
        };
        let mixed = blend_colour(straight, colour, mode);
        for i in 0..3 {
            let v = a * (1.0 - ba) * colour[i] + a * ba * mixed[i] + (1.0 - a) * f32::from(px[i]) / 255.0;
            px[i] = (v * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        px[3] = ((a + ba * (1.0 - a)) * 255.0).round().clamp(0.0, 255.0) as u8;
    }

    /// An inner effect laid over pixel (x, y): its colour blended by `mode` against the
    /// paint's straight colour and mixed in by `amount`, the pixel's alpha kept at least
    /// `alpha_floor` so an effect shows at its own strength where the fill opacity faded the
    /// paint under it (its straight colour then taken as the effect's, the paint's being
    /// faded past reading).
    fn effect_tint(&mut self, x: i32, y: i32, colour: [f32; 3], amount: f32, mode: u32, alpha_floor: f32) {
        let amount = amount.clamp(0.0, 1.0);
        if amount <= 0.0 || x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let at = (y as usize * self.w as usize + x as usize) * 4;
        let Some(px) = self.rgba.get_mut(at..at + 4) else { return };
        let ba = f32::from(px[3]) / 255.0;
        let straight = if ba > 0.004 {
            [0, 1, 2].map(|i| (f32::from(px[i]) / 255.0 / ba).clamp(0.0, 1.0))
        } else {
            colour
        };
        let blended = blend_colour(straight, colour, mode);
        let na = ba.max(alpha_floor.clamp(0.0, 1.0));
        for i in 0..3 {
            let mixed = straight[i] + (blended[i] - straight[i]) * amount;
            px[i] = (mixed * na * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        px[3] = (na * 255.0).round().clamp(0.0, 255.0) as u8;
    }
}

/// Glyph image `image` with its origin at (x, y): each pixel it covers, and how much.
fn each_pixel(image: &swash::scale::image::Image, x: i32, y: i32, mut put: impl FnMut(i32, i32, f32)) {
    let (gx, gy) = (x + image.placement.left, y - image.placement.top);
    let (iw, ih) = (image.placement.width as i32, image.placement.height as i32);
    for j in 0..ih {
        for i in 0..iw {
            let k = (j * iw + i) as usize;
            let coverage = match image.content {
                SwashContent::Mask => image.data.get(k).map_or(0.0, |v| f32::from(*v) / 255.0),
                SwashContent::Color => image.data.get(k * 4 + 3).map_or(0.0, |v| f32::from(*v) / 255.0),
                SwashContent::SubpixelMask => image.data.get(k * 4).map_or(0.0, |v| f32::from(*v) / 255.0),
            };
            put(gx + i, gy + j, coverage);
        }
    }
}

/// Glyph `glyph` on the line whose baseline is at `baseline`, the box's left at `left` (pixels of
/// the picture drawn into): filled, or a stroke `stroke` wide round its outline, turned a
/// quarter turn clockwise in its cell when `turned` (a vertical mark with no vertical
/// form); and where its origin falls.
fn glyph_image(
    f: &mut Fonts,
    glyph: &LayoutGlyph,
    left: f32,
    baseline: f32,
    stroke: Option<f32>,
    scale: (f32, f32),
    turned: bool,
) -> Option<(swash::scale::image::Image, i32, i32)> {
    glyph_image_slant(f, glyph, left, baseline, stroke, scale, turned, false)
}

/// [`glyph_image`], the letter slanting where `slant` (its family has no italic face).
#[allow(clippy::too_many_arguments)]
fn glyph_image_slant(
    f: &mut Fonts,
    glyph: &LayoutGlyph,
    left: f32,
    baseline: f32,
    stroke: Option<f32>,
    scale: (f32, f32),
    turned: bool,
    slant: bool,
) -> Option<(swash::scale::image::Image, i32, i32)> {
    let physical = glyph.physical((left, baseline), 1.0);
    let scaled = (scale.0 - 1.0).abs() > f32::EPSILON || (scale.1 - 1.0).abs() > f32::EPSILON;
    let image = match stroke {
        Some(width) => rendered(f, physical.cache_key, Some(width), scale, turned, slant),
        None if scaled || turned || slant => rendered(f, physical.cache_key, None, scale, turned, slant),
        None => f.glyphs.get_image_uncached(&mut f.system, physical.cache_key),
    }?;
    Some((image, physical.x, physical.y))
}

/// Where `info`'s letters may reach on the canvas: its laid-out box and each letter where it
/// lands (tight kerning or tracking can take letters out of the box), with a letter's height
/// around them (slanted and overhanging letters, the underline, an outline).
pub(crate) fn text_reach(info: &TextInfo) -> IRect {
    let laid = lay_out(&mut fonts(), info);
    let (left, top) = (info.x, info.y - info.baseline * info.size);
    // room for the letters and their effects: stroke, shadow (offset and blur) and glow
    let margin = laid
        .looks
        .iter()
        .map(|l| {
            let e = &l.effects;
            l.size
                + e.stroke_width
                + e.glow_radius * 2.0
                + e.shadow_blur * 2.0
                + e.shadow_dx.abs().max(e.shadow_dy.abs())
        })
        .fold(info.size.abs(), f32::max)
        + 4.0;
    let n = |v: f32| if v.is_finite() { v.clamp(-1e9, 1e9) as i32 } else { 0 };
    let around = |x0: f32, y0: f32, x1: f32, y1: f32| {
        IRect::new(n((x0 - margin).floor()), n((y0 - margin).floor()), n((x1 + margin).ceil()), n((y1 + margin).ceil()))
    };
    let mut reach = around(left, top, left + laid.width, top + laid.height);
    if info.rotation != 0.0 {
        for (dx, dy) in [(0.0, 0.0), (laid.width, 0.0), (0.0, laid.height), (laid.width, laid.height)] {
            let (cx, cy) = turned(info.rotation, dx, dy);
            reach = reach.union(around(left + cx, top + cy, left + cx, top + cy));
        }
    }
    for line in &laid.lines {
        let baseline = top + line.baseline;
        for glyph in &line.glyphs {
            let Some(look) = laid.looks.get(glyph.metadata) else { continue };
            let at = glyph.physical((left, baseline - look.raise), 1.0);
            let (x, y) = (at.x as f32, at.y as f32);
            reach = reach.union(around(x, y - look.ascent, x + glyph.w.max(0.0), y + look.descent));
        }
    }
    reach
}

/// The text drawn over transparency within `region` of the canvas: that region's pixels only,
/// premultiplied RGBA8. `fx` is the layer's effects: its stroke, drop shadow and outer glow
/// are already in the text's own effects (written through), and its inner shadow, inner glow,
/// bevel and overlays are laid over the letters here.
pub(crate) fn draw_text_within(info: &TextInfo, fx: Option<&LayerFx>, region: IRect) -> Vec<u8> {
    draw_text_carried(info, fx, Affine::IDENTITY, region)
}

/// Where `info`'s letters may reach on the canvas with its own space carried there by `matrix`
/// (where a transform has the text): [`text_reach`]'s box, carried, and the box around that.
pub(crate) fn text_reach_on_canvas(info: &TextInfo, matrix: Affine) -> IRect {
    let reach = text_reach(info);
    if matrix == Affine::IDENTITY {
        return reach;
    }
    carried_box(reach, matrix)
}

/// The box around `rect` carried by `m`, a pixel more round it (as a picture filtered through it
/// can reach).
fn carried_box(rect: IRect, m: Affine) -> IRect {
    let (x0, y0, x1, y1) = (rect.x0 as f32, rect.y0 as f32, rect.x1 as f32, rect.y1 as f32);
    let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| m.apply(Vec2::new(x, y)));
    let (lo, hi) =
        corners.iter().fold((Vec2::new(f32::MAX, f32::MAX), Vec2::new(f32::MIN, f32::MIN)), |(lo, hi), p| {
            (Vec2::new(lo.x.min(p.x), lo.y.min(p.y)), Vec2::new(hi.x.max(p.x), hi.y.max(p.y)))
        });
    let n = |v: f32| if v.is_finite() { v.clamp(-1e9, 1e9) as i32 } else { 0 };
    IRect::new(n(lo.x.floor()) - 1, n(lo.y.floor()) - 1, n(hi.x.ceil()) + 1, n(hi.y.ceil()) + 1)
}

/// [`draw_text_within`] with the text's own space carried onto the canvas by `matrix` (where a
/// transform has it, still text).
pub(crate) fn draw_text_carried(info: &TextInfo, fx: Option<&LayerFx>, matrix: Affine, region: IRect) -> Vec<u8> {
    if matrix != Affine::IDENTITY {
        return draw_carried(info, fx, matrix, region);
    }
    let mut out = Picture::new(region.width(), region.height());
    let mut guard = fonts();
    let f = &mut *guard;
    let laid = lay_out(f, info);
    let (left, top) = (info.x - region.x0 as f32, info.y - info.baseline * info.size - region.y0 as f32);
    letters(f, &laid, &mut out, (left, top), fx, |_, _| true);
    rotate_rgba(&out.rgba, region.width() as usize, region.height() as usize, info.rotation, left, top)
}

/// The most pixels the letters of transformed text are drawn in before they are carried onto the
/// canvas (64 MB): bigger than that, they are drawn coarser.
const CARRIED_MOST: f32 = 16.0 * 1024.0 * 1024.0;
/// The tallest a letter is drawn before it is carried: larger, it is drawn smaller and enlarged.
const CARRIED_TALLEST: f32 = 4096.0;
/// The smallest: smaller, it is drawn larger and reduced (the layout keeps a pixel's least).
const CARRIED_SMALLEST: f32 = 8.0;
/// The four looks into each pixel of transformed text, a quarter of it in from its corners.
const CARRIED_LOOKS: [(f32, f32); 4] = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];

/// `info` with its letters, box and place `s` times as big: laid out alike (its spacing and raise
/// are in sizes).
fn scaled(info: &TextInfo, s: f32) -> TextInfo {
    let mut t = info.clone();
    t.size *= s;
    t.x *= s;
    t.y *= s;
    t.width *= s;
    for r in &mut t.runs {
        r.size *= s;
    }
    t
}

/// A premultiplied picture `w` × `h` (RGBA8, rows) looked at (x, y) of it: filtered between its
/// four nearest pixels, each channel 0..255.
fn looked(picture: &[u8], w: i32, h: i32, x: f32, y: f32) -> [f32; 4] {
    let (x, y) = (x - 0.5, y - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (x0, y0) = (x0 as i32, y0 as i32);
    let mut sum = [0.0f32; 4];
    let corners = [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)];
    for (dx, dy, weight) in corners {
        let (px, py) = (x0.saturating_add(dx), y0.saturating_add(dy));
        if weight <= 0.0 || px < 0 || py < 0 || px >= w || py >= h {
            continue;
        }
        let at = (py as usize * w as usize + px as usize) * 4;
        if let Some(p) = picture.get(at..at + 4) {
            for (v, &byte) in sum.iter_mut().zip(p) {
                *v += weight * f32::from(byte);
            }
        }
    }
    sum
}

/// [`draw_text_within`] for text a transform has turned, scaled, sheared or mirrored. Only scaled
/// evenly (and moved), its letters are drawn as big as that, where they go; otherwise drawn
/// upright at twice the most the map enlarges them (so they are as sharp carried as drawn where
/// they lie), then each pixel of the region a mean of four looks back through the map.
fn draw_carried(info: &TextInfo, fx: Option<&LayerFx>, matrix: Affine, region: IRect) -> Vec<u8> {
    let k = matrix.a;
    let even = k > 0.0
        && (matrix.d - k).abs() <= k * 1e-6
        && matrix.b.abs() <= k * 1e-6
        && matrix.c.abs() <= k * 1e-6
        && info.each_run().iter().map(|r| r.size).chain([info.size]).all(|size| size * k <= CARRIED_TALLEST);
    if even {
        let mut big = scaled(info, k);
        big.x += matrix.e;
        big.y += matrix.f;
        return draw_text_within(&big, fx, region);
    }
    let (w, h) = (region.width(), region.height());
    let mut out = vec![0u8; (w as usize).saturating_mul(h as usize).saturating_mul(4)];
    let Some(back) = matrix.inverse() else { return out };
    // the part of the text's own space the region shows, where its letters are
    let within = carried_box(region, back).intersect(text_reach(info));
    if within.is_empty() || out.is_empty() {
        return out;
    }
    // the most the map stretches a length: its linear part's larger singular value
    let (a, b, c, d) = (matrix.a, matrix.b, matrix.c, matrix.d);
    let sum = a * a + b * b + c * c + d * d;
    let det = a * d - b * c;
    let stretch = ((sum + (sum * sum - 4.0 * det * det).max(0.0).sqrt()) / 2.0).sqrt();
    let sizes: Vec<f32> = info.each_run().iter().map(|r| r.size.max(1.0)).chain([info.size.max(1.0)]).collect();
    let (tallest, smallest) = sizes.iter().fold((1.0f32, f32::MAX), |(t, s), &v| (t.max(v), s.min(v)));
    let area = within.width() as f32 * within.height() as f32;
    let s = (2.0 * stretch)
        .min((CARRIED_MOST / area.max(1.0)).sqrt())
        .min(CARRIED_TALLEST / tallest)
        .max(CARRIED_SMALLEST / smallest)
        .clamp(1.0e-3, 1.0e3);
    if !s.is_finite() {
        return out;
    }
    let big = scaled(info, s);
    let n = |v: f32| if v.is_finite() { v.clamp(-1e9, 1e9) as i32 } else { 0 };
    let picture = IRect::new(
        n((within.x0 as f32 * s).floor()) - 1,
        n((within.y0 as f32 * s).floor()) - 1,
        n((within.x1 as f32 * s).ceil()) + 1,
        n((within.y1 as f32 * s).ceil()) + 1,
    );
    if picture.is_empty() || picture.width() as f32 * picture.height() as f32 > 4.0 * CARRIED_MOST {
        return out;
    }
    let drawn = draw_text_within(&big, fx, picture);
    let (pw, ph) = (picture.width() as i32, picture.height() as i32);
    let (ox, oy) = (picture.x0 as f32, picture.y0 as f32);
    // drawn no finer than the canvas shows it (a picture too big to draw finer): one look a pixel
    let looks: &[(f32, f32)] = if s >= 1.5 * stretch { &CARRIED_LOOKS } else { &[(0.5, 0.5)] };
    for (row, line) in out.chunks_exact_mut(w as usize * 4).enumerate() {
        let y = region.y0 as f32 + row as f32;
        for (col, px) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = region.x0 as f32 + col as f32;
            let mut total = [0.0f32; 4];
            for &(lx, ly) in looks {
                let p = back.apply(Vec2::new(x + lx, y + ly));
                let got = looked(&drawn, pw, ph, p.x * s - ox, p.y * s - oy);
                for (v, g) in total.iter_mut().zip(got) {
                    *v += g;
                }
            }
            for (v, t) in px.iter_mut().zip(total) {
                *v = (t / looks.len() as f32).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// The text drawn over transparency on a picture `width` × `height`, as the canvas is:
/// premultiplied RGBA8.
#[uniffi::export]
pub fn draw_text(info: TextInfo, width: u32, height: u32) -> Vec<u8> {
    let info = sane(info);
    let mut out = Picture::new(width, height);
    let mut guard = fonts();
    let f = &mut *guard;
    let laid = lay_out(f, &info);
    let (left, top) = (info.x, info.y - info.baseline * info.size);
    letters(f, &laid, &mut out, (left, top), None, |_, _| true);
    rotate_rgba(&out.rgba, width as usize, height as usize, info.rotation, left, top)
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub struct InterfaceRun<'a> {
    pub text: &'a str,
    pub size: f32,
    pub line_height: f32,
    pub weight: u16,
    pub colour: [u8; 4],
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub struct InterfaceText {
    pub size: [f32; 2],
    pub pixels: [usize; 2],
    pub rgba: Vec<u8>,
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn draw_interface_text(
    runs: &[InterfaceRun<'_>],
    scale: f32,
    width: Option<f32>,
    centered: bool,
    max_lines: usize,
) -> Option<InterfaceText> {
    use cosmic_text::{Color, Ellipsize, EllipsizeHeightLimit, Wrap};

    let first = runs.first()?;
    let metrics = |run: &InterfaceRun<'_>| Metrics::new(run.size * scale, run.line_height * scale);
    let mut guard = fonts();
    let Fonts { system, glyphs, .. } = &mut *guard;
    let mut buffer = Buffer::new_empty(metrics(first));
    let width = width.map(|w| (w * scale).max(1.0));
    buffer.set_size(width, None);
    buffer.set_wrap(if width.is_some() && max_lines != 1 { Wrap::WordOrGlyph } else { Wrap::None });
    if max_lines != usize::MAX {
        buffer.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(max_lines)));
    }
    let attrs = Attrs::new().family(Family::Name("Inter")); // i18n: literal
    let runs = runs.iter().map(|run| {
        let [r, g, b, a] = run.colour;
        (run.text, attrs.clone().weight(Weight(run.weight)).metrics(metrics(run)).color(Color::rgba(r, g, b, a)))
    });
    buffer.set_rich_text(runs, &attrs, Shaping::Advanced, Some(Align::Left));
    buffer.shape_until_scroll(system, false);
    let mut wide: f32 = 0.0;
    let mut tall: f32 = 0.0;
    for line in buffer.layout_runs() {
        wide = wide.max(line.line_w);
        tall = line.line_top + line.line_height;
    }
    let w = wide.ceil() as u32;
    let h = tall.ceil() as u32;
    if w == 0 || h == 0 || w > 4092 || h > 4092 || w * h > 2_000_000 {
        return None;
    }
    let mut out = Picture::new(w + 4, h + 4);
    for line in buffer.layout_runs() {
        let x = if centered { (wide - line.line_w) * 0.5 } else { 0.0 };
        for glyph in line.glyphs {
            let physical = glyph.physical((x + 2.0, line.line_y + 2.0), 1.0);
            let Some(image) = glyphs.get_image(system, physical.cache_key) else { continue };
            let [r, g, b, a] = glyph.color_opt.unwrap_or(Color::rgb(255, 255, 255)).as_rgba();
            let ink = [r, g, b].map(|c| f32::from(c) / 255.0);
            let alpha = f32::from(a) / 255.0;
            each_pixel(image, physical.x, physical.y, |x, y, coverage| out.over(x, y, ink, coverage * alpha));
        }
    }
    Some(InterfaceText {
        size: [wide / scale, tall / scale],
        pixels: [(w + 4) as usize, (h + 4) as usize],
        rgba: out.rgba,
    })
}

#[cfg(all(test, target_os = "windows"))]
mod interface_text_tests {
    use super::*;

    #[test]
    fn bengali_interface_joins_conjuncts() {
        add_text_font(include_bytes!("../../../android/app/src/main/assets/fonts/Inter-Regular.ttf").to_vec());
        add_system_text_fonts();
        let label =
            InterfaceRun {
                text: "স্তর", size: 18.0, line_height: 24.0, weight: 400, colour: [255, 255, 255, 255]
            };
        let separate = InterfaceRun { text: "স্\u{200c}তর", ..label };
        let ligature = draw_interface_text(&[label], 2.0, None, false, 1).unwrap();
        let separated = draw_interface_text(&[separate], 2.0, None, false, 1).unwrap();
        assert!(ligature.rgba.iter().any(|channel| *channel != 0));
        assert_ne!(ligature.rgba, separated.rgba);
    }

    #[test]
    fn devanagari_interface_joins_conjuncts() {
        add_text_font(include_bytes!("../../../android/app/src/main/assets/fonts/Inter-Regular.ttf").to_vec());
        add_system_text_fonts();
        let label = InterfaceRun {
            text: "क्षेत्र", size: 18.0, line_height: 24.0, weight: 400, colour: [255; 4]
        };
        let separate = InterfaceRun { text: "क्\u{200c}षेत्र", ..label };
        let joined = draw_interface_text(&[label], 2.0, None, false, 1).unwrap();
        let separated = draw_interface_text(&[separate], 2.0, None, false, 1).unwrap();
        assert!(joined.rgba.iter().any(|channel| *channel != 0));
        assert_ne!(joined.rgba, separated.rgba);
    }

    #[test]
    fn arabic_interface_places_the_filename_left_of_the_arabic_label() {
        add_text_font(include_bytes!("../../../android/app/src/main/assets/fonts/Inter-Regular.ttf").to_vec());
        add_system_text_fonts();
        let label =
            InterfaceRun { text: "طبقة ", size: 16.0, line_height: 20.0, weight: 400, colour: [255, 0, 0, 255] };
        let filename = InterfaceRun { text: "123.png", colour: [0, 255, 0, 255], ..label };
        let image = draw_interface_text(&[label, filename], 2.0, None, false, 1).unwrap();
        let mut first_arabic = usize::MAX;
        let mut last_latin = None;
        for (index, pixel) in image.rgba.as_chunks::<4>().0.iter().enumerate() {
            let x = index % image.pixels[0];
            if pixel[0] > 32 {
                first_arabic = first_arabic.min(x);
            }
            if pixel[1] > 32 {
                last_latin = Some(last_latin.map_or(x, |last: usize| last.max(x)));
            }
        }
        assert_ne!(first_arabic, usize::MAX);
        assert!(last_latin.unwrap() < first_arabic);
    }
}

/// A coverage mask over part of a picture, for a blurred effect (shadow, glow): the letters of
/// one run painted into it, blurred, then laid over the picture in the effect's colour.
#[derive(Clone)]
struct Mask {
    alpha: Vec<f32>,
    w: usize,
    h: usize,
    x0: i32,
    y0: i32,
}

impl Mask {
    fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Mask {
        let w = (x1 - x0).clamp(0, 16384) as usize;
        let h = (y1 - y0).clamp(0, 16384) as usize;
        Mask { alpha: vec![0.0; w.saturating_mul(h)], w, h, x0, y0 }
    }

    /// Grown to cover the box too, what it holds kept where it was.
    fn grow_to(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let (nx0, ny0) = (self.x0.min(x0), self.y0.min(y0));
        let (nx1, ny1) = ((self.x0 + self.w as i32).max(x1), (self.y0 + self.h as i32).max(y1));
        if (nx0, ny0, nx1, ny1) == (self.x0, self.y0, self.x0 + self.w as i32, self.y0 + self.h as i32) {
            return;
        }
        let mut grown = Mask::new(nx0, ny0, nx1, ny1);
        for y in 0..self.h {
            for x in 0..self.w {
                let c = self.alpha[y * self.w + x];
                if c > 0.0 {
                    grown.add(self.x0 + x as i32, self.y0 + y as i32, c);
                }
            }
        }
        *self = grown;
    }

    /// The coverage at picture pixel (x, y): 0 outside the mask.
    fn at(&self, x: i32, y: i32) -> f32 {
        let (x, y) = (x - self.x0, y - self.y0);
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            return 0.0;
        }
        self.alpha.get(y as usize * self.w + x as usize).copied().unwrap_or(0.0)
    }

    fn add(&mut self, x: i32, y: i32, c: f32) {
        let (x, y) = (x - self.x0, y - self.y0);
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            return;
        }
        let at = y as usize * self.w + x as usize;
        if let Some(v) = self.alpha.get_mut(at) {
            *v = (*v + c).min(1.0);
        }
    }

    /// Box-blurred in place, `radius` pixels, three passes each way (near enough a gaussian).
    fn blur(&mut self, radius: usize) {
        if radius == 0 || self.w == 0 || self.h == 0 {
            return;
        }
        let radius = radius.min(512);
        for _ in 0..3 {
            blur_line(&mut self.alpha, self.w, self.h, radius, true);
            blur_line(&mut self.alpha, self.w, self.h, radius, false);
        }
    }
}

/// One box-blur pass over `alpha` (`w` x `h`), along rows or down columns.
fn blur_line(alpha: &mut [f32], w: usize, h: usize, radius: usize, rows: bool) {
    let (lines, len, stride) = if rows { (h, w, 1usize) } else { (w, h, w) };
    let mut out = vec![0.0f32; alpha.len()];
    let span = (2 * radius + 1) as f32;
    for line in 0..lines {
        let at = |i: usize| if rows { line * w + i } else { i * w + line };
        let mut sum = 0.0f32;
        for i in 0..len {
            // the window i-radius..=i+radius, slid along, edges held
            if i == 0 {
                for k in 0..=radius.min(len - 1) {
                    sum += alpha[at(k)];
                }
                sum += alpha[at(0)] * radius as f32;
            } else {
                let add = (i + radius).min(len - 1);
                let drop = i.saturating_sub(radius + 1);
                sum += alpha[at(add)] - alpha[at(drop)];
            }
            out[at(i)] = sum / span;
        }
        let _ = stride;
    }
    alpha.copy_from_slice(&out);
}

/// The letters laid out as `laid`, each in its run's look, drawn into `out` with the box's top
/// left at `at`, where `inside` lets them: first each run's glow and shadow (blurred masks of
/// its letters), then its stroke, then the fill, then underlines and strikethroughs.
fn letters(
    f: &mut Fonts,
    laid: &Laid,
    out: &mut Picture,
    at: (f32, f32),
    fx: Option<&LayerFx>,
    inside: impl Fn(i32, i32) -> bool,
) {
    // every glyph with its look and baseline, in reading order, and how much it is
    // squeezed across to stand in its column
    let mut glyphs: Vec<(&LayoutGlyph, &RunLook, f32, bool, f32)> = Vec::new();
    for line in &laid.lines {
        for (gi, glyph) in line.glyphs.iter().enumerate() {
            if let Some(look) = laid.looks.get(glyph.metadata) {
                let turned = line.turned.get(gi).copied().unwrap_or(false);
                let squeeze = line.glyph_scale.get(gi).copied().unwrap_or(1.0);
                glyphs.push((glyph, look, at.1 + line.baseline - look.raise, turned, squeeze));
            }
        }
    }
    let scale = |look: &RunLook, squeeze: f32| (look.effects.scale_x * squeeze, look.effects.scale_y);
    // glow, then shadow, run by run
    for (run, look) in laid.looks.iter().enumerate() {
        let e = &look.effects;
        for (glow, opacity, colour, dx, dy, blur) in [
            (true, e.glow_opacity, e.glow_color, 0.0, 0.0, e.glow_radius),
            (false, e.shadow_opacity, e.shadow_color, e.shadow_dx, e.shadow_dy, e.shadow_blur),
        ] {
            if opacity <= 0.0 {
                continue;
            }
            let mine: Vec<_> = glyphs.iter().filter(|(g, _, _, _, _)| g.metadata == run).collect();
            if mine.is_empty() {
                continue;
            }
            let pad = blur.ceil() as i32 * 2 + 4;
            let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
            let mut images = Vec::new();
            for (glyph, _, baseline, turned, squeeze) in &mine {
                // the letter as it stands, made bold with it where it is
                for stroke in [None, (look.embolden > 0.0).then_some(look.embolden)] {
                    let Some((image, gx, gy)) = glyph_image_slant(
                        f,
                        glyph,
                        at.0 + dx,
                        baseline + dy,
                        stroke,
                        scale(look, *squeeze),
                        *turned,
                        look.slant,
                    ) else {
                        continue;
                    };
                    x0 = x0.min(gx + image.placement.left - pad);
                    y0 = y0.min(gy - image.placement.top - pad);
                    x1 = x1.max(gx + image.placement.left + image.placement.width as i32 + pad);
                    y1 = y1.max(gy - image.placement.top + image.placement.height as i32 + pad);
                    images.push((image, gx, gy));
                }
            }
            if images.is_empty() || x1 <= x0 || y1 <= y0 {
                continue;
            }
            // a mask no bigger than the picture it lands on, give or take the blur
            let mut mask = Mask::new(x0.max(-pad), y0.max(-pad), x1.min(out.w + pad), y1.min(out.h + pad));
            for (image, gx, gy) in &images {
                each_pixel(image, *gx, *gy, |x, y, c| mask.add(x, y, c));
            }
            // the fx panel's detailed settings for this effect, where the layer carries them
            let precise = glow && fx.is_some_and(|fx| fx.outer_glow.technique == 1);
            mask.blur(blur.round().max(0.0) as usize);
            for y in 0..mask.h {
                for x in 0..mask.w {
                    let (px, py) = (mask.x0 + x as i32, mask.y0 + y as i32);
                    let mut a = mask.alpha[y * mask.w + x];
                    let mut colour = colour;
                    let mut blend = 0;
                    if let Some(fx) = fx {
                        if glow {
                            let g = &fx.outer_glow;
                            if precise {
                                a = precise_glow(a, g.radius, g.choke, false, false);
                            }
                            a = a.clamp(0.0, 1.0).powf((1.0 - 2.0 * g.range).exp2());
                            let choke = if precise { 0.0 } else { g.choke };
                            a = shaped(a, choke, g.contour, g.antialias, g.noise, px, py, g.radius);
                            if g.fill_type == 1 {
                                let n = (px as f32 * 12.9898 + py as f32 * 78.233).sin() * 43758.547;
                                let t = (1.0 - a + (n - n.floor() - 0.5) * g.jitter).clamp(0.0, 1.0);
                                colour = [0, 1, 2].map(|i| g.color[i] + (g.color_b[i] - g.color[i]) * t);
                            }
                            blend = g.blend;
                        } else {
                            let sh = &fx.drop_shadow;
                            a = shaped(a, sh.spread, sh.contour, sh.antialias, sh.noise, px, py, sh.blur);
                            blend = sh.blend;
                        }
                    }
                    let a = a * opacity * look.opacity;
                    if a > 0.003 && inside(px, py) {
                        out.over_blend(px, py, colour, a, blend);
                    }
                }
            }
        }
    }
    // the effects laid over the fill (inner shadow/glow, bevel, overlays) work from the fill's
    // own coverage, gathered as it is drawn: not the picture's alpha, which the stroke and the
    // glow/shadow halo are in too
    let inner_fx = fx.filter(|fx| {
        fx.inner_shadow.on
            || fx.inner_glow.on
            || fx.bevel.on
            || fx.satin.on
            || fx.color_overlay.on
            || fx.gradient_overlay.on
            || fx.pattern_overlay.on
            || (fx.stroke.on && fx.stroke.position > 0)
    });
    let mut fill_mask: Option<Mask> = None;
    // stroke behind the fill (twice the width: the fill covers its inner half, so what shows
    // is the width asked for), or the hollow outline alone
    for (glyph, look, baseline, turned, squeeze) in &glyphs {
        let e = &look.effects;
        if e.stroke_width > 0.0 {
            // outside whole (twice the width, the fill covering its inner half), a centred
            // stroke's outside half, or nothing behind for an inside stroke (drawn over the
            // fill by the inner effects)
            let position = fx.map_or(0, |fx| fx.stroke.position);
            let width = match position {
                1 => 0.0,
                2 => e.stroke_width,
                _ => e.stroke_width * 2.0,
            };
            if width > 0.0
                && let Some((image, x0, y0)) = glyph_image_slant(f, glyph, at.0, *baseline, Some(width), scale(look, *squeeze), *turned, look.slant)
            {
                let bbox = (0.0, 0.0, out.w as f32, out.h as f32);
                each_pixel(&image, x0, y0, |x, y, c| {
                    if inside(x, y) {
                        let (colour, opacity, blend) = match fx {
                            Some(fx) => (stroke_fill_colour(fx, x, y, bbox), fx.stroke.opacity, fx.stroke.blend),
                            None => (e.stroke_color, 1.0, 0),
                        };
                        out.over_blend(x, y, colour, c * look.opacity * opacity, blend);
                    }
                });
            }
        }
        if let Some((image, x0, y0)) = glyph_image_slant(f, glyph, at.0, *baseline, look.stroke, scale(look, *squeeze), *turned, look.slant) {
            let colour = if look.stroke.is_some() && e.stroke_width > 0.0 { e.stroke_color } else { look.colour };
            if let Some(fx) = inner_fx {
                let pad = fx_pad(fx);
                let (mx0, my0) = (x0 + image.placement.left - pad, y0 - image.placement.top - pad);
                let (mx1, my1) = (
                    x0 + image.placement.left + image.placement.width as i32 + pad,
                    y0 - image.placement.top + image.placement.height as i32 + pad,
                );
                match &mut fill_mask {
                    None => fill_mask = Some(Mask::new(mx0, my0, mx1, my1)),
                    Some(mask) => mask.grow_to(mx0, my0, mx1, my1),
                }
            }
            let mask = &mut fill_mask;
            let fill_opacity = fx.map_or(1.0, |fx| fx.fill_opacity);
            each_pixel(&image, x0, y0, |x, y, c| {
                if inside(x, y) {
                    out.over(x, y, colour, c * look.opacity * fill_opacity);
                    if let Some(mask) = mask.as_mut() {
                        mask.add(x, y, c * look.opacity);
                    }
                }
            });
        }
        // made bold where the family has no bold face: a stroke round the letter in
        // its own colour, over the fill
        if look.embolden > 0.0
            && let Some((image, x0, y0)) = glyph_image_slant(
                f,
                glyph,
                at.0,
                *baseline,
                Some(look.embolden),
                scale(look, *squeeze),
                *turned,
                look.slant,
            )
        {
            let colour = if look.stroke.is_some() && e.stroke_width > 0.0 { e.stroke_color } else { look.colour };
            let fill_opacity = fx.map_or(1.0, |fx| fx.fill_opacity);
            let mask = &mut fill_mask;
            each_pixel(&image, x0, y0, |x, y, c| {
                if inside(x, y) {
                    out.over(x, y, colour, c * look.opacity * fill_opacity);
                    if let Some(mask) = mask.as_mut() {
                        mask.add(x, y, c * look.opacity);
                    }
                }
            });
        }
    }
    // underlines and strikethroughs, each stretch of a line's letters in such a run once
    for line in &laid.lines {
        let y = at.1 + line.baseline;
        for which in 0..2 {
            let deco = |look: &RunLook| if which == 0 { look.underline } else { look.strikethrough };
            let mut stretches: Vec<(f32, f32, usize)> = Vec::new();
            for g in &line.glyphs {
                if laid.looks.get(g.metadata).is_none_or(|l| deco(l).is_none()) {
                    continue;
                }
                match stretches.last_mut() {
                    Some((_, x1, run)) if *run == g.metadata => *x1 = x1.max(g.x + g.w),
                    _ => stretches.push((g.x, g.x + g.w, g.metadata)),
                }
            }
            let mut drawn_to = i32::MIN;
            for (sx0, sx1, run) in stretches {
                let Some((look, (offset, thickness))) =
                    laid.looks.get(run).and_then(|l| Some((l, deco(l)?)))
                else {
                    continue;
                };
                if line.vertical {
                    // down the column: beside it for an underline, through it for a strikethrough
                    let x = if which == 0 {
                        (at.0 + line.start + line.width + 2.0).round() as i32
                    } else {
                        (at.0 + line.start + line.width / 2.0).round() as i32
                    };
                    let thick = thickness.round().max(1.0) as i32;
                    for yy in (at.1 + line.top).round() as i32..(at.1 + line.bottom).round() as i32 {
                        for xx in x..x + thick {
                            if inside(xx, yy) {
                                out.over(xx, yy, look.colour, look.opacity);
                                if let Some(mask) = &mut fill_mask {
                                    mask.add(xx, yy, look.opacity);
                                }
                            }
                        }
                    }
                    continue;
                }
                let sx1 = sx1.min(line.start + line.width);
                let x0 = ((at.0 + sx0).floor() as i32).max(drawn_to);
                let x1 = (at.0 + sx1).ceil() as i32;
                drawn_to = drawn_to.max(x1);
                let base = y - look.raise;
                let (y0, y1) = (
                    (base + offset).round() as i32,
                    (base + offset + thickness).round().max((base + offset).round() + 1.0) as i32,
                );
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        if inside(xx, yy) {
                            out.over(xx, yy, look.colour, look.opacity * fx.map_or(1.0, |fx| fx.fill_opacity));
                            if let Some(mask) = &mut fill_mask {
                                mask.add(xx, yy, look.opacity);
                            }
                        }
                    }
                }
            }
        }
    }
    if let (Some(fx), Some(mask)) = (inner_fx, &fill_mask) {
        apply_inner_fx(out, mask, fx);
    }
}

/// How far round the fill its inner effects' masks must reach, so blurring the inverted mask
/// doesn't smear at the mask's edge.
fn fx_pad(fx: &LayerFx) -> i32 {
    let mut pad = 4.0_f32;
    if fx.inner_shadow.on {
        pad = pad.max(fx.inner_shadow.blur * 2.0 + fx.inner_shadow.dx.abs().max(fx.inner_shadow.dy.abs()));
    }
    if fx.inner_glow.on {
        pad = pad.max(fx.inner_glow.radius * 2.0);
    }
    if fx.bevel.on {
        pad = pad.max((fx.bevel.size + fx.bevel.soften) * 2.0);
    }
    if fx.satin.on {
        pad = pad.max(fx.satin.size * 2.0 + fx.satin.distance);
    }
    if fx.stroke.on && fx.stroke.position > 0 {
        pad = pad.max(fx.stroke.size);
    }
    (pad.ceil() as i32).clamp(4, 1024)
}

/// A falloff of an effect `size` pixels across shaped by its spread/choke (a distance shift,
/// the box blur here standing at sigma about the size), its contour (antialiased where set)
/// and its noise, as the GPU shader shapes it.
#[allow(clippy::too_many_arguments)]
fn shaped(a: f32, gain: f32, contour: u8, antialias: bool, noise: f32, x: i32, y: i32, size: f32) -> f32 {
    let v = spread_alpha_sigma(a, size.max(0.05), gain, gain.clamp(0.0, 1.0) * size);
    let v = if antialias {
        contour_curve_aa(contour, v, (0.75 / size.max(1.0)).clamp(0.02, 0.2))
    } else {
        contour_curve(contour, v)
    };
    let hash = {
        let n = (x as f32 * 12.9898 + y as f32 * 78.233).sin() * 43758.547;
        n - n.floor()
    };
    (v * (1.0 - noise.clamp(0.0, 1.0) * (1.0 - hash))).clamp(0.0, 1.0)
}

/// A precise glow's falloff from the paint's alpha blurred by about `radius`: run in pixels
/// of distance from the edge, solid through the choked share and easing to nothing at the
/// radius, as the GPU shader's precise glow does. `inner` falls from the edge inwards, or
/// gathers towards the middle where `centre`.
fn precise_glow(a: f32, radius: f32, choke: f32, inner: bool, centre: bool) -> f32 {
    let size = radius.max(0.0);
    let distance = distance_from_alpha(a, size.max(0.75));
    let solid = choke.clamp(0.0, 1.0) * size;
    let fade = (size - solid).max(1.0);
    let t = if !inner {
        (1.0 - (distance - solid).max(0.0) / fade).clamp(0.0, 1.0)
    } else if centre {
        if choke <= 0.0 {
            (-distance / size.max(1.0)).clamp(0.0, 1.0)
        } else {
            ((-distance - fade) / fade + 1.0).clamp(0.0, 1.0)
        }
    } else {
        (1.0 - (-distance - solid).max(0.0) / fade).clamp(0.0, 1.0)
    };
    t * t * (3.0 - 2.0 * t)
}

/// Where a gradient run stands at (`x`, `y`) in the box `bbox` (x0, y0, x1, y1), as the GPU
/// shader runs it across the canvas: style 0 linear, 1 radial, 2 angle, 3 reflected, 4 diamond.
#[allow(clippy::too_many_arguments)]
fn gradient_t(
    style: u8,
    x: f32,
    y: f32,
    bbox: (f32, f32, f32, f32),
    angle_deg: f32,
    scale: f32,
    reverse: bool,
    align: bool,
    dither: bool,
) -> f32 {
    let (w, h) = ((bbox.2 - bbox.0).max(1.0), (bbox.3 - bbox.1).max(1.0));
    let angle = angle_deg.to_radians();
    let dir = (angle.cos(), -angle.sin());
    let rel = (x - (bbox.0 + w * 0.5), y - (bbox.1 + h * 0.5));
    let mut t = match style {
        1 => ((rel.0 * rel.0 + rel.1 * rel.1).sqrt() / (0.5 * (w * w + h * h).sqrt()).max(1.0)) / scale.max(0.01),
        2 => ((-rel.1).atan2(rel.0) - angle).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU,
        4 => {
            let q = (rel.0 * dir.0 + rel.1 * dir.1, -rel.0 * dir.1 + rel.1 * dir.0);
            ((q.0.abs() + q.1.abs()) / (0.5 * w.max(h)).max(1.0)) / scale.max(0.01)
        }
        _ => {
            let along = if align {
                let px = x - bbox.0;
                let py = y - bbox.1;
                let least = [0.0, w * dir.0, h * dir.1, w * dir.0 + h * dir.1].into_iter().fold(f32::MAX, f32::min);
                let span = (w * dir.0.abs() + h * dir.1.abs()).max(1.0);
                (px * dir.0 + py * dir.1 - least) / span
            } else {
                0.5 + (rel.0 * dir.0 + rel.1 * dir.1) / w.max(h).max(1.0)
            };
            let t = 0.5 + (along - 0.5) / scale.max(0.01);
            if style == 3 { (t - 0.5).abs() * 2.0 } else { t }
        }
    };
    if reverse {
        t = 1.0 - t;
    }
    if dither {
        let n = (x * 12.9898 + y * 78.233).sin() * 43758.547;
        t += (n - n.floor() - 0.5) * 0.004;
    }
    t.clamp(0.0, 1.0)
}

/// The layer effects laid over the letters' fill (`mask` its coverage), near Photoshop's order:
/// pattern, gradient and colour overlays, satin, bevel, inner glow, inner shadow and an inside
/// stroke, each clipped to the fill (the bevel's outside part past it), blended by its own mode
/// and showing at its own strength where the fill opacity faded the paint.
fn apply_inner_fx(out: &mut Picture, mask: &Mask, fx: &LayerFx) {
    // the fill's own box, for the gradients' runs
    let (mut bx0, mut by0, mut bx1, mut by1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for y in 0..mask.h {
        for x in 0..mask.w {
            if mask.alpha[y * mask.w + x] > 0.003 {
                bx0 = bx0.min(mask.x0 + x as i32);
                by0 = by0.min(mask.y0 + y as i32);
                bx1 = bx1.max(mask.x0 + x as i32);
                by1 = by1.max(mask.y0 + y as i32);
            }
        }
    }
    if bx1 < bx0 {
        return;
    }
    let bbox = (bx0 as f32, by0 as f32, bx1 as f32, by1 as f32);
    let blurred = |radius: f32| {
        let mut m = mask.clone();
        m.blur(radius.round().max(0.0) as usize);
        m
    };
    let inverted_blurred = |radius: f32| {
        let mut inv = mask.clone();
        for v in &mut inv.alpha {
            *v = 1.0 - *v;
        }
        inv.blur(radius.round().max(0.0) as usize);
        inv
    };
    let inner_glow = fx.inner_glow.on.then(|| {
        if fx.inner_glow.technique == 1 || fx.inner_glow.source == 1 {
            blurred(fx.inner_glow.radius)
        } else {
            inverted_blurred(fx.inner_glow.radius)
        }
    });
    let inner_shadow = fx.inner_shadow.on.then(|| inverted_blurred(fx.inner_shadow.blur));
    let satin_mask = fx.satin.on.then(|| blurred(fx.satin.size));
    let bevel_height = fx.bevel.on.then(|| blurred((fx.bevel.size + fx.bevel.soften).max(1.0)));
    // the bevel's height at a pixel, as the GPU shader heights it: a chisel's straight ramp
    // in pixels of distance from the edge, a pillow's ridge at the edge, a stroke emboss's
    // ridge along the stroke's band, then remapped/grained by its sub-items
    let height_at = |height: &Mask, x: i32, y: i32| {
        let a = height.at(x, y);
        let size = fx.bevel.size.max(1.0);
        let sigma = (fx.bevel.size + fx.bevel.soften).max(1.0);
        let mut h = if fx.bevel.style == 4 {
            let half = fx.stroke.size * 0.5;
            let middle = match fx.stroke.position {
                0 => half,
                1 => -half,
                _ => 0.0,
            };
            let across = ((distance_from_alpha(a, sigma) - middle) / size).clamp(-1.0, 1.0);
            0.5 + 0.5 * (std::f32::consts::PI * across).cos()
        } else if fx.bevel.technique == 1 {
            (0.5 - distance_from_alpha(a, sigma) / size).clamp(0.0, 1.0)
        } else if fx.bevel.technique == 2 {
            let ramp = (0.5 - distance_from_alpha(a, sigma) / size).clamp(0.0, 1.0);
            ramp * ramp * (3.0 - 2.0 * ramp)
        } else {
            a
        };
        if fx.bevel.style == 3 {
            h = 1.0 - (2.0 * h - 1.0).abs();
        }
        if fx.bevel.contour_on {
            let c = contour_curve(fx.bevel.contour_preset, h);
            h += (c - h) * fx.bevel.contour_range;
        }
        if fx.bevel.texture_on {
            let mut grain =
                pattern_value(fx.bevel.texture_pattern, x as f32, y as f32, fx.bevel.texture_scale, 0.0) - 0.5;
            if fx.bevel.texture_invert {
                grain = -grain;
            }
            h = (h + grain * fx.bevel.texture_depth * 0.5).clamp(0.0, 1.0);
        }
        h
    };
    let light = fx.bevel_angle().to_radians();
    let mut light_dir = (light.cos(), -light.sin());
    if !fx.bevel.direction_up {
        light_dir = (-light_dir.0, -light_dir.1);
    }
    let altitude = fx.bevel.altitude.to_radians().cos() / 30.0_f32.to_radians().cos();
    let bevel_shade = |height: &Mask, x: i32, y: i32| {
        let gx = height_at(height, x + 1, y) - height_at(height, x - 1, y);
        let gy = height_at(height, x, y + 1) - height_at(height, x, y - 1);
        // a pillow's ridge slopes twice as steep as the height it ridges, a stroke emboss's
        // cosine ridge about pi/2 as steep: taken back out, so the depth means the same
        let steep = match fx.bevel.style {
            3 => 0.5,
            4 => 0.636_619_8,
            _ => 1.0,
        };
        let shade =
            -(gx * light_dir.0 + gy * light_dir.1) * fx.bevel.size.max(1.0) * fx.bevel.depth * 2.0 * altitude * steep;
        let mag = if fx.bevel.gloss_contour == 0 {
            shade.abs()
        } else if fx.bevel.antialias {
            contour_curve_aa(
                fx.bevel.gloss_contour,
                shade.abs().clamp(0.0, 1.0),
                (1.0 / fx.bevel.size.max(1.0)).clamp(0.02, 0.15),
            )
        } else {
            contour_curve(fx.bevel.gloss_contour, shade.abs().clamp(0.0, 1.0))
        };
        shade.signum() * mag
    };
    // the bevel's outside part (outer bevel, emboss, pillow emboss) past the fill
    if let Some(height) = &bevel_height
        && matches!(fx.bevel.style, 0 | 2 | 3)
    {
        let reach = (fx.bevel.size + fx.bevel.soften).ceil() as i32 + 2;
        for y in (by0 - reach)..=(by1 + reach) {
            for x in (bx0 - reach)..=(bx1 + reach) {
                let cover = mask.at(x, y).clamp(0.0, 1.0);
                if cover >= 0.999 {
                    continue;
                }
                let shade = bevel_shade(height, x, y);
                if shade > 0.0 {
                    out.over_blend(
                        x,
                        y,
                        fx.bevel.highlight_color,
                        shade * fx.bevel.highlight_opacity * (1.0 - cover),
                        fx.bevel.highlight_blend,
                    );
                } else {
                    out.over_blend(
                        x,
                        y,
                        fx.bevel.shadow_color,
                        -shade * fx.bevel.shadow_opacity * (1.0 - cover),
                        fx.bevel.shadow_blend,
                    );
                }
            }
        }
    }
    for y in by0..=by1 {
        for x in bx0..=bx1 {
            let cover = mask.at(x, y).clamp(0.0, 1.0);
            if cover <= 0.003 {
                continue;
            }
            if fx.pattern_overlay.on {
                let colour = pattern_colour(
                    fx.pattern_overlay.pattern_id,
                    x as f32,
                    y as f32,
                    fx.pattern_overlay.scale,
                    fx.pattern_overlay.angle,
                );
                let amount = fx.pattern_overlay.opacity * cover;
                out.effect_tint(x, y, colour, amount, fx.pattern_overlay.blend, amount);
            }
            if fx.gradient_overlay.on {
                let g = &fx.gradient_overlay;
                let t = gradient_t(
                    g.style, x as f32, y as f32, bbox, g.angle, g.scale, g.reverse, g.align_layer, g.dither,
                );
                let colour = [0, 1, 2].map(|i| g.color_a[i] + (g.color_b[i] - g.color_a[i]) * t);
                let amount = g.opacity * cover;
                out.effect_tint(x, y, colour, amount, g.blend, amount);
            }
            if fx.color_overlay.on {
                let amount = fx.color_overlay.opacity * cover;
                out.effect_tint(x, y, fx.color_overlay.color, amount, fx.color_overlay.blend, amount);
            }
            if let Some(satin) = &satin_mask {
                let a = fx.satin.angle.to_radians();
                let dx = (a.cos() * fx.satin.distance).round() as i32;
                let dy = (-a.sin() * fx.satin.distance).round() as i32;
                let (b1, b2) = (satin.at(x + dx, y + dy), satin.at(x - dx, y - dy));
                let mut prof = (2.0 * (b1 * (1.0 - b2) + b2 * (1.0 - b1))).clamp(0.0, 1.0);
                if fx.satin.invert {
                    prof = 1.0 - prof;
                }
                prof = if fx.satin.antialias {
                    contour_curve_aa(fx.satin.contour, prof, (0.75 / fx.satin.size.max(1.0)).clamp(0.02, 0.2))
                } else {
                    contour_curve(fx.satin.contour, prof)
                };
                let amount = fx.satin.opacity * prof * cover;
                out.effect_tint(x, y, fx.satin.color, amount, fx.satin.blend, amount);
            }
            if let Some(height) = &bevel_height
                && fx.bevel.style > 0
            {
                let shade = bevel_shade(height, x, y);
                if shade > 0.0 {
                    let amount = (shade * fx.bevel.highlight_opacity).min(1.0) * cover;
                    out.effect_tint(x, y, fx.bevel.highlight_color, amount, fx.bevel.highlight_blend, amount);
                } else {
                    let amount = (-shade * fx.bevel.shadow_opacity).min(1.0) * cover;
                    out.effect_tint(x, y, fx.bevel.shadow_color, amount, fx.bevel.shadow_blend, amount);
                }
            }
            if let Some(glow) = &inner_glow {
                let g = &fx.inner_glow;
                let precise = g.technique == 1;
                let mut a = if precise {
                    precise_glow(glow.at(x, y), g.radius, g.choke, true, g.source == 1)
                } else {
                    glow.at(x, y)
                };
                a = a.clamp(0.0, 1.0).powf((1.0 - 2.0 * g.range).exp2());
                let choke = if precise { 0.0 } else { g.choke };
                a = shaped(a, choke, g.contour, g.antialias, g.noise, x, y, g.radius);
                let colour = if g.fill_type == 1 {
                    let hash = {
                        let n = (x as f32 * 12.9898 + y as f32 * 78.233).sin() * 43758.547;
                        n - n.floor()
                    };
                    let t = (1.0 - a + (hash - 0.5) * g.jitter).clamp(0.0, 1.0);
                    [0, 1, 2].map(|i| g.color[i] + (g.color_b[i] - g.color[i]) * t)
                } else {
                    g.color
                };
                let amount = g.opacity * a * cover;
                out.effect_tint(x, y, colour, amount, g.blend, amount);
            }
            if let Some(inv) = &inner_shadow {
                let s = &fx.inner_shadow;
                let (dx, dy) = (s.dx.round() as i32, s.dy.round() as i32);
                let a = shaped(inv.at(x - dx, y - dy), s.spread, s.contour, s.antialias, s.noise, x, y, s.blur);
                let amount = s.opacity * a * cover;
                out.effect_tint(x, y, s.color, amount, s.blend, amount);
            }
            if fx.stroke.on && fx.stroke.position > 0 && fx.stroke.size > 0.0 {
                // the inside band: the fill less its erosion by the stroke's width (half of it
                // for a centred stroke, whose outside half was drawn behind the fill)
                let reach = if fx.stroke.position == 2 { fx.stroke.size * 0.5 } else { fx.stroke.size };
                let mut eroded = cover;
                for i in 0..16 {
                    let ang = i as f32 * std::f32::consts::TAU / 16.0;
                    for r in [reach * 0.5, reach] {
                        let (ox, oy) = ((ang.cos() * r).round() as i32, (ang.sin() * r).round() as i32);
                        eroded = eroded.min(mask.at(x + ox, y + oy));
                    }
                }
                let band = (cover - eroded).clamp(0.0, 1.0);
                let colour = stroke_fill_colour(fx, x, y, (0.0, 0.0, out.w as f32, out.h as f32));
                let amount = band * fx.stroke.opacity;
                out.effect_tint(x, y, colour, amount, fx.stroke.blend, amount);
            }
        }
    }
}

/// The stroke's fill colour at a pixel: its colour, its gradient across `bbox`, or its pattern.
fn stroke_fill_colour(fx: &LayerFx, x: i32, y: i32, bbox: (f32, f32, f32, f32)) -> [f32; 3] {
    let s = &fx.stroke;
    match s.fill_type {
        1 => {
            let t = gradient_t(
                0, x as f32, y as f32, bbox, s.gradient_angle, s.gradient_scale, s.gradient_reverse, true, false,
            );
            [0, 1, 2].map(|i| s.gradient_a[i] + (s.gradient_b[i] - s.gradient_a[i]) * t)
        }
        2 => pattern_colour(s.pattern_id, x as f32, y as f32, s.pattern_scale, 0.0),
        _ => s.color,
    }
}

/// Character `index` of `text`: which of its lines it is on, and how far into that line (bytes).
/// A place in `text` counted in UTF-16 units (as Android's and Java's strings count, an emoji two)
/// as the characters the core's text calls take (`text_caret`, `draw_chosen_text`); a place
/// inside a pair counts as after it.
#[uniffi::export]
pub fn text_index_from_utf16(text: String, utf16: u32) -> u32 {
    let mut units = 0u32;
    let mut chars = 0u32;
    for c in text.chars() {
        if units >= utf16 {
            break;
        }
        units += c.len_utf16() as u32;
        chars += 1;
    }
    chars
}

/// A character place in `text` (as the core counts) in UTF-16 units, as Android's strings count.
#[uniffi::export]
pub fn text_index_to_utf16(text: String, index: u32) -> u32 {
    text.chars().take(index as usize).map(|c| c.len_utf16() as u32).sum()
}

/// Character `index` of the text as typed, as a character of the text shown: in capitals one
/// letter can show as several ("ß" as "SS").
fn shown_index(t: &TextInfo, index: usize) -> usize {
    if !t.all_caps {
        return index;
    }
    t.text.chars().take(index).map(|c| c.to_uppercase().count()).sum()
}

fn place_of(text: &str, index: usize) -> (usize, usize) {
    let byte = text.char_indices().nth(index).map_or(text.len(), |(b, _)| b);
    let before = text.get(..byte).unwrap_or("");
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    (before.matches('\n').count(), byte - line_start)
}

/// Where the caret before byte `offset` of the text's line `paragraph` stands: which line as laid
/// out, and its x from the box's left.
fn caret_in(laid: &Laid, paragraph: usize, offset: usize) -> Option<(usize, f32)> {
    let mut last = None;
    for (i, line) in laid.lines.iter().enumerate().filter(|(_, l)| l.paragraph == paragraph) {
        if let Some(g) = line.glyphs.iter().find(|g| g.start <= offset && offset < g.end) {
            return Some((i, if g.level.is_rtl() { g.x + g.w } else { g.x }));
        }
        last = Some((i, line));
    }
    // past its last letter: after it, on its last line (an empty one by how it aligns)
    let (i, line) = last?;
    let x = match line.glyphs.last() {
        Some(g) if g.level.is_rtl() => g.x,
        Some(g) => g.x + g.w,
        None => match laid.align {
            TextAlignment::Center => laid.width / 2.0,
            TextAlignment::Right => laid.width,
            TextAlignment::Left | TextAlignment::Justify => 0.0,
        },
    };
    Some((i, x))
}

/// Where the caret stands before character `index` of the text, on the canvas (pixels): its x
/// and its line's top and bottom. Where the next letter runs down, the caret runs across its
/// column instead, at the height that letter stands: its two ends, the right one first, then
/// the left (x, y, x, y). In a word standing across a column, and in a stretch running the
/// other way from the text round it, it stands upright at the letter it is before, as it
/// does in text running across.
#[uniffi::export]
pub fn text_caret(info: TextInfo, index: u32) -> Vec<f32> {
    let info = sane(info);
    let laid = lay_out(&mut fonts(), &info);
    let top = info.y - info.baseline * info.size;
    // turned text's caret turns with it, about the box's corner as the letters do
    let at = |dx: f32, dy: f32| {
        let (cx, cy) = turned(info.rotation, dx, dy);
        (info.x + cx, top + cy)
    };
    if laid.mixed {
        return caret_boundary(&info, &laid, index as usize).map_or(Vec::new(), |place| {
            if place.down || info.rotation != 0.0 {
                let (x0, y0) = at(place.seg[0], place.seg[1]);
                let (x1, y1) = at(place.seg[2], place.seg[3]);
                vec![x0, y0, x1, y1]
            } else {
                vec![info.x + place.seg[0], top + place.seg[1], top + place.seg[3]]
            }
        });
    }
    if laid.vertical {
        // inside a word standing across its column, the caret stands upright in it
        if let Some(place) = caret_boundary(&info, &laid, index as usize).filter(|place| place.inline) {
            if info.rotation == 0.0 {
                return vec![info.x + place.seg[0], top + place.seg[1], top + place.seg[3]];
            }
            let (x0, y0) = at(place.seg[0], place.seg[1]);
            let (x1, y1) = at(place.seg[2], place.seg[3]);
            return vec![x0, y0, x1, y1];
        }
        return vertical_caret(&info, &laid, index as usize).map_or(Vec::new(), |(right, y, left)| {
            let (rx, ry) = at(right, y);
            let (lx, ly) = at(left, y);
            vec![rx, ry, lx, ly]
        });
    }
    let (paragraph, offset) = place_of(&shown(&info), shown_index(&info, index as usize));
    let Some((line, x)) = caret_in(&laid, paragraph, offset) else { return Vec::new() };
    let Some(line) = laid.lines.get(line) else { return Vec::new() };
    if info.rotation == 0.0 {
        return vec![info.x + x, top + line.top, top + line.bottom];
    }
    let (tx, ty) = at(x, line.top);
    let (bx, by) = at(x, line.bottom);
    vec![tx, ty, bx, by]
}

/// A place between characters as laid out: which character it is before, the segment the
/// caret stands on there in box pixels (across its column running down, upright running
/// across), whether it runs down, whether it is a word standing across its column, and
/// whether it is the start of the letter after it (rather than the end of the one before).
#[derive(Clone, Copy)]
struct Boundary {
    index: usize,
    /// Past the last character of the letter this place bounds.
    last: usize,
    seg: [f32; 4],
    down: bool,
    inline: bool,
    start: bool,
}

/// Every place between characters of the text as laid out, each letter's two sides and
/// mixed text's empty lines.
fn boundaries(info: &TextInfo, laid: &Laid) -> Vec<Boundary> {
    let (shown, sources) = shown_mapped(info);
    let starts = paragraph_starts(&shown);
    let mut out = Vec::new();
    for line in &laid.lines {
        for g in &line.glyphs {
            let Some((first, last)) = glyph_range(&shown, &starts, &sources, line.paragraph, g) else {
                continue;
            };
            let (start_seg, end_seg) = if line.vertical {
                (
                    [line.start + line.width, line.top, line.start, line.top],
                    [line.start + line.width, line.bottom, line.start, line.bottom],
                )
            } else {
                let (left, right) = (g.x, g.x + g.w.max(0.0));
                let (before, after) = if g.level.is_rtl() { (right, left) } else { (left, right) };
                ([before, line.top, before, line.bottom], [after, line.top, after, line.bottom])
            };
            out.push(Boundary {
                index: first,
                last,
                seg: start_seg,
                down: line.vertical,
                inline: line.inline,
                start: true,
            });
            out.push(Boundary {
                index: last,
                last,
                seg: end_seg,
                down: line.vertical,
                inline: line.inline,
                start: false,
            });
        }
    }
    for (index, [left, top, width, height], down) in &laid.empty_places {
        let seg = if *down {
            [left + width, *top, *left, *top]
        } else {
            [*left, *top, *left, top + height]
        };
        out.push(Boundary { index: *index, last: *index, seg, down: *down, inline: false, start: true });
    }
    out
}

/// The caret's place before character `index`: the start of the letter there where there
/// is one (so at the join of two stretches it stands the way the next stretch runs), else
/// the end of the letter before it, a place inside a letter with its marks at that
/// letter's start, and an empty line's place in one with no letters.
fn caret_boundary(info: &TextInfo, laid: &Laid, index: usize) -> Option<Boundary> {
    let places = boundaries(info, laid);
    let count = info.text.chars().count();
    let index = index.min(count);
    if let Some(place) = places
        .iter()
        .filter(|place| place.index == index)
        .min_by_key(|place| !place.start)
    {
        return Some(Boundary { ..*place });
    }
    // inside a letter with its marks: that letter's start
    if let Some(place) = places.iter().find(|place| place.start && place.index < index && index < place.last) {
        return Some(*place);
    }
    // before a character that shows nothing: the first place after it, else the last
    // before it
    places
        .iter()
        .filter(|place| place.index > index)
        .min_by_key(|place| (place.index, !place.start))
        .or_else(|| places.iter().filter(|place| place.index < index).max_by_key(|place| place.index))
        .map(|place| Boundary { ..*place })
}

/// Where vertical text's caret before character `index` stands, in box pixels: its column's
/// right edge, its height, and the column's left edge. The column is the text's own line the
/// place is on (a place before a line break ends that line's column, one after it starts the
/// next column to the left); the height is the top of the letter it stands before, the bottom
/// of the column's last letter at its end, and where an empty column's first letter would
/// stand in one with no letters. The tracking and leading are already in the letters' places
/// and the columns', so the caret follows them, and the alignment in both.
fn vertical_caret(info: &TextInfo, laid: &Laid, index: usize) -> Option<(f32, f32, f32)> {
    let count = info.text.chars().count();
    let index = index.min(count);
    let column = info
        .text
        .chars()
        .take(index)
        .filter(|c| *c == '\n')
        .count()
        .min(laid.columns.len().saturating_sub(1));
    let standing = laid.columns.get(column)?;
    let (shown, sources) = shown_mapped(info);
    let starts = paragraph_starts(&shown);
    let lines: Vec<(&Line, Option<(usize, usize)>)> = laid
        .lines
        .iter()
        .filter(|line| line.column == column)
        .map(|line| (line, line_range(&shown, &starts, &sources, line)))
        .collect();
    // before a line break, or past the text's end: the end of this column
    let at_end = index == count || info.text.chars().nth(index) == Some('\n');
    let y = if at_end {
        lines.last().map_or(standing.top, |(line, _)| line.bottom)
    } else {
        // the first letter at or after the place (one inside a letter with its marks, that
        // letter's top; a character that shows nothing, the next letter's); past them all, the
        // column's end
        lines
            .iter()
            .find(|(_, range)| range.is_some_and(|(_, end)| index < end))
            .map_or_else(
                || lines.last().map_or(standing.top, |(line, _)| line.bottom),
                |(line, _)| line.top,
            )
    };
    Some((standing.left + standing.width, y, standing.left))
}

/// The place between characters of the text (as the core counts them) nearest canvas point
/// (`x`, `y`): on the line laid out nearest it, before or after the letter nearest it; in
/// vertical text, in the column nearest it, above or below the letter nearest it.
pub(crate) fn index_at(info: &TextInfo, x: f32, y: f32) -> Option<usize> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let info = &sane(info.clone());
    let laid = lay_out(&mut fonts(), info);
    // back into the box's own (unturned) coordinates, where the letters are laid out
    let (bx, by) = turned(-info.rotation, x - info.x, y - (info.y - info.baseline * info.size));
    if laid.mixed {
        // the place whose caret segment the point is nearest, whichever way it runs
        let apart = |seg: [f32; 4]| {
            let (dx, dy) = (seg[2] - seg[0], seg[3] - seg[1]);
            let along = if dx * dx + dy * dy > 0.0 {
                (((bx - seg[0]) * dx + (by - seg[1]) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (bx - (seg[0] + dx * along)).hypot(by - (seg[1] + dy * along))
        };
        return boundaries(info, &laid)
            .into_iter()
            .min_by(|a, b| apart(a.seg).total_cmp(&apart(b.seg)))
            .map(|place| place.index);
    }
    if laid.vertical {
        return vertical_index_at(info, &laid, bx, by);
    }
    let off = |l: &Line| if by < l.top { l.top - by } else { (by - l.bottom).max(0.0) };
    let line = laid.lines.iter().min_by(|a, b| off(a).total_cmp(&off(b)))?;
    // each letter's two sides: before it and after it (the other way round right to left)
    let sides = line.glyphs.iter().flat_map(|g| {
        let (left, right) = (g.x, g.x + g.w);
        if g.level.is_rtl() { [(g.start, right), (g.end, left)] } else { [(g.start, left), (g.end, right)] }
    });
    let offset = sides.min_by(|a, b| (a.1 - bx).abs().total_cmp(&(b.1 - bx).abs())).map_or(0, |s| s.0);
    // back from the line's bytes to a character of the text shown, then of the text as typed
    let (text, typed) = shown_mapped(info);
    let line_start = match line.paragraph {
        0 => 0,
        n => text.match_indices('\n').nth(n - 1).map_or(text.len(), |(i, _)| i + 1),
    };
    let shown = text.get(..(line_start + offset).min(text.len())).map_or(0, |s| s.chars().count());
    Some(typed.get(shown).copied().unwrap_or_else(|| info.text.chars().count()))
}

/// The place between characters of vertical text nearest box point (`bx`, `by`): in the column
/// nearest it sideways, at the letter boundary nearest it down the column (above a letter or
/// below the column's last); an empty column's start.
fn vertical_index_at(info: &TextInfo, laid: &Laid, bx: f32, by: f32) -> Option<usize> {
    let off = |column: &Column| {
        if bx < column.left {
            column.left - bx
        } else {
            (bx - (column.left + column.width)).max(0.0)
        }
    };
    let (column, _) = laid.columns.iter().enumerate().min_by(|(_, a), (_, b)| off(a).total_cmp(&off(b)))?;
    // in a word standing across its column, the letter boundary nearest across it
    if let Some(place) = boundaries(info, laid)
        .into_iter()
        .filter(|place| place.inline && by >= place.seg[1] && by <= place.seg[3])
        .min_by(|a, b| (a.seg[0] - bx).abs().total_cmp(&(b.seg[0] - bx).abs()))
    {
        return Some(place.index);
    }
    let (shown, sources) = shown_mapped(info);
    let starts = paragraph_starts(&shown);
    let mut best: Option<(usize, f32)> = None;
    for line in laid.lines.iter().filter(|line| line.column == column) {
        let Some((start, end)) = line_range(&shown, &starts, &sources, line) else { continue };
        let places = vec![(start, line.top), (end, line.bottom)];
        for (place, y) in places {
            if best.is_none_or(|(_, nearest)| (y - by).abs() < (nearest - by).abs()) {
                best = Some((place, y));
            }
        }
    }
    match best {
        Some((place, _)) => Some(place),
        // an empty column: its start, past the earlier lines and their breaks
        None => Some(info.text.split('\n').take(column).map(|line| line.chars().count() + 1).sum()),
    }
}

/// The word around place `index` of `text` (as the core counts): from just after the last space
/// or line break before it to just before the first at or after it.
pub(crate) fn word_at(text: &str, index: usize) -> (usize, usize) {
    let chars: Vec<char> = text.chars().collect();
    let at = index.min(chars.len());
    let (before, after) = chars.split_at(at);
    let start = before.iter().rposition(|c| c.is_whitespace()).map_or(0, |i| i + 1);
    let end = after.iter().position(|c| c.is_whitespace()).map_or(chars.len(), |i| at + i);
    (start, end)
}

/// Whose ring goes round chosen letters: each app's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChosenRing {
    /// The tablet's: a stroke [`TABLET_RING`] of the text's size, at least a pixel.
    Tablet,
    /// The phone's, as measured: it shows [`PHONE_RING`] of the text's size outside the letters
    /// (about 0.4 of a regular stem), never under [`PHONE_RING_LEAST`] canvas pixels.
    Phone,
}

const TABLET_RING: f32 = 0.08;
const PHONE_RING: f32 = 0.05;
const PHONE_RING_LEAST: f32 = 6.5;

/// The stroke round a chosen letter's outline at `size` (canvas pixels). Half of it lies under the
/// letter drawn again over it, so the phone's is twice the ring that shows.
pub(crate) fn chosen_ring_stroke(size: f32, rule: ChosenRing) -> f32 {
    match rule {
        ChosenRing::Tablet => (size * TABLET_RING).max(1.0),
        ChosenRing::Phone => 2.0 * (size * PHONE_RING).max(PHONE_RING_LEAST),
    }
}

/// The most pixels the picture of chosen letters takes (64 MB): one bigger isn't made, as a
/// phone may not have the memory for it (nor for the app's copy of it).
const CHOSEN_MOST: i64 = 4096 * 4096;

/// A picture of part of the canvas: its top left corner and size (pixels) and its premultiplied
/// RGBA8.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TextPicture {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The letters from character `start` to `end` of the text, chosen: ringed in `ring` (ARGB) with
/// the letters over it in their own colour, cut to their lines' height (a vertical letter's, to
/// its place in its column, each column's stretch its own); none if no letters are, or if the
/// picture would be bigger than [`CHOSEN_MOST`]. The tablet's ring; the phone app takes
/// [`draw_chosen_text_phone`].
#[uniffi::export]
pub fn draw_chosen_text(info: TextInfo, start: u32, end: u32, ring: u32) -> Option<TextPicture> {
    chosen_text(info, start, end, ring, ChosenRing::Tablet)
}

/// [`draw_chosen_text`] with the phone's ring round the letters.
#[uniffi::export]
pub fn draw_chosen_text_phone(info: TextInfo, start: u32, end: u32, ring: u32) -> Option<TextPicture> {
    chosen_text(info, start, end, ring, ChosenRing::Phone)
}

fn chosen_text(info: TextInfo, start: u32, end: u32, ring: u32, rule: ChosenRing) -> Option<TextPicture> {
    let (start, end) = (start.min(end) as usize, start.max(end) as usize);
    if start == end {
        return None;
    }
    let info = sane(info);
    let mut guard = fonts();
    let f = &mut *guard;
    let laid = lay_out(f, &info);
    let (text, sources) = shown_mapped(&info);
    let starts = paragraph_starts(&text);
    let (from, to) = (place_of(&text, shown_index(&info, start)), place_of(&text, shown_index(&info, end)));
    // a glyph is chosen when the characters it shows meet the chosen stretch: across the shown
    // text's lines as laid out, or, vertical, by the characters each letter came from (the
    // breaks between its columns show no letter, so a stretch over one rings the letters on
    // either side of it and nothing between)
    let chosen = |line: &Line, g: &LayoutGlyph| {
        if laid.vertical || laid.mixed {
            glyph_range(&text, &starts, &sources, line.paragraph, g)
                .is_some_and(|(first, last)| first < end && start < last)
        } else {
            let after_start = line.paragraph > from.0 || (line.paragraph == from.0 && g.end > from.1);
            let before_end = line.paragraph < to.0 || (line.paragraph == to.0 && g.start < to.1);
            after_start && before_end
        }
    };
    // each line's chosen stretch, from its line's top to its bottom (box pixels), and as far as
    // letters raised or lowered go; a vertical letter's stretch is its column's width at its
    // place down the column, widened by half the ring's stroke so the ring round it isn't cut
    // off at the column's sides
    let rects: Vec<[f32; 4]> = laid
        .lines
        .iter()
        .filter_map(|line| {
            let picked: Vec<&LayoutGlyph> = line.glyphs.iter().filter(|g| chosen(line, g)).collect();
            if picked.is_empty() {
                return None;
            }
            let mut span = [f32::MAX, line.top, f32::MIN, line.bottom];
            let mut pad = 0.0f32;
            for g in picked {
                let (raise, ascent, descent, size) = laid
                    .looks
                    .get(g.metadata)
                    .map_or((0.0, 0.0, 0.0, 0.0), |l| (l.raise, l.ascent, l.descent, l.size));
                let base = line.baseline - raise;
                span[0] = span[0].min(g.x);
                span[1] = span[1].min(base - ascent);
                span[2] = span[2].max(g.x + g.w);
                span[3] = span[3].max(base + descent);
                pad = pad.max(chosen_ring_stroke(size, rule) / 2.0);
            }
            if line.vertical {
                span[0] = line.start - pad;
                span[2] = line.start + line.width + pad;
            }
            (span[0] < span[2] && span[1] < span[3]).then_some(span)
        })
        .collect();
    let bounds = rects.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, r| {
        [b[0].min(r[0]), b[1].min(r[1]), b[2].max(r[2]), b[3].max(r[3])]
    });
    if rects.is_empty() {
        return None;
    }
    let (left, top) = (info.x, info.y - info.baseline * info.size);
    // turned text's ring turns with it: the picture holds the turned corners, and
    // is turned whole below about the box's corner, as the letters are drawn
    let corners = [(bounds[0], bounds[1]), (bounds[2], bounds[1]), (bounds[0], bounds[3]), (bounds[2], bounds[3])]
        .map(|(dx, dy)| turned(info.rotation, dx, dy));
    let mut span = corners.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, c| {
        [b[0].min(c.0), b[1].min(c.1), b[2].max(c.0), b[3].max(c.1)]
    });
    if info.rotation != 0.0 {
        // room for the letters as drawn unturned, before the picture is turned whole
        let pad = ((bounds[2] - bounds[0]).abs() + (bounds[3] - bounds[1]).abs())
            * info.rotation.to_radians().sin().abs()
            + 2.0;
        span = [span[0] - pad, span[1] - pad, span[2] + pad, span[3] + pad];
    }
    let (x, y) = ((left + span[0]).floor() as i32, (top + span[1]).floor() as i32);
    let (w, h) = (
        ((left + span[2]).ceil() as i32).saturating_sub(x).max(1),
        ((top + span[3]).ceil() as i32).saturating_sub(y).max(1),
    );
    // letters chosen in a picture too big to hold (huge text, all of it chosen) show no ring
    if i64::from(w) * i64::from(h) > CHOSEN_MOST {
        return None;
    }
    let mut out = Picture::new(w as u32, h as u32);
    // the picture's pixels, back in box pixels: inside a chosen stretch
    let (ox, oy) = (left - x as f32, top - y as f32);
    let inside = |px: i32, py: i32| {
        let (bx, by) = (px as f32 + 0.5 - ox, py as f32 + 0.5 - oy);
        rects.iter().any(|r| bx >= r[0] && bx < r[2] && by >= r[1] && by < r[3])
    };
    let ring_colour = [(ring >> 16) & 255, (ring >> 8) & 255, ring & 255].map(|c| c as f32 / 255.0);
    let ring_alpha = ((ring >> 24) & 255) as f32 / 255.0;
    for line in &laid.lines {
        for (gi, glyph) in line.glyphs.iter().enumerate().filter(|(_, g)| chosen(line, g)) {
            let Some(look) = laid.looks.get(glyph.metadata) else { continue };
            let width = chosen_ring_stroke(look.size, rule);
            let baseline = oy + line.baseline - look.raise;
            let squeeze = line.glyph_scale.get(gi).copied().unwrap_or(1.0);
            let Some((image, x0, y0)) = glyph_image_slant(f, glyph, ox, baseline, Some(width), (look.effects.scale_x * squeeze, look.effects.scale_y), line.turned.get(gi).copied().unwrap_or(false), look.slant) else { continue };
            each_pixel(&image, x0, y0, |px, py, c| {
                if inside(px, py) {
                    out.over(px, py, ring_colour, c * ring_alpha);
                }
            });
        }
    }
    // the letters again over their ring
    letters(f, &laid, &mut out, (ox, oy), None, inside);
    let rgba = rotate_rgba(&out.rgba, w as usize, h as usize, info.rotation, ox, oy);
    Some(TextPicture { x, y, width: w as u32, height: h as u32, rgba })
}

/// Glyph `key` from its outline: filled, or a stroke `width` wide round it, stretched by
/// `scale` (horizontal, vertical) and turned a quarter turn clockwise when `turned`: the
/// same outline its letter is filled from (hinted alike, a variable font at the letter's
/// weight, a slant made for a face with no italic of its own).
fn rendered(
    f: &mut Fonts,
    key: CacheKey,
    width: Option<f32>,
    scale: (f32, f32),
    turned: bool,
    slant: bool,
) -> Option<swash::scale::image::Image> {
    let font = f.system.get_font(key.font_id, key.font_weight)?;
    let wght = swash::Tag::from_be_bytes(*b"wght");
    let mut builder = f
        .strokes
        .builder(font.as_swash())
        .size(f32::from_bits(key.font_size_bits))
        // a stroked outline is not hinted: hinting snaps the outline to the pixel grid,
        // and stroking the snapped outline leaves stepped cuts round the letters where
        // Photoshop's stroke (a dilation of the shape) runs round and continuous
        .hint(width.is_none() && !key.flags.contains(CacheKeyFlags::DISABLE_HINTING));
    if let Some(axis) = font.as_swash().variations().find_by_tag(wght) {
        // (a font's own axis can be wrong way round: never a panic for it)
        let weight = f32::from(key.font_weight.0).min(axis.max_value()).max(axis.min_value());
        builder = builder.normalized_coords(font.as_swash().variations().normalized_coords([(wght, weight)]));
    }
    let mut scaler = builder.build();
    let mut transform = if slant || key.flags.contains(CacheKeyFlags::FAKE_ITALIC) {
        Transform::skew(Angle::from_degrees(14.0), Angle::from_degrees(0.0))
    } else {
        Transform::IDENTITY
    };
    if turned {
        // clockwise as it stands on screen: in the outline's own coordinates (y up)
        // that is a turn of -90 degrees, (x, y) to (y, -x)
        transform = transform.then_rotate(Angle::from_degrees(-90.0));
    }
    let transform = transform.then_scale(scale.0, scale.1);
    let mut render = Render::new(&[Source::Outline]);
    render
        .format(Format::Alpha)
        .offset(Vector::new(key.x_bin.as_float(), key.y_bin.as_float()))
        .transform(Some(transform));
    if let Some(width) = width {
        // round joins and caps, as a dilation's rim is round: mitered joins spike and
        // butt caps notch at the outline's sharp turns
        render.style(Stroke { join: Join::Round, start_cap: Cap::Round, end_cap: Cap::Round, ..Stroke::new(width) });
    }
    render.render(&mut scaler, key.glyph_id)
}

#[cfg(test)]
mod tests {
    use super::{fonts, lay_out, shown};
    use crate::text::{TextAlignment, TextInfo};

    /// A font collection of the faces in `fonts`.
    fn collection(fonts: &[Vec<u8>]) -> Vec<u8> {
        let word = |at: usize, font: &[u8]| u32::from_be_bytes([font[at], font[at + 1], font[at + 2], font[at + 3]]);
        let mut out = b"ttcf\0\x01\0\0".to_vec();
        out.extend((fonts.len() as u32).to_be_bytes());
        let mut at = 12 + 4 * fonts.len();
        for font in fonts {
            out.extend((at as u32).to_be_bytes());
            at += font.len().next_multiple_of(4);
        }
        let mut place = out.len();
        for font in fonts {
            // its tables are found from the start of the file
            let mut font = font.clone();
            for table in 0..usize::from(u16::from_be_bytes([font[4], font[5]])) {
                let entry = 12 + 16 * table + 8;
                let moved = word(entry, &font) + place as u32;
                font[entry..entry + 4].copy_from_slice(&moved.to_be_bytes());
            }
            place += font.len().next_multiple_of(4);
            font.resize(font.len().next_multiple_of(4), 0);
            out.extend(font);
        }
        out
    }

    #[test]
    fn a_collections_families_are_each_offered_and_text_set_in_one_draws_in_it() {
        let dir = std::env::temp_dir().join(format!("procraft-fonts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        super::set_text_font_folder(dir.to_string_lossy().into_owned());
        let inter = include_bytes!("../../../android/app/src/main/assets/fonts/Inter-Regular.ttf").to_vec();
        // the same font under a family of another name, wherever the file writes it
        let (from, to): (Vec<u8>, Vec<u8>) = (
            "Inter".encode_utf16().flat_map(u16::to_be_bytes).collect(),
            "Oxter".encode_utf16().flat_map(u16::to_be_bytes).collect(),
        );
        let mut other = inter.clone();
        for at in 0..other.len() - from.len() {
            if other[at..at + from.len()] == from[..] {
                other[at..at + to.len()].copy_from_slice(&to);
            }
        }
        let first = super::import_text_font(collection(&[inter, other]), "Two.ttc".to_owned()).unwrap();
        assert_eq!(first.name, "Inter");
        let offered = super::text_typefaces();
        let second = offered.iter().find(|t| t.name == "Oxter").expect("the second family");
        assert!(second.family.ends_with("Two.ttc#1"), "{second:?}");
        assert!(first.family.ends_with("Two.ttc"), "{first:?}");
        // each draws in its own family, a place the file hasn't in its first, and it reads back after
        let family = |font: &str| super::family_name(&mut fonts(), font);
        assert_eq!(family(&first.family), first.family);
        assert_eq!(family(&second.family), second.family);
        assert_eq!(family(&format!("{}#7", first.family)), first.family);
        // not a font: nothing kept
        assert!(super::import_text_font(b"not a font".to_vec(), "Bad.ttc".to_owned()).is_none());
        assert!(!dir.join("Bad.ttc").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn inter() {
        crate::add_text_font(include_bytes!("../../../android/app/src/main/assets/fonts/Inter-Regular.ttf").to_vec());
    }

    fn text(words: &str, width: f32) -> TextInfo {
        TextInfo {
            text: words.to_owned(),
            font: "inter".to_owned(),
            style: "Regular".to_owned(),
            size: 40.0,
            kerning: 0.0,
            tracking: 0.0,
            leading: 0.0,
            baseline: 0.0,
            opacity: 1.0,
            align: TextAlignment::Left,
            underline: false,
            outline: false,
            strikethrough: false,
            vertical: false,
            rotation: 0.0,
            all_caps: false,
            effects: Default::default(),
            r: 0.0,
            g: 0.0,
            b: 0.0,
            x: 0.0,
            y: 0.0,
            width,
            runs: Vec::new(),
        }
    }

    /// The text of each line as laid out.
    fn lines(t: &TextInfo) -> Vec<String> {
        let laid = lay_out(&mut fonts(), t);
        let words = shown(t);
        let paragraphs: Vec<&str> = words.split('\n').collect();
        laid.lines
            .iter()
            .map(|l| {
                let p = paragraphs[l.paragraph];
                let (a, b) = (l.glyphs.first().map_or(0, |g| g.start), l.glyphs.last().map_or(0, |g| g.end));
                p[a..b].to_owned()
            })
            .collect()
    }

    #[test]
    fn a_word_wider_than_the_box_breaks_by_letters_and_the_box_grows_down() {
        inter();
        let one = crate::text_box(text("Text", 0.0));
        let te = crate::text_box(text("Te", 0.0))[2];
        // words wrap whole where they fit
        assert_eq!(lines(&text("Text Text", one[2] + 5.0)), ["Text", "Text"]);
        // narrower than the word, it breaks between letters, the box as tall as the lines
        let narrow = text("Text", te + 1.0);
        assert_eq!(lines(&narrow), ["Te", "xt"]);
        let b = crate::text_box(narrow.clone());
        assert_eq!(b[2], te + 1.0);
        assert!((b[3] - 2.0 * one[3]).abs() < 1.0, "{} for a line {}", b[3], one[3]);
        // narrower than a letter, a letter a line
        assert_eq!(lines(&text("Text", 5.0)), ["T", "e", "x", "t"]);
    }

    #[test]
    fn each_run_draws_in_its_own_colour_and_raise() {
        use procraft_engine::document::TextRun;
        inter();
        let base = text("HHHH", 0.0);
        let plain = base.each_run().remove(0);
        let red = TextRun { len: 2, color: [1.0, 0.0, 0.0], ..plain.clone() };
        let blue = TextRun { len: 2, color: [0.0, 0.0, 1.0], baseline: 0.5, ..plain };
        let info = TextInfo { y: 30.0, runs: [red, blue].iter().map(crate::TextRunInfo::from).collect(), ..base };
        let b = crate::text_box(info.clone());
        let (w, h) = (b[2].ceil() as u32, (b[1] + b[3] + 10.0).ceil() as u32);
        let px = crate::draw_text(info, w, h);
        // each half's ink: its colour, and its top row
        let half = |left: bool| {
            let (mut colours, mut top) = (std::collections::BTreeSet::new(), u32::MAX);
            for y in 0..h {
                for x in 0..w {
                    let at = ((y * w + x) * 4) as usize;
                    let p = &px[at..at + 4];
                    if p[3] == 255 && (x < w / 2) == left {
                        colours.insert((p[0], p[1], p[2]));
                        top = top.min(y);
                    }
                }
            }
            (colours, top)
        };
        let (reds, red_top) = half(true);
        let (blues, blue_top) = half(false);
        assert_eq!(reds.into_iter().collect::<Vec<_>>(), [(255, 0, 0)]);
        assert_eq!(blues.into_iter().collect::<Vec<_>>(), [(0, 0, 255)]);
        // raised half the size (40): 20 pixels up
        assert!((red_top as i32 - blue_top as i32 - 20).abs() <= 1, "{red_top} {blue_top}");
    }

    #[test]
    fn vertical_enter_starts_a_new_column_to_the_left() {
        inter();
        let one = crate::text_box(TextInfo { vertical: true, ..text("αβ", 0.0) });
        let two = crate::text_box(TextInfo { vertical: true, ..text("αβ\nγ", 0.0) });
        // a second column: wider, no taller than the two-letter column
        assert!(two[2] > one[2] * 1.5, "one {one:?} two {two:?}");
        assert!((two[3] - one[3]).abs() < 1.0, "one {one:?} two {two:?}");
        // the first column is the rightmost: its ink sits right of the second column's
        let laid = lay_out(&mut fonts(), &TextInfo { vertical: true, ..text("αβ\nγ", 0.0) });
        let xs: Vec<f32> = laid.lines.iter().flat_map(|l| l.glyphs.iter().map(|g| g.x)).collect();
        assert_eq!(xs.len(), 3);
        assert!(xs[0] > xs[2] && (xs[0] - xs[1]).abs() < 2.0, "{xs:?}");
        // horizontal text is untouched by this
        let flat = crate::text_box(text("αβ\nγ", 0.0));
        assert!(flat[3] > one[3] / 2.0 && flat[2] < two[2], "{flat:?}");
    }


    #[test]
    fn the_vertical_caret_stands_across_its_column_and_the_chosen_letters_are_ringed_by_column() {
        inter();
        let info = TextInfo { vertical: true, ..text("αβ\nγ", 0.0) };
        let b = crate::text_box(info.clone());
        let caret = |i: u32| crate::text_caret(info.clone(), i);
        // before the first letter: across the first (rightmost) column at the box's top, its
        // right end at the box's right edge
        let first = caret(0);
        assert_eq!(first.len(), 4, "{first:?}");
        assert!((first[0] - (b[0] + b[2])).abs() < 0.01 && first[2] < first[0] - 10.0, "{first:?} {b:?}");
        assert!((first[1] - b[1]).abs() < 0.01 && first[1] == first[3], "{first:?} {b:?}");
        // before the second letter: the same column, a letter's height down; before the line
        // break, the column's foot
        let second = caret(1);
        let foot = caret(2);
        assert!(second[0] == first[0] && second[2] == first[2] && second[1] > first[1] + 30.0, "{second:?}");
        assert!(foot[0] == first[0] && foot[1] > second[1] + 30.0, "{foot:?}");
        assert!((foot[1] - (b[1] + b[3])).abs() < 1.0, "{foot:?} {b:?}");
        // after the break: the next column to the left, back at the top; at the text's end, that
        // column's foot, one letter down
        let next = caret(3);
        let end = caret(4);
        assert!(next[0] < first[2] && (next[1] - first[1]).abs() < 0.01, "{next:?} {first:?}");
        assert!(end[0] == next[0] && end[1] > next[1] + 30.0 && end[1] < foot[1] - 30.0, "{end:?}");
        // the alignment sets the shorter column at the top, middle or bottom of the tallest
        let aligned = |align| {
            let info = TextInfo { vertical: true, align, ..text("αβ\nγ", 0.0) };
            (crate::text_caret(info.clone(), 3), crate::text_caret(info, 4))
        };
        let (top_start, _) = aligned(TextAlignment::Left);
        let (mid_start, mid_end) = aligned(TextAlignment::Center);
        let (bottom_start, bottom_end) = aligned(TextAlignment::Right);
        let letter = end[1] - next[1];
        assert!((top_start[1] - b[1]).abs() < 0.01, "{top_start:?}");
        assert!((mid_start[1] - (b[1] + (b[3] - letter) / 2.0)).abs() < 1.0, "{mid_start:?} {b:?}");
        assert!((mid_end[1] - (b[1] + (b[3] + letter) / 2.0)).abs() < 1.0, "{mid_end:?} {b:?}");
        assert!((bottom_start[1] - (b[1] + b[3] - letter)).abs() < 1.0, "{bottom_start:?} {b:?}");
        assert!((bottom_end[1] - (b[1] + b[3])).abs() < 1.0, "{bottom_end:?} {b:?}");
        // justified stands at the top, as it lays the columns out
        assert_eq!(aligned(TextAlignment::Justify).0[1], top_start[1]);
        // an empty text, an empty column between breaks, and a break at the end each keep a
        // column of their own for the caret to stand in
        let empty = TextInfo { vertical: true, ..text("", 0.0) };
        let empty_box = crate::text_box(empty.clone());
        let empty_caret = crate::text_caret(empty, 0);
        assert_eq!(empty_caret.len(), 4, "{empty_caret:?}");
        assert!((empty_caret[0] - (empty_box[0] + empty_box[2])).abs() < 0.01, "{empty_caret:?} {empty_box:?}");
        assert!((empty_caret[1] - empty_box[1]).abs() < 0.01, "{empty_caret:?} {empty_box:?}");
        let gapped = TextInfo { vertical: true, ..text("α\n\nβ", 0.0) };
        let (a, gap, bee) = (
            crate::text_caret(gapped.clone(), 0),
            crate::text_caret(gapped.clone(), 2),
            crate::text_caret(gapped.clone(), 3),
        );
        assert!(gap[0] < a[2] && bee[0] < gap[2], "the empty column between: {a:?} {gap:?} {bee:?}");
        let ungapped = crate::text_box(TextInfo { vertical: true, ..text("α\nβ", 0.0) });
        assert!(crate::text_box(gapped)[2] > ungapped[2] + 10.0);
        let trailing = TextInfo { vertical: true, ..text("αβ\n", 0.0) };
        let after_break = crate::text_caret(trailing.clone(), 3);
        assert!(after_break[0] < first[2] && (after_break[1] - b[1]).abs() < 0.01, "{after_break:?}");
        let untrailed = crate::text_box(TextInfo { vertical: true, ..text("αβ", 0.0) });
        assert!(crate::text_box(trailing)[2] > untrailed[2] + 10.0);
        // the tracking spaces the letters down their column, the leading the columns apart, and
        // both follow the size
        let tracked = TextInfo { vertical: true, tracking: 0.5, ..text("αβ\nγ", 0.0) };
        let tracked_down = crate::text_caret(tracked.clone(), 1)[1] - crate::text_caret(tracked, 0)[1];
        assert!((tracked_down - (second[1] - first[1]) - 20.0).abs() < 2.0, "{tracked_down}");
        let leaded = TextInfo { vertical: true, leading: 0.5, ..text("αβ\nγ", 0.0) };
        let leaded_gap = crate::text_caret(leaded.clone(), 0)[2] - crate::text_caret(leaded, 3)[0];
        assert!((leaded_gap - (first[2] - next[0]) - 20.0).abs() < 2.0, "{leaded_gap}");
        let big = TextInfo { vertical: true, size: 80.0, ..text("αβ\nγ", 0.0) };
        let big_first = crate::text_caret(big.clone(), 0);
        let big_second = crate::text_caret(big, 1);
        let big_down = big_second[1] - big_first[1];
        assert!((big_down - 2.0 * (second[1] - first[1])).abs() < 2.0, "{big_first:?} {big_second:?}");
        assert!((big_first[0] - big_first[2] - 2.0 * (first[0] - first[2])).abs() < 2.0, "{big_first:?}");
        // a place inside a letter with its marks stands at that letter's top
        let marked = TextInfo { vertical: true, ..text("e\u{301}x", 0.0) };
        assert_eq!(crate::text_caret(marked.clone(), 1), crate::text_caret(marked.clone(), 0));
        assert!(crate::text_caret(marked, 2)[1] > first[1] + 30.0);
        // chosen across the break: B and C ringed in their own columns, the picture spanning
        // both, with ring showing in each; a break alone chosen rings nothing
        let chosen = crate::draw_chosen_text(info.clone(), 1, 4, 0xFF0076FD).expect("chosen across columns");
        let chosen_right = (chosen.x + chosen.width as i32) as f32;
        assert!(
            (chosen.x as f32) < next[2] && chosen_right > second[2],
            "{}x{} at {}",
            chosen.width,
            chosen.height,
            chosen.x
        );
        let blue_in = |left: bool| {
            chosen
                .rgba
                .chunks(4)
                .enumerate()
                .filter(|(i, px)| {
                    let x = i % chosen.width as usize;
                    px[3] > 200 && px[2] > 200 && px[0] < 60 && (x < chosen.width as usize / 2) == left
                })
                .count()
        };
        assert!(blue_in(true) > 20 && blue_in(false) > 20, "ring in both columns");
        assert!(crate::draw_chosen_text(info.clone(), 2, 3, 0xFF0076FD).is_none());
        assert!(crate::draw_chosen_text(info, 1, 1, 0xFF0076FD).is_none());
        // a tap in a column puts the caret at the boundary nearest it, an empty column's start
        let at = |info: &TextInfo, caret: &[f32]| {
            super::index_at(info, (caret[0] + caret[2]) / 2.0, caret[1])
        };
        let info = TextInfo { vertical: true, ..text("αβ\nγ", 0.0) };
        assert_eq!(at(&info, &second), Some(1));
        assert_eq!(at(&info, &next), Some(3));
        assert_eq!(at(&info, &end), Some(4));
        let gapped = TextInfo { vertical: true, ..text("α\n\nβ", 0.0) };
        assert_eq!(at(&gapped, &gap), Some(2));
        // horizontal text is untouched: three values, x then its line's top and bottom
        let flat = text("αβ\nγ", 0.0);
        let flat_caret = crate::text_caret(flat.clone(), 1);
        assert_eq!(flat_caret.len(), 3, "{flat_caret:?}");
        assert!(flat_caret[2] > flat_caret[1] + 30.0, "{flat_caret:?}");
        assert!(crate::draw_chosen_text(flat, 1, 4, 0xFF0076FD).is_some());
    }

    #[test]
    fn vertical_punctuation_takes_the_fonts_vertical_forms() {
        // a point mark at the cell's left and foot (the horizontal mainland form) moves
        // to the top right; a centred form and a vert form at the right stay where they are
        let shift = super::vertical_point_shift;
        assert!(shift('。', 0.04, 0.35, 0.24).is_some_and(|(dx, dy)| dx > 0.5 && dy > 0.5));
        assert!(shift('，', 0.14, 0.33, 0.24).is_some());
        assert!(shift('！', 0.19, 0.31, 0.75).is_some_and(|(dx, _)| dx > 0.4));
        assert_eq!(shift('。', 0.35, 0.66, 0.53), None);
        assert_eq!(shift('。', 0.65, 0.95, 0.82), None);
        assert_eq!(shift('！', 0.66, 0.79, 0.82), None);
        assert!(super::vertical_turns('「') && super::vertical_turns('—') && super::vertical_turns('…'));
        assert!(!super::vertical_turns('。') && !super::vertical_turns('你'));

        let chiu = crate::add_text_font(
            include_bytes!("../../../android/app/src/main/assets/fonts/ChiuKongCL-Regular.ttf").to_vec(),
        );
        let noto = crate::add_text_font(
            include_bytes!("../../../android/app/src/main/assets/fonts/NotoSansSC-Regular.ttf").to_vec(),
        );
        let family = |names: &[String]| names.first().cloned().unwrap_or_default();
        // the ink of one mark drawn alone, vertical or not: its box's width and height
        let ink = |font: &str, mark: &str, vertical: bool| {
            let info = TextInfo {
                vertical,
                font: font.to_owned(),
                size: 100.0,
                x: 20.0,
                y: 20.0,
                ..text(mark, 0.0)
            };
            let px = crate::draw_text(info, 220, 260);
            let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
            for y in 0..260u32 {
                for x in 0..220u32 {
                    if px[((y * 220 + x) * 4 + 3) as usize] > 40 {
                        x0 = x0.min(x);
                        y0 = y0.min(y);
                        x1 = x1.max(x);
                        y1 = y1.max(y);
                    }
                }
            }
            assert!(x0 <= x1, "{mark} drew nothing in {font}");
            (x1 - x0 + 1, y1 - y0 + 1, x0, y0)
        };
        for font in [family(&chiu), family(&noto)] {
            // the opening quote stands wide and low in its cell, not tall at its right
            let (w, h, _, _) = ink(&font, "「", true);
            assert!(w > h * 2, "「 vertical in {font}: {w}x{h}");
            let (w, h, _, _) = ink(&font, "「", false);
            assert!(h > w, "「 horizontal in {font}: {w}x{h}");
            // the ellipsis runs down the column, the dash stands upright in it
            let (w, h, _, _) = ink(&font, "…", true);
            assert!(h > w * 3, "… vertical in {font}: {w}x{h}");
            let (w, h, _, _) = ink(&font, "—", true);
            assert!(h > w * 4, "— vertical in {font}: {w}x{h}");
            let (w, h, _, _) = ink(&font, "—", false);
            assert!(w > h * 4, "— horizontal in {font}: {w}x{h}");
            // the wave runs down the column too (turned where the font has no vert for it)
            let (w, h, _, _) = ink(&font, "～", true);
            assert!(h > w, "～ vertical in {font}: {w}x{h}");
        }
        // Noto Sans SC's 。 takes its vert form at the cell's top right: right of the
        // cell's middle and above its middle, where the horizontal form is left and low
        let (w, _, x, y) = ink(&family(&noto), "。", true);
        assert!(x > 20 + 45 && y < 20 + 35, "。 vertical in Noto: ink {w} wide at {x},{y}");
        let (_, _, x, y) = ink(&family(&noto), "。", false);
        assert!(x < 20 + 20 && y > 20 + 55, "。 horizontal in Noto at {x},{y}");
        // ChiuKong centres 。 in the cell, vertical as horizontal: it stays centred
        let (w, _, x, _) = ink(&family(&chiu), "。", true);
        let centre = x + w / 2;
        assert!((55..=85).contains(&centre), "。 vertical in ChiuKong centred: ink at {x}..{}", x + w);
        // an English word, a number and English punctuation stand across in the
        // column as a whole, upright and reading left to right (tate-chu-yoko), about
        // a letter's height tall however long they are and squeezed into the
        // column's width; the letters round them stand a cell apiece as before
        assert!(super::vertical_inline("Hello") && super::vertical_inline("2026"));
        assert!(super::vertical_inline("Hello,") && super::vertical_inline(","));
        assert!(!super::vertical_inline("A") && !super::vertical_inline("你好"));
        assert!(!super::vertical_inline("Hello world"), "a space ends the word");
        let word = TextInfo { vertical: true, size: 100.0, ..text("Hello", 0.0) };
        let word_box = crate::text_box(word.clone());
        assert!(word_box[2] < 160.0 && word_box[3] < 160.0, "Hello across its column: {word_box:?}");
        // the caret walks across the word upright, letter by letter
        let carets: Vec<Vec<f32>> = (0..=5).map(|i| crate::text_caret(word.clone(), i)).collect();
        assert!(carets.iter().all(|c| c.len() == 3), "upright in the word: {carets:?}");
        assert!(
            carets.windows(2).all(|pair| pair[1][0] > pair[0][0] && pair[1][1] == pair[0][1]),
            "caret across the word: {carets:?}"
        );
        assert!(carets[5][0] - carets[0][0] <= word_box[2] + 1.0, "squeezed into the column: {carets:?}");
        // drawn, the word's ink runs wider than it is tall, the letters upright
        let ink = |info: TextInfo| {
            let px = crate::draw_text(info, 300, 400);
            let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
            for y in 0..400u32 {
                for x in 0..300u32 {
                    if px[((y * 300 + x) * 4 + 3) as usize] > 40 {
                        x0 = x0.min(x);
                        y0 = y0.min(y);
                        x1 = x1.max(x);
                        y1 = y1.max(y);
                    }
                }
            }
            (x1 - x0 + 1, y1 - y0 + 1)
        };
        let (w, h) = ink(TextInfo { x: 20.0, y: 20.0, ..word.clone() });
        assert!(w > h, "Hello upright across the column: ink {w}x{h}");
        // a number between Chinese: three cells tall, the number across its own, the
        // caret upright in it and across the column at the letters round it
        let mixed = TextInfo { vertical: true, size: 100.0, ..text("中2026年", 0.0) };
        let mixed_box = crate::text_box(mixed.clone());
        assert!(
            mixed_box[3] > word_box[3] * 2.5 && mixed_box[3] < word_box[3] * 3.5,
            "中2026年 three cells: {mixed_box:?} for a cell {word_box:?}"
        );
        assert_eq!(crate::text_caret(mixed.clone(), 0).len(), 4, "across the column at 中");
        let number: Vec<Vec<f32>> = (1..=4).map(|i| crate::text_caret(mixed.clone(), i)).collect();
        assert!(number.iter().all(|c| c.len() == 3), "upright in the number: {number:?}");
        assert!(number.windows(2).all(|pair| pair[1][0] > pair[0][0]), "{number:?}");
        let after = crate::text_caret(mixed.clone(), 5);
        assert_eq!(after.len(), 4, "across the column at 年: {after:?}");
        assert!(after[1] >= number[0][2] - 1.0, "年 below the number: {after:?} {number:?}");
        // a tap in the number puts the caret between its letters, by where across it
        // the tap fell
        let at = super::index_at(&mixed, number[2][0], (number[2][1] + number[2][2]) / 2.0);
        assert_eq!(at, Some(3));
        // chosen, the number rings across its cell and nothing below it
        let chosen = crate::draw_chosen_text(mixed, 1, 5, 0xFF0076FD).expect("the number chosen");
        assert!(chosen.height < 170 && chosen.width < 170, "{}x{}", chosen.width, chosen.height);
    }

    /// Text flowing the way `vertical` says, its stretches running down or across as
    /// `stretches` says (how many characters, running down), covering it all.
    fn stretched(words: &str, vertical: bool, stretches: &[(u32, bool)]) -> TextInfo {
        use procraft_engine::document::TextRun;
        let base = TextInfo { vertical, ..text(words, 0.0) };
        let plain = base.each_run().remove(0);
        let runs: Vec<TextRun> = stretches
            .iter()
            .map(|&(len, down)| TextRun { len, vertical: down, ..plain.clone() })
            .collect();
        TextInfo { runs: runs.iter().map(crate::TextRunInfo::from).collect(), ..base }
    }

    #[test]
    fn a_stretch_set_running_down_stands_as_a_column_in_its_line() {
        inter();
        // AB across, αβ down, CD across: the line is two letters tall, α over β in a
        // column of their own between B and C, and the rest where it was
        let info = stretched("ABαβCD", false, &[(2, false), (2, true), (2, false)]);
        let flat = crate::text_box(text("ABαβCD", 0.0));
        let b = crate::text_box(info.clone());
        assert!(b[3] > flat[3] * 1.7 && b[3] < flat[3] * 2.3, "two cells tall: {b:?} flat {flat:?}");
        assert!(b[2] < flat[2], "the column narrower than the letters across: {b:?} flat {flat:?}");
        let laid = lay_out(&mut fonts(), &info);
        let glyphs: Vec<(f32, f32)> =
            laid.lines.iter().flat_map(|l| l.glyphs.iter().map(move |g| (g.x, l.top))).collect();
        assert_eq!(glyphs.len(), 6, "{glyphs:?}");
        // α and β in one column, β below α; C after the column, back at the line's top
        assert!((glyphs[2].0 - glyphs[3].0).abs() < 2.0 && glyphs[3].1 > glyphs[2].1 + 30.0, "{glyphs:?}");
        assert!(glyphs[4].0 > glyphs[2].0 + 10.0 && (glyphs[4].1 - glyphs[0].1).abs() < 1.0, "{glyphs:?}");
        assert!(glyphs[1].0 < glyphs[2].0 && (glyphs[1].1 - glyphs[0].1).abs() < 1.0, "{glyphs:?}");
        // the caret across the column in the stretch, upright in the letters round it
        assert_eq!(crate::text_caret(info.clone(), 0).len(), 3);
        let alpha = crate::text_caret(info.clone(), 2);
        let beta = crate::text_caret(info.clone(), 3);
        assert_eq!(alpha.len(), 4, "across the column at α: {alpha:?}");
        assert_eq!(beta.len(), 4, "across the column at β: {beta:?}");
        assert!(beta[1] > alpha[1] + 30.0 && alpha[0] == beta[0] && alpha[2] == beta[2], "{alpha:?} {beta:?}");
        let after = crate::text_caret(info.clone(), 4);
        assert_eq!(after.len(), 3, "upright at C: {after:?}");
        assert!(after[0] > alpha[2] && (after[1] - b[1]).abs() < 1.0, "{after:?} {alpha:?} {b:?}");
        // taps land by the segment nearest them, down the column or across the line
        assert_eq!(super::index_at(&info, (beta[0] + beta[2]) / 2.0, beta[1]), Some(3));
        assert_eq!(super::index_at(&info, after[0], (after[1] + after[2]) / 2.0), Some(4));
        // chosen, the column rings in its own stretch and the letters round it in theirs
        assert!(crate::draw_chosen_text(info.clone(), 2, 4, 0xFF0076FD).is_some());
        assert!(crate::draw_chosen_text(info.clone(), 1, 5, 0xFF0076FD).is_some());
        // drawn ink reaches the column's foot, below the line the rest stands on
        let px = crate::draw_text(TextInfo { x: 10.0, y: 10.0, ..info.clone() }, 300, 200);
        let lowest = (0..200u32)
            .rev()
            .find(|&y| (0..300u32).any(|x| px[((y * 300 + x) * 4 + 3) as usize] > 40))
            .unwrap();
        assert!(lowest > 70, "ink down the column to {lowest}");
        // an English word in the stretch stands across its column, squeezed into it
        let word = stretched("AαHelloβB", false, &[(1, false), (7, true), (1, false)]);
        let word_box = crate::text_box(word.clone());
        assert!(word_box[3] > flat[3] * 2.5 && word_box[3] < flat[3] * 3.5, "three cells: {word_box:?}");
        assert_eq!(crate::text_caret(word.clone(), 3).len(), 3, "upright in the word");
        assert_eq!(crate::text_caret(word, 2).len(), 3, "upright at its first letter");
        // wrapped at the box's width, the column stands in its row and the words after
        // it wrap below; an empty line keeps a row of its own for the caret
        let wrapped = TextInfo { width: 90.0, ..stretched("AAAA αβ BBBB", false, &[(5, false), (2, true), (5, false)]) };
        let wrapped_box = crate::text_box(wrapped.clone());
        assert_eq!(wrapped_box[2], 90.0);
        assert!(wrapped_box[3] > flat[3] * 2.5, "wrapped below the column: {wrapped_box:?}");
        assert_eq!(crate::text_caret(wrapped, 12).len(), 3);
        let gapped = stretched("Aα\n\nB", false, &[(1, false), (3, true), (1, false)]);
        let gap_caret = crate::text_caret(gapped.clone(), 3);
        assert_eq!(gap_caret.len(), 3, "the empty line's caret: {gap_caret:?}");
        assert!(gap_caret[1] > b[1] + 30.0, "{gap_caret:?}");
        assert_eq!(super::index_at(&gapped, gap_caret[0], (gap_caret[1] + gap_caret[2]) / 2.0), Some(3));
    }

    #[test]
    fn a_stretch_set_across_stands_across_its_column() {
        inter();
        // αβ down, γδ across, ε down: the column widened by the row across it, γ
        // beside δ at one height between β and ε, the rest as it was
        let info = stretched("αβγδε", true, &[(2, true), (2, false), (1, true)]);
        let down = crate::text_box(TextInfo { vertical: true, ..text("αβγδε", 0.0) });
        let b = crate::text_box(info.clone());
        assert!(b[2] > down[2] * 1.4, "the column widened by the row: {b:?} down {down:?}");
        assert!(b[3] < down[3] * 0.9 && b[3] > down[3] * 0.6, "four cells tall: {b:?} down {down:?}");
        let laid = lay_out(&mut fonts(), &info);
        let glyphs: Vec<(f32, f32)> =
            laid.lines.iter().flat_map(|l| l.glyphs.iter().map(move |g| (g.x, l.top))).collect();
        assert_eq!(glyphs.len(), 5, "{glyphs:?}");
        assert!(glyphs[3].0 > glyphs[2].0 + 10.0 && (glyphs[3].1 - glyphs[2].1).abs() < 1.0, "γ beside δ: {glyphs:?}");
        assert!(glyphs[2].1 > glyphs[1].1 + 30.0 && glyphs[4].1 > glyphs[2].1 + 30.0, "{glyphs:?}");
        // the caret upright in the row, across the column at the letters round it
        assert_eq!(crate::text_caret(info.clone(), 0).len(), 3 + 1, "across the column at α");
        let gamma = crate::text_caret(info.clone(), 2);
        let delta = crate::text_caret(info.clone(), 3);
        assert_eq!(gamma.len(), 3, "upright at γ: {gamma:?}");
        assert_eq!(delta.len(), 3, "upright at δ: {delta:?}");
        assert!(delta[0] > gamma[0] + 10.0 && gamma[1] == delta[1], "{gamma:?} {delta:?}");
        let after = crate::text_caret(info.clone(), 4);
        assert_eq!(after.len(), 4, "across the column at ε: {after:?}");
        assert!(after[1] >= gamma[2] - 1.0, "{after:?} {gamma:?}");
        assert_eq!(super::index_at(&info, gamma[0], (gamma[1] + gamma[2]) / 2.0), Some(2));
        assert_eq!(super::index_at(&info, (after[0] + after[2]) / 2.0, after[1]), Some(4));
        assert!(crate::draw_chosen_text(info.clone(), 2, 4, 0xFF0076FD).is_some());
        assert!(crate::draw_chosen_text(info.clone(), 1, 5, 0xFF0076FD).is_some());
        // a second column to the left, and an empty one between, keep their places
        let two = stretched("αB\n\nγ", true, &[(1, true), (1, false), (2, true), (1, true)]);
        let two_box = crate::text_box(two.clone());
        let one_box = crate::text_box(stretched("αB\nγ", true, &[(1, true), (1, false), (2, true)]));
        assert!(two_box[2] > one_box[2] + 10.0, "the empty column between: {two_box:?} {one_box:?}");
        let gap = crate::text_caret(two.clone(), 3);
        assert_eq!(gap.len(), 4, "across the empty column: {gap:?}");
        let first = crate::text_caret(two.clone(), 0);
        let last = crate::text_caret(two.clone(), 4);
        assert!(gap[0] < first[2] && last[0] < gap[2], "{first:?} {gap:?} {last:?}");
        assert_eq!(super::index_at(&two, (gap[0] + gap[2]) / 2.0, gap[1]), Some(3));
    }

    #[test]
    fn stroke_shadow_and_glow_draw_round_the_letters() {
        inter();
        let base = TextInfo { x: 60.0, y: 60.0, size: 60.0, ..text("H", 0.0) };
        let ink = |info: TextInfo| {
            let px = crate::draw_text(info, 240, 240);
            let mut colours = std::collections::BTreeSet::new();
            let mut bounds = [usize::MAX, usize::MAX, 0usize, 0usize];
            for y in 0..240usize {
                for x in 0..240usize {
                    let p = &px[(y * 240 + x) * 4..(y * 240 + x) * 4 + 4];
                    if p[3] > 40 {
                        colours.insert((p[0] > 100, p[1] > 100, p[2] > 100));
                        bounds = [bounds[0].min(x), bounds[1].min(y), bounds[2].max(x), bounds[3].max(y)];
                    }
                }
            }
            (colours, bounds)
        };
        let (plain_colours, plain) = ink(base.clone());
        assert_eq!(plain_colours.len(), 1, "black only: {plain_colours:?}");
        // a red stroke round black fill: both colours, wider ink
        let mut stroked = base.clone();
        stroked.effects.stroke_width = 6.0;
        stroked.effects.stroke_r = 1.0;
        let (colours, bounds) = ink(stroked);
        assert!(colours.contains(&(true, false, false)) && colours.contains(&(false, false, false)), "{colours:?}");
        assert!(bounds[0] + 3 < plain[0] && bounds[2] > plain[2] + 3, "{bounds:?} vs {plain:?}");
        // a blue shadow offset down-right reaches past the letter there
        let mut shadowed = base.clone();
        shadowed.effects.shadow_opacity = 1.0;
        shadowed.effects.shadow_b = 1.0;
        shadowed.effects.shadow_dx = 20.0;
        shadowed.effects.shadow_dy = 20.0;
        shadowed.effects.shadow_blur = 2.0;
        let (colours, bounds) = ink(shadowed);
        assert!(colours.contains(&(false, false, true)), "{colours:?}");
        assert!(bounds[2] > plain[2] + 10 && bounds[3] > plain[3] + 10, "{bounds:?} vs {plain:?}");
        // a green glow spreads on every side
        let mut glowing = base.clone();
        glowing.effects.glow_opacity = 1.0;
        glowing.effects.glow_g = 1.0;
        glowing.effects.glow_r = 0.0;
        glowing.effects.glow_b = 0.0;
        glowing.effects.glow_radius = 10.0;
        let (colours, bounds) = ink(glowing);
        assert!(colours.iter().any(|c| c.1), "{colours:?}");
        assert!(bounds[0] + 3 < plain[0] && bounds[1] + 3 < plain[1], "{bounds:?} vs {plain:?}");
        // horizontal scale stretches the box
        let mut wide = base.clone();
        wide.effects.scale_x = 2.0;
        let (plain_box, wide_box) = (crate::text_box(base), crate::text_box(wide));
        assert!(wide_box[2] > plain_box[2] * 1.7, "{plain_box:?} {wide_box:?}");
    }

    #[test]
    fn a_variation_selector_picks_the_fonts_variant_glyph() {
        // ChiuKong Gothic CL carries IVS variants in its cmap format 14 (as OTFs with
        // 異體字 do): 邊 followed by U+E0107 is a different glyph from 邊 alone, and
        // shaping must keep the pair together and pick the variant
        crate::add_text_font(
            include_bytes!("../../../android/app/src/main/assets/fonts/ChiuKongCL-Regular.ttf").to_vec(),
        );
        let draw = |words: &str| {
            let info = TextInfo {
                x: 10.0,
                y: 10.0,
                size: 80.0,
                font: "ChiuKong Gothic CL".to_owned(),
                ..text(words, 0.0)
            };
            crate::draw_text(info, 160, 160)
        };
        let plain = draw("\u{908a}");
        let variant = draw("\u{908a}\u{e0107}");
        assert!(plain.iter().any(|&b| b > 0), "the plain letter draws");
        assert_ne!(plain, variant, "the variation selector changes the glyph drawn");
    }

    #[test]
    fn a_psd_font_name_matches_the_bundled_face_it_names() {
        // Photoshop writes the PostScript name, split here as family and
        // style ("ChiuKongGothicCL" + Medium); the bundled face is filed as
        // "ChiuKong Gothic CL" — the same font, and it must be selected
        crate::add_text_font(
            include_bytes!("../../../android/app/src/main/assets/fonts/ChiuKongCL-Regular.ttf").to_vec(),
        );
        crate::add_text_font(include_bytes!("../../../android/app/src/main/assets/fonts/ChiuKongCL-Bold.ttf").to_vec());
        let matched = super::match_imported_font("ChiuKongGothicCL", "Medium").expect("the bundled face matches");
        assert_eq!(matched, ("ChiuKong Gothic CL".to_owned(), "Medium".to_owned()));
        let bold = super::match_imported_font("ChiuKong Gothic CL", "Bold").expect("family and weight match");
        assert_eq!(bold.0, "ChiuKong Gothic CL");
        assert!(super::match_imported_font("AdobeFanHeitiStd", "Bold").is_none(), "a font not here stays unmatched");
        // and the font list offers the bundled face under the matched
        // family, so the style sheet can show the font itself chosen,
        // not only its style
        assert!(
            super::text_typefaces().iter().any(|t| t.family == matched.0 && t.name == matched.0),
            "the matched bundled font is in the font list"
        );
    }

    #[test]
    fn bold_and_italic_stand_where_the_family_has_no_such_face() {
        // the bundled ChiuKong has a bold face of its own: Bold draws in it
        crate::add_text_font(
            include_bytes!("../../../android/app/src/main/assets/fonts/ChiuKongCL-Regular.ttf").to_vec(),
        );
        crate::add_text_font(include_bytes!("../../../android/app/src/main/assets/fonts/ChiuKongCL-Bold.ttf").to_vec());
        // the same regular face under a family of its own, as a user's font imported
        // at one weight only: no bold or italic face stands under it
        let renamed = |bytes: &[u8]| {
            let mut out = bytes.to_vec();
            for (from, to) in [("ChiuKong Gothic CL", "ChiuKong Gothic CX"), ("ChiuKongGothicCL", "ChiuKongGothicCX")] {
                let from: Vec<u8> = from.encode_utf16().flat_map(u16::to_be_bytes).collect();
                let to: Vec<u8> = to.encode_utf16().flat_map(u16::to_be_bytes).collect();
                for at in 0..out.len().saturating_sub(from.len()) {
                    if out[at..at + from.len()] == from[..] {
                        out[at..at + to.len()].copy_from_slice(&to);
                    }
                }
            }
            out
        };
        let regular = include_bytes!("../../../android/app/src/main/assets/fonts/ChiuKongCL-Regular.ttf");
        let bold = include_bytes!("../../../android/app/src/main/assets/fonts/ChiuKongCL-Bold.ttf");
        crate::add_text_font(renamed(regular));
        let ink = |font: &str, style: &str| {
            let info = TextInfo {
                font: font.to_owned(),
                style: style.to_owned(),
                size: 100.0,
                x: 30.0,
                y: 30.0,
                ..text("國", 0.0)
            };
            let px = crate::draw_text(info, 220, 220);
            let (mut total, mut top_x, mut top_n, mut bottom_x, mut bottom_n) = (0u64, 0u64, 0u64, 0u64, 0u64);
            for y in 0..220u64 {
                for x in 0..220u64 {
                    let a = u64::from(px[((y * 220 + x) * 4 + 3) as usize]);
                    total += a;
                    if y < 90 {
                        top_x += x * a;
                        top_n += a;
                    } else if y > 110 {
                        bottom_x += x * a;
                        bottom_n += a;
                    }
                }
            }
            let lean = top_x as f64 / top_n.max(1) as f64 - bottom_x as f64 / bottom_n.max(1) as f64;
            (total, lean)
        };
        let (plain, upright) = ink("ChiuKong Gothic CL", "Regular");
        let (bundled_bold, _) = ink("ChiuKong Gothic CL", "Bold");
        assert!(bundled_bold > plain * 115 / 100, "bundled Bold is bolder: {bundled_bold} for {plain}");
        // one weight only: Bold is made bold, Italic made to slant, neither a button
        // lit over the regular face unchanged
        let (single, single_upright) = ink("ChiuKong Gothic CX", "Regular");
        let (made_bold, _) = ink("ChiuKong Gothic CX", "Bold");
        assert!(made_bold > single * 110 / 100, "made bold: {made_bold} for {single}");
        let (_, leaning) = ink("ChiuKong Gothic CX", "Italic");
        assert!(leaning > single_upright + 4.0, "made to slant: {leaning} for {single_upright}");
        let (bold_italic, bold_leaning) = ink("ChiuKong Gothic CX", "Bold Italic");
        assert!(bold_italic > single * 110 / 100 && bold_leaning > single_upright + 4.0, "{bold_italic} {bold_leaning}");
        // imported at both weights, each its file: asking the regular file for Bold
        // draws in the bold file of the same family, as asking it by name does
        let dir = std::env::temp_dir().join(format!("procraft-bold-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (regular_path, bold_path) = (dir.join("CX-Regular.ttf"), dir.join("CX-Bold.ttf"));
        std::fs::write(&regular_path, renamed(regular)).unwrap();
        std::fs::write(&bold_path, renamed(bold)).unwrap();
        {
            let mut f = fonts();
            super::add_file(&mut f, &regular_path.to_string_lossy());
            super::add_file(&mut f, &bold_path.to_string_lossy());
        }
        let (file_regular, _) = ink(&format!("file:{}", regular_path.to_string_lossy()), "Regular");
        let (file_asked_bold, _) = ink(&format!("file:{}", regular_path.to_string_lossy()), "Bold");
        let (file_bold, _) = ink(&format!("file:{}", bold_path.to_string_lossy()), "Bold");
        assert!(file_asked_bold > file_regular * 115 / 100, "the bold file stands: {file_asked_bold} for {file_regular}");
        assert!(
            file_asked_bold.abs_diff(file_bold) * 20 < file_bold,
            "the same bold face either way: {file_asked_bold} for {file_bold}"
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = upright;
    }

    #[test]
    fn inner_effects_and_overlays_draw_over_the_letters_only() {
        use procraft_engine::fx::{
    LayerFx, blend_colour, contour_curve, contour_curve_aa, distance_from_alpha, pattern_colour, pattern_value,
    spread_alpha_sigma,
};
        inter();
        let info = TextInfo { x: 20.0, y: 60.0, ..text("H", 0.0) };
        let region = procraft_engine::geom::IRect::new(0, 0, 120, 120);
        let plain = super::draw_text_within(&info, None, region);
        let ink = |px: &[u8]| {
            let mut bounds = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
            let mut colours = std::collections::BTreeSet::new();
            for y in 0..120 {
                for x in 0..120 {
                    let at = ((y * 120 + x) * 4) as usize;
                    let p = &px[at..at + 4];
                    if p[3] > 0 {
                        bounds = [bounds[0].min(x), bounds[1].min(y), bounds[2].max(x), bounds[3].max(y)];
                        colours.insert((p[0], p[1], p[2], p[3]));
                    }
                }
            }
            (colours, bounds)
        };
        let (_, plain_bounds) = ink(&plain);
        // a red colour overlay: the ink is red, and no wider than the letters
        let mut fx = LayerFx::default();
        fx.color_overlay.on = true;
        fx.color_overlay.color = [1.0, 0.0, 0.0];
        let (colours, bounds) = ink(&super::draw_text_within(&info, Some(&fx), region));
        assert!(colours.iter().any(|c| c.0 == 255 && c.3 == 255), "{colours:?}");
        assert_eq!(bounds, plain_bounds, "an overlay reaches no further than the fill");
        // a gradient overlay runs from its start colour to its end colour up the letters
        let mut fx = LayerFx::default();
        fx.gradient_overlay.on = true;
        fx.gradient_overlay.color_a = [1.0, 0.0, 0.0];
        fx.gradient_overlay.color_b = [0.0, 0.0, 1.0];
        fx.gradient_overlay.angle = 90.0;
        let px = super::draw_text_within(&info, Some(&fx), region);
        let (colours, _) = ink(&px);
        assert!(colours.iter().any(|c| c.0 > 200 && c.2 < 60), "red at the bottom: {colours:?}");
        assert!(colours.iter().any(|c| c.2 > 200 && c.0 < 60), "blue at the top: {colours:?}");
        // an inner shadow darkens inside the edges; an inner glow and a bevel change the ink too,
        // none of them widening it
        for mut fx in [LayerFx::default(), LayerFx::default(), LayerFx::default()] {
            fx.inner_shadow.on = true;
            fx.inner_shadow.opacity = 1.0;
            fx.inner_shadow.blur = 6.0;
            fx.inner_glow.on = true;
            fx.inner_glow.color = [0.0, 1.0, 0.0];
            fx.bevel.on = true;
            let drawn = super::draw_text_within(&info, Some(&fx), region);
            assert_ne!(drawn, plain);
            assert_eq!(ink(&drawn).1, plain_bounds);
            break;
        }
    }

    /// Two premultiplied pictures alike: their mean difference a channel, and their alphas' totals.
    fn apart(a: &[u8], b: &[u8]) -> (f64, u64, u64) {
        assert_eq!(a.len(), b.len());
        let mean = a.iter().zip(b).map(|(x, y)| f64::from(x.abs_diff(*y))).sum::<f64>() / a.len() as f64;
        let alpha = |p: &[u8]| p.as_chunks::<4>().0.iter().map(|px| u64::from(px[3])).sum::<u64>();
        (mean, alpha(a), alpha(b))
    }

    #[test]
    fn text_carried_by_a_map_draws_where_the_map_takes_it_as_sharp_as_drawn_there() {
        use procraft_engine::geom::{Affine, IRect};
        inter();
        let info = TextInfo { x: 30.0, y: 40.0, ..text("Hi there", 0.0) };
        let whole = IRect::from_size(400, 400);
        // twice as big: drawn as big as that, where the map takes it
        let doubled = super::draw_text_carried(&info, None, Affine::scale(2.0), whole);
        let big = TextInfo { size: 80.0, x: 60.0, y: 80.0, ..info.clone() };
        assert_eq!(doubled, super::draw_text_carried(&big, None, Affine::IDENTITY, whole));
        // the same through the looks back (a shear too small to see): as sharp, its letters the same
        let sheared = super::draw_text_carried(&info, None, Affine { c: 1e-4, ..Affine::scale(2.0) }, whole);
        let (mean, a, b) = apart(&sheared, &doubled);
        println!("sheared: {mean:.3} a channel apart, alpha {a} against {b}");
        assert!(mean < 1.0 && a.abs_diff(b) * 50 < b, "{mean} {a} {b}");
        // a quarter turn about the canvas's corner, moved back on: the letters drawn upright, turned
        let plain = super::draw_text_carried(&info, None, Affine::IDENTITY, whole);
        let turn = Affine { a: 0.0, b: 1.0, c: -1.0, d: 0.0, e: 400.0, f: 0.0 };
        let turned = super::draw_text_carried(&info, None, turn, whole);
        // pixel (x, y) of the upright drawing lands on (399 - y, x)
        let mut upright_turned = vec![0u8; plain.len()];
        for y in 0..400usize {
            for x in 0..400usize {
                let (from, to) = ((y * 400 + x) * 4, (x * 400 + (399 - y)) * 4);
                upright_turned[to..to + 4].copy_from_slice(&plain[from..from + 4]);
            }
        }
        let (mean, a, b) = apart(&turned, &upright_turned);
        println!("turned: {mean:.3} a channel apart, alpha {a} against {b}");
        assert!(mean < 1.0 && a.abs_diff(b) * 50 < b, "{mean} {a} {b}");
        assert!(b > 0, "letters drawn");
        // where it reaches on the canvas holds every letter drawn there
        let reach = super::text_reach_on_canvas(&info, turn);
        for (i, px) in turned.as_chunks::<4>().0.iter().enumerate() {
            let (x, y) = ((i % 400) as i32, (i / 400) as i32);
            assert!(px[3] == 0 || (x >= reach.x0 && x < reach.x1 && y >= reach.y0 && y < reach.y1), "{x} {y}");
        }
        // a map that squashes it flat draws nothing
        let flat = super::draw_text_carried(&info, None, Affine { a: 1.0, b: 1.0, c: 1.0, d: 1.0, e: 0.0, f: 0.0 }, whole);
        assert!(flat.iter().all(|&v| v == 0));
    }
}
