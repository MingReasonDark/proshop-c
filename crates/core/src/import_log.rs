//! The log's line for a file an import refused or couldn't read: where it came from, its name and
//! size, what its first bytes say it is, what was tried and why it didn't come in. A person's
//! "the file wasn't taken" can then be told apart in the log they send.

// i18n: literal file (its words go only to the log)

/// The kind of file `head` (a file's first bytes, 32 are enough) starts as, in plain words.
pub fn sniffed_kind(head: &[u8]) -> String {
    let starts = |magic: &[u8]| head.starts_with(magic);
    let at = |from: usize, magic: &[u8]| head.get(from..from + magic.len()) == Some(magic);
    let kind = if head.is_empty() {
        "nothing (an empty file)"
    } else if starts(b"\x89PNG\r\n\x1a\n") {
        "a PNG picture"
    } else if starts(b"\xff\xd8\xff") {
        "a JPEG picture"
    } else if starts(b"GIF87a") || starts(b"GIF89a") {
        "a GIF picture"
    } else if starts(b"RIFF") && at(8, b"WEBP") {
        "a WebP picture"
    } else if at(4, b"ftyp") && [&b"heic"[..], b"heix", b"mif1", b"msf1", b"heis"].iter().any(|m| at(8, m)) {
        "a HEIF picture"
    } else if at(4, b"ftyp") && at(8, b"avif") {
        "an AVIF picture"
    } else if at(4, b"ftyp") {
        "an MP4 or QuickTime file"
    } else if starts(b"II*\0") || starts(b"MM\0*") {
        "a TIFF picture"
    } else if starts(b"BM") {
        "a BMP picture"
    } else if starts(b"8BPS") {
        "a PSD file"
    } else if starts(b"%PDF") {
        "a PDF"
    } else if starts(b"PK\x03\x04") || starts(b"PK\x05\x06") {
        "a zip"
    } else if starts(b"ASEF") {
        "an ASE palette"
    } else if starts(b"SQLite format 3\0") {
        "an SQLite database"
    } else if starts(b"\x1f\x8b") {
        "a gzip file"
    } else if starts(b"7z\xbc\xaf\x27\x1c") {
        "a 7-Zip archive"
    } else if starts(b"Rar!") {
        "a RAR archive"
    } else if at(20, b"GIMP") {
        "a GIMP brush"
    } else if starts(b"\0asm") {
        "a WebAssembly module"
    } else if head.iter().all(|&b| b == b'\t' || b == b'\n' || b == b'\r' || (0x20..0x7f).contains(&b)) {
        let text = String::from_utf8_lossy(head);
        let text = text.trim_start();
        if text.starts_with("<?xml") || text.starts_with("<svg") {
            "XML or SVG text"
        } else if text.starts_with('{') || text.starts_with('[') {
            "JSON text"
        } else {
            "plain text"
        }
    } else {
        let bytes: Vec<String> = head.iter().take(8).map(|b| format!("{b:02x}")).collect();
        return format!("not a kind known here (starting {})", bytes.join(" "));
    };
    kind.to_owned()
}

/// A size in bytes as the log says it.
fn size_words(size: u64) -> String {
    match size {
        0..1024 => format!("{size} bytes"),
        1024..1_048_576 => format!("{:.1} KB", size as f64 / 1024.0),
        _ => format!("{:.1} MB", size as f64 / 1_048_576.0),
    }
}

/// The ending of `name` (lower case, without its dot), if it has one.
fn ending(name: &str) -> Option<String> {
    let (stem, end) = name.rsplit_once('.')?;
    (!stem.is_empty() && !end.is_empty()).then(|| end.to_ascii_lowercase())
}

