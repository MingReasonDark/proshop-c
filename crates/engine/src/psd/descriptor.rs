//! Photoshop descriptors (the keyed values inside `TySh`, `lfx2` and their kin), read as far
//! as text and layer effects need them: nested descriptors, lists, numbers (unit floats lose
//! their unit; the key says what it counts), enums, flags (as numbers) and raw data.

use super::Reader;

/// How deep descriptors and the engine's data may nest.
pub(super) const DEEPEST: usize = 64;

/// A descriptor: its items by key.
pub(super) struct Desc<'a> {
    pub(super) items: Vec<(&'a [u8], Item<'a>)>,
}

impl<'a> Desc<'a> {
    pub(super) fn get(&self, key: &[u8]) -> Option<&Item<'a>> {
        self.items.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
    }
}

/// A descriptor item's value, as far as text needs one.
pub(super) enum Item<'a> {
    Desc(Desc<'a>),
    Number(f64),
    Enum(&'a [u8]),
    Text(String),
    Data(&'a [u8]),
    List(Vec<Item<'a>>),
    Other,
}

pub(super) fn descriptor<'a>(r: &mut Reader<'a>, depth: usize) -> Option<Desc<'a>> {
    if depth > DEEPEST {
        return None;
    }
    unicode(r)?;
    id(r)?;
    let count = r.u32()?;
    let mut items = Vec::new();
    for _ in 0..count {
        let key = id(r)?;
        let kind = r.take(4)?;
        items.push((key, value(r, kind, depth)?));
    }
    Some(Desc { items })
}

fn value<'a>(r: &mut Reader<'a>, kind: &[u8], depth: usize) -> Option<Item<'a>> {
    if depth > DEEPEST {
        return None;
    }
    Some(match kind {
        b"Objc" | b"GlbO" => Item::Desc(descriptor(r, depth + 1)?),
        b"VlLs" => {
            let mut items = Vec::new();
            for _ in 0..r.u32()? {
                let kind = r.take(4)?;
                items.push(value(r, kind, depth + 1)?);
            }
            Item::List(items)
        }
        b"doub" => Item::Number(r.f64()?),
        b"UntF" => {
            r.take(4)?;
            Item::Number(r.f64()?)
        }
        b"UnFl" => {
            r.take(4)?;
            let n = r.u32()? as usize;
            r.take(n.checked_mul(8)?)?;
            Item::Other
        }
        b"TEXT" => Item::Text(unicode(r)?),
        b"enum" => {
            id(r)?;
            Item::Enum(id(r)?)
        }
        b"long" => Item::Number(f64::from(r.i32()?)),
        b"comp" => {
            r.take(8)?;
            Item::Other
        }
        b"bool" => Item::Number(f64::from(r.u8()?)),
        b"type" | b"GlbC" => {
            unicode(r)?;
            id(r)?;
            Item::Other
        }
        b"alis" | b"tdta" | b"Pth " => {
            let n = r.u32()? as usize;
            Item::Data(r.take(n)?)
        }
        b"obj " => {
            for _ in 0..r.u32()? {
                match r.take(4)? {
                    b"prop" => {
                        unicode(r)?;
                        id(r)?;
                        id(r)?;
                    }
                    b"Enmr" => {
                        unicode(r)?;
                        id(r)?;
                        id(r)?;
                        id(r)?;
                    }
                    b"Clss" => {
                        unicode(r)?;
                        id(r)?;
                    }
                    b"rele" => {
                        unicode(r)?;
                        id(r)?;
                        r.take(4)?;
                    }
                    b"Idnt" | b"indx" => {
                        r.take(4)?;
                    }
                    b"name" => {
                        unicode(r)?;
                        id(r)?;
                        unicode(r)?;
                    }
                    _ => return None,
                }
            }
            Item::Other
        }
        _ => return None,
    })
}

/// A Unicode string: its length in UTF-16 units, then them.
fn unicode(r: &mut Reader<'_>) -> Option<String> {
    let n = r.u32()? as usize;
    let units: Vec<u16> =
        r.take(n.checked_mul(2)?)?.as_chunks::<2>().0.iter().map(|&u| u16::from_be_bytes(u)).collect();
    Some(String::from_utf16_lossy(&units).trim_end_matches('\0').to_owned())
}

/// A key or class: four bytes, or as many as its length says.
fn id<'a>(r: &mut Reader<'a>) -> Option<&'a [u8]> {
    let n = r.u32()? as usize;
    r.take(if n == 0 { 4 } else { n })
}


impl<'a> Desc<'a> {
    /// The number at `key` (a flag counts 1 or 0), if it is one.
    pub(super) fn number(&self, key: &[u8]) -> Option<f64> {
        match self.get(key) {
            Some(Item::Number(v)) => Some(*v),
            _ => None,
        }
    }

    /// The flag at `key`, if it is one.
    pub(super) fn flag(&self, key: &[u8]) -> Option<bool> {
        self.number(key).map(|v| v != 0.0)
    }

    /// The descriptor at `key`, if it is one.
    pub(super) fn desc(&self, key: &[u8]) -> Option<&Desc<'a>> {
        match self.get(key) {
            Some(Item::Desc(d)) => Some(d),
            _ => None,
        }
    }

    /// The enum value at `key` (its four-byte name, or longer), if it is one.
    pub(super) fn enum_value(&self, key: &[u8]) -> Option<&'a [u8]> {
        match self.get(key) {
            Some(Item::Enum(v)) => Some(v),
            _ => None,
        }
    }

    /// The text at `key`, if it is one.
    pub(super) fn text(&self, key: &[u8]) -> Option<&str> {
        match self.get(key) {
            Some(Item::Text(v)) => Some(v),
            _ => None,
        }
    }

    /// The list at `key`, if it is one.
    pub(super) fn list(&self, key: &[u8]) -> Option<&[Item<'a>]> {
        match self.get(key) {
            Some(Item::List(items)) => Some(items),
            _ => None,
        }
    }

    /// The colour at `key`: an RGB object (its channels 0..255) as 0..1; another colour space
    /// (grey, CMYK, Lab, HSB, known by its keys) comes in as black rather than failing the lot.
    pub(super) fn color(&self, key: &[u8]) -> Option<[f32; 3]> {
        let c = self.desc(key)?;
        let channel = |k: &[u8]| c.number(k).map(|v| (v / 255.0).clamp(0.0, 1.0) as f32);
        Some([
            channel(b"Rd  ").unwrap_or(0.0),
            channel(b"Grn ").unwrap_or(0.0),
            channel(b"Bl  ").unwrap_or(0.0),
        ])
    }
}

