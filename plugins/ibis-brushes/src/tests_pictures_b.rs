//! The blur shapes, bokeh scatters, flat and bristle tips and nets the plugin carries: each digest
//! is mapped, its picture decodes at the size its brushes expect, and it loads as a mask in the slot
//! that names it.

use crate::brush::decode;
use crate::pictures::{Use, built, find, mask};

/// Blur shapes: the 13 drawn by formula, then the 18 bokeh scatters.
const BLURS: &[(&str, usize)] = &[
    ("52ab72191f7dc2a238eaf5ab06e0a46f", 128),
    ("861e2d0b78b37992180d54840c97f5b4", 128),
    ("6aa7a16572ad56c6dcd6c7d7d4cc3342", 128),
    ("daa9b92847f528f68150fdef359b511f", 128),
    ("e119c8767087fb3a02e45e90f3048670", 128),
    ("8bb366c88c4db4fad86affe3901a0f74", 128),
    ("bcbd724d074ebd324c03715314521dbc", 128),
    ("d830abc923f5a62009d7e326f15e591d", 128),
    ("9a65ee365d86ce333b9483d011e33b12", 128),
    ("e5f7fdbc6957c3603b56dc21cd70056e", 128),
    ("bc9261863e3f4d87abd21986e79ce5fb", 128),
    ("14522f5f0582d616fc2c0c8ca9aa940d", 128),
    ("3a628ffd15b948c29112d10561a5aace", 128),
    ("267cc80422db566f13f8c527db07c61f", 256),
    ("0e1205cd3e8e68b5e3c9f9a01dda8327", 256),
    ("66d774da373771f30b8857d3b714b49b", 256),
    ("1e76e228468e3ce08edcdb8eb4495c68", 256),
    ("cd5dd28cdf35a1fcfdac2c7d0cf871ec", 256),
    ("2e9a261b26b989f87aa6ed603dbd6165", 256),
    ("fa1ef13bd9247c8bb8b757d979ac8e31", 256),
    ("88c5bae72980382c96edb96be3f20b8e", 128),
    ("9253b1f861124bcda5aa8ff0031a8be7", 256),
    ("b2b4f30fca944962c531a2fa0538397e", 128),
    ("decaa577b7f949ac9cffa7281df1087a", 256),
    ("f59b19418e0dfc4902a51a8f8b251030", 256),
    ("da56554a0d82b407cc8e1353b9c44673", 256),
    ("baec7fc0c55668ca7c24a2712bbfc7f7", 256),
    ("7bad5f07777155aa8f9f2fbd638c00b1", 256),
    ("db8d94017ca11d0ab2938123870d4486", 256),
    ("0dbf1274d10ac34a5fce222b4e4d8188", 256),
    ("3c5801d201bb72bf5fa34d618098b217", 256),
];

/// Tips: the 16 flat and bristle ones, then the 11 nets.
const TIPS: &[(&str, usize)] = &[
    ("af8002ecf4fbd8e61013415f2b2830e4", 128),
    ("d85bd81f17be9b096652ab3256475169", 128),
    ("a5f18c7a95d9a4362296d1d2c6a80b1d", 128),
    ("0452b9613db4956afd4f13cb8d87f2dd", 128),
    ("ef23d4d156889bcd374594e538b118c1", 128),
    ("0e08caed8ec97ad8c2b77022e224518f", 256),
    ("332a562119d5048c48adab571964a772", 256),
    ("0dda9cc415b1fcd6eb93d978bfd81cc4", 256),
    ("5306c8ac36e1b6fd057a6b62c9a38a75", 256),
    ("d53e3d5cd0ea982bb79c1e4ae30f304e", 256),
    ("a91eda1f36b00adb9e80a01d15c7aa80", 256),
    ("ea6cb8515d87e482e755e86097aa5efb", 256),
    ("1fe9fb89ec8e807c554a2f4968ad333e", 256),
    ("a68ce1f28a79454b52d0bb8aa0f99d87", 256),
    ("2f50aed4cf6b2ac6278111ff10668a4b", 256),
    ("59e486a73d33762164a1bb975332c69b", 256),
    ("7eb0e500ab1eff28baf95d1ff1c06cb4", 256),
    ("781a9356613b62ea47856e62ea20e736", 256),
    ("5d99319ad94fa006b6f5a1c5f58a6c90", 256),
    ("072350dbf15fac8fdf5c269771a4680b", 256),
    ("036f220df53c453956220cf5bf8cb2ab", 256),
    ("8b6abe2c10d47fc7ce61bd45a7ff9335", 256),
    ("fb20d9501363e74e69c0e62919725018", 256),
    ("bb572b14be35fec3914dffc7b02c1342", 256),
    ("21333608bcb71dbb07df97205306d541", 256),
    ("4f90d7af09bbfb50ce00a1f5a0d16dd6", 256),
    ("96f1b7a981354257560157fe304f37f8", 256),
];

fn bytes(hex: &str) -> [u8; 16] {
    let mut d = [0; 16];
    for (i, b) in d.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap();
    }
    d
}

#[test]
fn the_blur_shapes_bokeh_flats_and_nets_are_carried_and_decode() {
    assert_eq!((BLURS.len(), TIPS.len()), (31, 27), "every picture of these groups is listed");
    for (list, slot, used) in [(BLURS, 2, Use::Blur), (TIPS, 0, Use::Tip)] {
        for &(hex, side) in list {
            let d = bytes(hex);
            let b = find(&d, slot).unwrap_or_else(|| panic!("{hex} is mapped"));
            assert_eq!(b.used, used, "{hex} in its slot");
            assert_eq!(built().iter().filter(|b| b.digest == d).count(), 1, "{hex} once");
            let (w, h, rgba) = decode(&b.png).unwrap_or_else(|| panic!("{hex} decodes"));
            assert_eq!((w, h), (side, side), "{hex} at its size");
            assert!(rgba.chunks(4).any(|p| p[0] < 250), "{hex} has ink");
            assert!(mask(&d, slot).is_some(), "{hex} as a mask");
            assert!(find(&d, 1).is_none(), "{hex} is not a texture");
        }
    }
}
