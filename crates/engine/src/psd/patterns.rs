//! A PSD's patterns block (`Patt`/`Pat2`/`Pat3`): the pattern pictures its layer effects
//! tile, read whole so an effect naming one by id comes in with its picture, not only the
//! nearest built-in likeness by name.
//!
//! Each pattern is its name, the unique id effects name it by, and its picture as a
//! virtual-memory array: a plane a channel (the colours, then a user mask, then the sheet
//! transparency, which is its alpha), each plane raw, PackBits, or zlib (with prediction
//! or not) as its compression byte says. Bitmap, grey, indexed, RGB, CMYK, duotone (as
//! its grey) and Lab patterns are read; a multichannel pattern comes in as its first
//! channel's grey, its other channels (spot inks and the like) left out, and a pattern's
//! user mask is left out (its sheet transparency is the alpha). A pattern too big for an
//! effect's tile is halved to fit. One that doesn't read is left out whole: the effect
//! that named it keeps its procedural pattern by name, and the file still opens.

use super::{Reader, lab_to_srgb, premultiply, row_bytes, samples_to8, undo_prediction};
use crate::document::{MOST_FX_PATTERN_PIXELS, MOST_FX_PATTERN_SIDE};

/// A pattern picture from a PSD: the id its effects name it by, its name, and its
/// premultiplied RGBA8 pixels.
pub(super) struct PsdPattern {
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// The most patterns read from one block, and the most pixels held of them together: a
/// patterns block can carry a whole library, and only the ones effects use are kept.
const MOST_PATTERNS: usize = 256;
const MOST_PATTERN_PIXELS: u64 = 64_000_000;

/// Every pattern in a `Patt`/`Pat2`/`Pat3` block's data that reads.
pub(super) fn patterns(data: &[u8]) -> Vec<PsdPattern> {
    let mut out = Vec::new();
    let mut held = 0u64;
    let mut r = Reader::new(data);
    while out.len() < MOST_PATTERNS {
        let Some(len) = r.u32() else { break };
        if len == 0 {
            break;
        }
        // one pattern, bounded by its length: one that doesn't read is passed over whole
        let take = (len as usize).min(data.len().saturating_sub(r.at));
        let Some(bytes) = r.take(take) else { break };
        if let Some(pattern) = pattern(bytes) {
            held += u64::from(pattern.width) * u64::from(pattern.height);
            if held > MOST_PATTERN_PIXELS {
                break;
            }
            out.push(pattern);
        }
        if take < len as usize {
            break;
        }
    }
    out
}

/// One pattern: version, colour mode, its size (height, then width), its name, the unique
/// id effects name it by, an indexed pattern's colour table, then its picture.
fn pattern(data: &[u8]) -> Option<PsdPattern> {
    let mut r = Reader::new(data);
    let _version = r.u32()?;
    let mode = r.u32()?;
    let height = u32::from(r.u16()?);
    let width = u32::from(r.u16()?);
    if width == 0 || height == 0 {
        return None;
    }
    let units = (r.u32()? as usize).min(512);
    let name: Vec<u16> = (0..units).map_while(|_| r.u16()).collect();
    let name = String::from_utf16_lossy(&name).trim_end_matches('\0').trim().to_owned();
    let id_len = usize::from(r.u8()?);
    let id = String::from_utf8_lossy(r.take(id_len)?).trim().to_owned();
    // an indexed pattern's colours, red-green-blue a colour in turn (as the patterns
    // block keeps them, unlike a document's table of reds, then greens, then blues)
    let table: Option<[[u8; 3]; 256]> = if mode == 2 {
        let bytes = r.take(768)?;
        let mut table = [[0u8; 3]; 256];
        for (i, c) in table.iter_mut().enumerate() {
            *c = [bytes[i * 3], bytes[i * 3 + 1], bytes[i * 3 + 2]];
        }
        Some(table)
    } else {
        None
    };
    let colours = match mode {
        0 | 1 | 2 | 7 | 8 => 1,
        3 | 9 => 3,
        4 => 4,
        _ => return None,
    };
    let planes = picture(&mut r, width, height, colours)?;
    let (colour_planes, alpha) = planes.split_at(colours);
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    for (i, px) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let s = |c: usize| colour_planes.get(c).and_then(|p| p.as_ref()).and_then(|p| p.get(i)).copied().unwrap_or(0);
        let rgb = match mode {
            2 => table.as_ref().and_then(|t| t.get(usize::from(s(0)))).copied().unwrap_or([0; 3]),
            3 => [s(0), s(1), s(2)],
            // CMYK's samples kept inverted, as a document's are
            4 => {
                let k = u16::from(s(3));
                [0, 1, 2].map(|c| ((u16::from(s(c)) * k + 127) / 255) as u8)
            }
            9 => lab_to_srgb(s(0), s(1), s(2)),
            _ => [s(0); 3],
        };
        let a = alpha.first().and_then(|p| p.as_ref()).and_then(|p| p.get(i)).copied().unwrap_or(255);
        *px = premultiply([rgb[0], rgb[1], rgb[2], a]);
    }
    let (width, height, pixels) = halved_to_fit(width, height, pixels);
    Some(PsdPattern { id, name, width, height, pixels })
}

