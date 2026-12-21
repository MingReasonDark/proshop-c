//! The stamp pictures (geometric and detailed groups): each row of the map is carried, found as
//! a tip by its digest, and draws a real shape on a 256 × 256 picture.

use super::*;
use crate::brush::digest;

const MAP: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/pictures/map.tsv"));

fn bytes_of(hex: &str) -> [u8; 16] {
    let mut d = [0; 16];
    for (i, b) in d.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap();
    }
    d
}

/// The rows of the map in the stamp groups, (digest, file, group).
fn stamp_rows() -> Vec<(&'static str, &'static str, &'static str)> {
    MAP.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f[0], f[1], f[3])
        })
        .filter(|(_, _, g)| g.starts_with("stamp-"))
        .collect()
}

#[test]
fn the_stamps_are_carried_and_found_by_their_digests() {
    let rows = stamp_rows();
    let geometric = rows.iter().filter(|r| r.2 == "stamp-geometric").count();
    let detailed = rows.iter().filter(|r| r.2 == "stamp-detailed").count();
    println!("{geometric} geometric and {detailed} detailed stamps carried");
    assert_eq!(geometric, 26, "every geometric stamp is drawn");
    assert!(detailed >= 17, "the detailed stamps drawn so far: {detailed}");
    for (hex, file, _) in rows {
        let d = bytes_of(hex);
        let b = find(&d, 0).unwrap_or_else(|| panic!("{file} found as a tip"));
        assert_eq!(b.used, Use::Tip, "{file} is a one-tone tip");
        assert!(find(&d, 1).is_none() && find(&d, 2).is_none(), "{file} only as a tip");
        let (w, h, rgba) = decode(&b.png).unwrap();
        assert_eq!((w, h), (256, 256), "{file} at the standard size");
        // a drawn shape: some ink, some paper, not the picture its digest names (ours differs)
        let ink = rgba.as_chunks::<4>().0.iter().filter(|p| p[0] < 128).count();
        let all = w * h;
        assert!(ink > all / 200 && ink < all * 9 / 10, "{file}: {ink} of {all} pixels inked");
        assert_ne!(digest(&rgba, false), d, "{file} is our own drawing");
        assert!(mask(&d, 0).is_some(), "{file} as a mask");
    }
    // the stamp a shared brush names (a diamond sparkle) is among them
    assert!(find(&bytes_of("29d79c1818bbba066f09cbee241b438f"), 0).is_some());
}
