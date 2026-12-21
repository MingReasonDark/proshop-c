//! The colour patterns carried: chains, braids and ropes, objects, plants, sparkles and stitched
//! rings, each a tip in its own colours with red standing for the brush's colour.

use super::*;

fn bytes(hex: &str) -> [u8; 16] {
    let mut d = [0u8; 16];
    for (i, b) in d.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    d
}

/// One of each group, the two named by shared brushes first (the three-strand braid outline and
/// the glowing heart).
const SOME: [&str; 8] = [
    "6d5cc780abec18c9b65d90cd0de5f513",
    "0e48fff3c12a780042da19c42878e781",
    "3e1ee44444c4ad27f07f7340c17ebaef",
    "4f593cc2b0dc734568de3d864802d664",
    "84d6147e3677425d2052fbb57bad27ad",
    "e1b8d6aa632b2e82396d0c9b13b2fa05",
    "f3d0b5f0a84bdf83f9306cebad523524",
    "79271c4690e87d6544c7f7c93e6598c7",
];

/// Each is found in the pattern slot as a colour tip (never as a texture or blur shape), is drawn
/// at 256 × 256 in red tones (red at least as strong as green and blue where it covers, the rainbow and prism
/// aside) and gives
/// a mask; all 70 colour pictures are carried (68 patterns, the rainbow and the prism).
#[test]
fn the_colour_patterns_are_carried_as_colour_tips_in_red() {
    for hex in SOME {
        let d = bytes(hex);
        let b = find(&d, 0).unwrap_or_else(|| panic!("{hex} carried"));
        assert_eq!(b.used, Use::ColourTip, "{hex} in its own colours");
        assert!(find(&d, 1).is_none() && find(&d, 2).is_none(), "{hex} only as a pattern");
        assert!(mask(&d, 0).is_some(), "{hex} as a mask");
    }
    let colour: Vec<_> = built().iter().filter(|b| b.used == Use::ColourTip).collect();
    assert_eq!(colour.len(), 70, "every colour picture a brush can name");
    // the rainbow and the prism keep their own colours
    let own = [bytes("c87f530aa3bc60ad2fc2c24437608b10"), bytes("9c031d6aa002bc5f2ac77f0b5f2fc09e")];
    for b in colour.into_iter().filter(|b| !own.contains(&b.digest)) {
        let (w, h, rgba) = crate::brush::decode(&b.png).unwrap();
        assert_eq!((w, h), (256, 256));
        let mut sum = [0u64; 3];
        for px in rgba.chunks(4) {
            for (s, &c) in sum.iter_mut().zip(px) {
                *s += c as u64 * px[3] as u64;
            }
        }
        assert!(sum[0] > 0 && sum[0] >= sum[1] && sum[0] >= sum[2], "red tones: {sum:?}");
    }
}