/// A pattern's picture (the virtual-memory array): the colour planes, then its alpha (the
/// sheet transparency, the last plane), each the pattern's size in 8 bits, none where a
/// plane wasn't written. The user mask between them is passed over.
fn picture(
    r: &mut Reader<'_>,
    width: u32,
    height: u32,
    colours: usize,
) -> Option<Vec<Option<Vec<u8>>>> {
    let _version = r.u32()?;
    let len = r.u32()? as usize;
    let data = r.take(len.min(r.bytes.len().saturating_sub(r.at)))?;
    // a plane's length is read two ways by writers (the plane's whole record, or its data
    // alone): the first that reads whole stands
    planes(data, width, height, colours, true)
        .or_else(|| planes(data, width, height, colours, false))
}

/// The planes of a virtual-memory array: its rectangle, its channel count, then a plane a
/// channel and the two masks after them. `whole` is how a written plane's length is
/// taken: its record whole (Photoshop's way, its data 23 bytes less), or its data alone.
fn planes(
    data: &[u8],
    width: u32,
    height: u32,
    colours: usize,
    whole: bool,
) -> Option<Vec<Option<Vec<u8>>>> {
    let mut r = Reader::new(data);
    let _rect = (r.i32()?, r.i32()?, r.i32()?, r.i32()?);
    let channels = r.u32()? as usize;
    if channels == 0 || channels > 64 {
        return None;
    }
    let mut out: Vec<Option<Vec<u8>>> = Vec::new();
    for slot in 0..channels + 2 {
        // the colours, and the sheet transparency last; the rest passed over
        let wanted = slot < colours || slot == channels + 1;
        let written = r.u32()?;
        if written == 0 {
            if wanted {
                out.push(None);
            }
            continue;
        }
        if written != 1 {
            return None;
        }
        let len = r.u32()? as usize;
        let data_len = if whole { len.checked_sub(23)? } else { len };
        let record = if whole { len } else { len.checked_add(23)? };
        let bytes = r.take(record.min(data.len().saturating_sub(r.at)))?;
        if bytes.len() < record {
            return None;
        }
        if !wanted {
            continue;
        }
        let mut p = Reader::new(bytes);
        let depth_first = p.u32()?;
        let (top, left, bottom, right) = (p.i32()?, p.i32()?, p.i32()?, p.i32()?);
        let depth = u32::from(p.u16()?);
        let depth = if depth == 0 { depth_first } else { depth };
        let compression = p.u8()?;
        let plane_data = p.take(data_len.min(bytes.len().saturating_sub(p.at)))?;
        out.push(plane(plane_data, compression, depth, (top, left, bottom, right), width, height));
    }
    // the colours whole, or no picture (a missing alpha is opaque)
    if out.len() != colours + 1 || out[..colours].iter().any(|p| p.is_none()) {
        return None;
    }
    Some(out)
}