/// The log's one line for a file an import refused: `from` where it came from ("the brush
/// library's Import", "another app's share"…), its `name` and `size` (when known), `head` its
/// first bytes, `tried` what read it in turn, `why` it didn't come in. `plugin_endings`, when
/// plugins' brush engines could read the file, are the endings of the files plugins switched off
/// take: the line then says whether a switched-off plugin takes this kind (never which one).
#[uniffi::export]
pub fn import_refused_line(
    from: String,
    name: Option<String>,
    size: Option<u64>,
    head: Vec<u8>,
    tried: Vec<String>,
    why: String,
    plugin_endings: Option<Vec<String>>,
) -> String {
    let named = name.as_deref().map_or_else(|| "a file without a name".to_owned(), |n| format!("\"{n}\""));
    let size = size.map_or_else(|| "size unknown".to_owned(), size_words);
    let tried = if tried.is_empty() { "nothing".to_owned() } else { tried.join(", ") };
    let mut line = format!(
        "import refused, from {from}: {named} ({size}), its first bytes {}; tried {tried}; {why}",
        sniffed_kind(&head)
    );
    if let Some(endings) = plugin_endings {
        let off_takes = name
            .as_deref()
            .and_then(ending)
            .filter(|e| endings.iter().any(|o| o.trim_start_matches(['*', '.']).eq_ignore_ascii_case(e)));
        match off_takes {
            Some(e) => line.push_str(&format!("; a plugin that is switched off takes .{e} files")),
            None => line.push_str("; no switched-on plugin takes this kind"),
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    fn brush_line(name: &str, head: &[u8], endings: &[&str]) -> String {
        import_refused_line(
            "the brush library's Import (picker)".into(),
            Some(name.into()),
            Some(48_213),
            head.to_vec(),
            vec!["brush files of ours".into(), "other apps' brush files".into(), "plugins' brush engines".into()],
            "no brushes in it".into(),
            Some(endings.iter().map(|e| (*e).to_owned()).collect()),
        )
    }

    #[test]
    fn a_refused_png_brush_import_says_what_it_was_and_that_a_switched_off_plugin_takes_it() {
        let line = brush_line("QR brush.png", PNG, &["png", ".jpg"]);
        assert_eq!(
            line,
            "import refused, from the brush library's Import (picker): \"QR brush.png\" (47.1 KB), its first \
             bytes a PNG picture; tried brush files of ours, other apps' brush files, plugins' brush engines; \
             no brushes in it; a plugin that is switched off takes .png files"
        );
        // with no plugin switched off that takes it
        let line = brush_line("QR brush.PNG", PNG, &["kpp"]);
        assert!(line.ends_with("no brushes in it; no switched-on plugin takes this kind"), "{line}");
        // must fail: a line that hid the kind or the reason would not do
        assert!(!line.contains("not a kind known here"), "{line}");
    }

    #[test]
    fn a_refused_unknown_file_says_its_first_bytes() {
        let line = import_refused_line(
            "another app's Open with".into(),
            None,
            None,
            vec![0xde, 0xad, 0xbe, 0xef, 0x01, 0x02, 0x03, 0x04, 0x05],
            Vec::new(),
            "not a kind of file the gallery imports".into(),
            None,
        );
        assert_eq!(
            line,
            "import refused, from another app's Open with: a file without a name (size unknown), its first \
             bytes not a kind known here (starting de ad be ef 01 02 03 04); tried nothing; not a kind of file \
             the gallery imports"
        );
        // must fail: a PNG is never told as unknown, nor an unknown file as a PNG
        assert_ne!(sniffed_kind(PNG), sniffed_kind(&[0xde, 0xad]));
        assert!(!line.contains("plugin"), "{line}");
    }

    #[test]
    fn kinds_are_told_by_their_first_bytes() {
        assert_eq!(sniffed_kind(b""), "nothing (an empty file)");
        assert_eq!(sniffed_kind(b"\xff\xd8\xff\xe0"), "a JPEG picture");
        assert_eq!(sniffed_kind(b"RIFF\0\0\0\0WEBPVP8 "), "a WebP picture");
        assert_eq!(sniffed_kind(b"\0\0\0\x18ftypheic"), "a HEIF picture");
        assert_eq!(sniffed_kind(b"PK\x03\x04"), "a zip");
        assert_eq!(sniffed_kind(b"8BPS\0\x01"), "a PSD file");
        assert_eq!(sniffed_kind(b"ASEF\0\x01"), "an ASE palette");
        assert_eq!(sniffed_kind(b"  {\"a\": 1}"), "JSON text");
        assert_eq!(sniffed_kind(b"\0\0\0\x1c\0\0\0\x02\0\0\0\x01\0\0\0\x01\0\0\0\x01GIMP"), "a GIMP brush");
        assert_eq!(size_words(512), "512 bytes");
        assert_eq!(size_words(3 * 1_048_576), "3.0 MB");
        assert_eq!(ending("a.b.PNG").as_deref(), Some("png"));
        assert_eq!(ending(".hidden"), None);
    }
}