/// One plane as the pattern's size in 8 bits: its own rectangle's samples unpacked and
/// laid where the rectangle puts them (clear elsewhere); none if it doesn't unpack.
fn plane(
    data: &[u8],
    compression: u8,
    depth: u32,
    rect: (i32, i32, i32, i32),
    width: u32,
    height: u32,
) -> Option<Vec<u8>> {
    let (top, left, bottom, right) = rect;
    let (w, h) = (right.checked_sub(left)?, bottom.checked_sub(top)?);
    if w <= 0 || h <= 0 || w > 65536 || h > 65536 {
        return None;
    }
    let (w, h) = (w as usize, h as usize);
    let sample = match depth {
        1 => 0,
        8 => 1,
        16 => 2,
        32 => 4,
        _ => return None,
    };
    let row = row_bytes(w, sample)?;
    let raw = unpacked(data, compression, row, h, sample)?;
    let mut own = vec![0u8; w * h];
    for y in 0..h {
        if let Some(line) = raw.get(y * row..(y + 1) * row) {
            samples_to8(line, 0, sample, true, &mut own[y * w..(y + 1) * w]);
        }
    }
    // laid into the pattern's size at its rectangle's place
    let mut out = vec![0u8; width as usize * height as usize];
    for y in 0..h {
        let dy = top as i64 + y as i64;
        if dy < 0 || dy >= i64::from(height) {
            continue;
        }
        for x in 0..w {
            let dx = left as i64 + x as i64;
            if dx < 0 || dx >= i64::from(width) {
                continue;
            }
            out[dy as usize * width as usize + dx as usize] = own[y * w + x];
        }
    }
    Some(out)
}

/// A plane's data unpacked to `h` rows of `row` bytes: raw, PackBits, or zlib (with
/// prediction or not), as its compression byte says — and where the byte and the data
/// disagree (writers differ: a `Patt` plane's 1 is zip in the specification and
/// PackBits in some files), the other reading is tried before giving up.
fn unpacked(data: &[u8], compression: u8, row: usize, h: usize, sample: usize) -> Option<Vec<u8>> {
    let want = row.checked_mul(h)?;
    let raw = |data: &[u8]| (data.len() >= want).then(|| data[..want].to_vec());
    let packbits = |data: &[u8]| {
        let mut out = Vec::with_capacity(want);
        let mut at = 0;
        for _ in 0..h {
            let (line, used) = packbits_row(data.get(at..)?, row)?;
            out.extend_from_slice(&line);
            at += used;
        }
        Some(out)
    };
    let zip = |data: &[u8], prediction: bool| {
        let mut out =
            miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(data, want).ok()?;
        if out.len() < want {
            return None;
        }
        out.truncate(want);
        if prediction {
            undo_prediction(&mut out, row, sample.max(1));
        }
        Some(out)
    };
    match compression {
        0 => raw(data).or_else(|| packbits(data)),
        1 => zip(data, false).or_else(|| packbits(data)),
        2 => zip(data, false),
        3 => zip(data, true),
        _ => None,
    }
}

/// One PackBits row of `row` bytes, and how many packed bytes it took.
fn packbits_row(packed: &[u8], row: usize) -> Option<(Vec<u8>, usize)> {
    let mut out = Vec::with_capacity(row);
    let mut i = 0;
    while out.len() < row {
        let n = *packed.get(i)? as i8;
        i += 1;
        if n >= 0 {
            let take = usize::from(n.unsigned_abs()) + 1;
            let bytes = packed.get(i..i + take)?;
            out.extend_from_slice(bytes);
            i += take;
        } else if n != -128 {
            let v = *packed.get(i)?;
            i += 1;
            out.extend(std::iter::repeat_n(v, usize::from((-n).unsigned_abs()) + 1));
        }
    }
    out.truncate(row);
    Some((out, i))
}

/// A pattern picture halved (averaged, premultiplied) until it is a tile's size.
fn halved_to_fit(mut width: u32, mut height: u32, mut pixels: Vec<u8>) -> (u32, u32, Vec<u8>) {
    while width > MOST_FX_PATTERN_SIDE
        || height > MOST_FX_PATTERN_SIDE
        || u64::from(width) * u64::from(height) > MOST_FX_PATTERN_PIXELS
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
                                sum[k] += u32::from(pixels[i + k]);
                            }
                            count += 1;
                        }
                    }
                }
                let i = (y as usize * w as usize + x as usize) * 4;
                for k in 0..4 {
                    small[i + k] = ((sum[k] + count / 2) / count.max(1)) as u8;
                }
            }
        }
        (width, height, pixels) = (w, h, small);
    }
    (width, height, pixels)
}
