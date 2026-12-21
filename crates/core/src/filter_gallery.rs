//! The filter gallery's preview pictures (interface 25): a gallery filter run on the
//! CPU over a downsampled copy of the current layer, small enough that only the items
//! on screen are ever made, and cached by the app while the gallery is open. These are
//! previews, at each filter's starting values; the filter itself runs on the GPU
//! (`pixel` in the plugin's WGSL) over the whole canvas when it is opened. A filter
//! this doesn't know (another plugin's gallery) previews as the layer itself.

use crate::CanvasSession;

/// One premultiplied pixel, 0..1.
type Px = [f32; 4];

fn clamp_px(p: Px) -> Px {
    p.map(|v| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 })
}

struct Img {
    w: usize,
    h: usize,
    px: Vec<Px>,
}

impl Img {
    fn at(&self, x: i32, y: i32) -> Px {
        if self.w == 0 || self.h == 0 {
            return [0.0; 4];
        }
        let x = x.clamp(0, self.w as i32 - 1) as usize;
        let y = y.clamp(0, self.h as i32 - 1) as usize;
        self.px[y * self.w + x]
    }

    fn sample(&self, x: f32, y: f32) -> Px {
        self.at(x.round() as i32, y.round() as i32)
    }

    fn map(&self, mut f: impl FnMut(&Img, i32, i32, Px) -> Px) -> Img {
        let mut px = Vec::with_capacity(self.px.len());
        for y in 0..self.h as i32 {
            for x in 0..self.w as i32 {
                px.push(clamp_px(f(self, x, y, self.at(x, y))));
            }
        }
        Img { w: self.w, h: self.h, px }
    }

    /// A box blur of `radius`, premultiplied throughout so transparent edges stay clean.
    fn blur(&self, radius: i32) -> Img {
        self.map(|img, x, y, _| {
            let mut sum = [0.0; 4];
            let mut n = 0.0;
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    let p = img.at(x + dx, y + dy);
                    for c in 0..4 {
                        sum[c] += p[c];
                    }
                    n += 1.0;
                }
            }
            sum.map(|v| v / n)
        })
    }
}

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x1656_67b1);
    h ^= h >> 16;
    h as f32 / u32::MAX as f32
}

/// Smooth value noise at (x, y), cells `cell` pixels across.
fn noise(x: f32, y: f32, cell: f32, seed: u32) -> f32 {
    let (gx, gy) = (x / cell, y / cell);
    let (x0, y0) = (gx.floor() as i32, gy.floor() as i32);
    let (fx, fy) = (gx - x0 as f32, gy - y0 as f32);
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let (sx, sy) = (smooth(fx), smooth(fy));
    let top = hash(x0, y0, seed) * (1.0 - sx) + hash(x0 + 1, y0, seed) * sx;
    let bottom = hash(x0, y0 + 1, seed) * (1.0 - sx) + hash(x0 + 1, y0 + 1, seed) * sx;
    top * (1.0 - sy) + bottom * sy
}

fn fbm(x: f32, y: f32, seed: u32) -> f32 {
    0.55 * noise(x, y, 28.0, seed) + 0.3 * noise(x, y, 13.0, seed + 7) + 0.15 * noise(x, y, 6.0, seed + 13)
}

fn luma(p: Px) -> f32 {
    0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]
}

/// Straight colour of a premultiplied pixel (black where transparent).
fn straight(p: Px) -> [f32; 3] {
    if p[3] <= 1e-6 { [0.0; 3] } else { [p[0] / p[3], p[1] / p[3], p[2] / p[3]] }
}

fn premultiply(rgb: [f32; 3], a: f32) -> Px {
    [rgb[0] * a, rgb[1] * a, rgb[2] * a, a]
}

/// The preview of gallery filter `key` (the part after the plugin id) over premultiplied
/// RGBA `rgba` of `width` × `height`, at the filter's starting values. The same size
/// back; an unknown key, or a picture that isn't whole, comes back as it went in.
pub(crate) fn preview(key: &str, width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return rgba.to_vec();
    }
    let img = Img {
        w,
        h,
        px: rgba[..w * h * 4]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p.map(|v| f32::from(v) / 255.0))
            .collect(),
    };
    let out = match key {
        "gaussian_blur" => img.blur(2).blur(2),
        "motion_blur" => img.map(|img, x, y, _| {
            let mut sum = [0.0; 4];
            for k in -6..=6 {
                let p = img.at(x + k, y + k / 3);
                for c in 0..4 {
                    sum[c] += p[c];
                }
            }
            sum.map(|v| v / 13.0)
        }),
        "surface_blur" => img.map(|img, x, y, centre| {
            let mut sum = [0.0; 4];
            let mut weights = 0.0;
            for dy in -3..=3 {
                for dx in -3..=3 {
                    let p = img.at(x + dx, y + dy);
                    let diff = (0..4).map(|c| (p[c] - centre[c]).abs()).sum::<f32>();
                    let weight = (-diff * 2.5).exp();
                    for c in 0..4 {
                        sum[c] += p[c] * weight;
                    }
                    weights += weight;
                }
            }
            sum.map(|v| v / weights.max(1e-6))
        }),
        "sharpen" | "unsharp_mask" => {
            let (radius, amount) = if key == "sharpen" { (1, 1.4) } else { (2, 2.2) };
            let blurred = img.blur(radius);
            img.map(|_, x, y, p| {
                let b = blurred.at(x, y);
                std::array::from_fn(|c| if c == 3 { p[3] } else { p[c] + (p[c] - b[c]) * amount })
            })
        }
        "high_pass" => {
            let blurred = img.blur(2);
            img.map(|_, x, y, p| {
                let b = blurred.at(x, y);
                let rgb = std::array::from_fn(|c| 0.5 + (straight(p)[c] - straight(b)[c]) * 2.0);
                premultiply(rgb, p[3])
            })
        }
        "ripple" => img.map(|img, x, y, _| {
            img.sample(x as f32 + (y as f32 * 0.32).sin() * 3.5, y as f32 + (x as f32 * 0.27).cos() * 3.5)
        }),
        "spherize" | "twirl" => {
            let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
            let radius = cx.min(cy).max(1.0);
            img.map(|img, x, y, _| {
                let (dx, dy) = ((x as f32 - cx) / radius, (y as f32 - cy) / radius);
                let r2 = dx * dx + dy * dy;
                if r2 >= 1.0 {
                    return img.at(x, y);
                }
                if key == "spherize" {
                    let k = 1.0 - 0.38 * (1.0 - r2);
                    img.sample(cx + dx * radius * k, cy + dy * radius * k)
                } else {
                    let angle = 1.15 * (1.0 - r2.sqrt());
                    let (sin, cos) = angle.sin_cos();
                    img.sample(cx + (dx * cos - dy * sin) * radius, cy + (dx * sin + dy * cos) * radius)
                }
            })
        }
        "mosaic" => {
            let side = 8i32;
            img.map(|img, x, y, _| {
                let (bx, by) = (x / side * side, y / side * side);
                let mut sum = [0.0; 4];
                let mut n = 0.0f32;
                for yy in by..(by + side).min(h as i32) {
                    for xx in bx..(bx + side).min(w as i32) {
                        let p = img.at(xx, yy);
                        for c in 0..4 {
                            sum[c] += p[c];
                        }
                        n += 1.0;
                    }
                }
                sum.map(|v| v / n.max(1.0))
            })
        }
        "crystallize" => {
            let cell = 11.0f32;
            img.map(|img, x, y, _| {
                let (gx, gy) = ((x as f32 / cell).floor() as i32, (y as f32 / cell).floor() as i32);
                let mut best = (f32::MAX, img.at(x, y));
                for cy in gy - 1..=gy + 1 {
                    for cx in gx - 1..=gx + 1 {
                        let px = (cx as f32 + 0.2 + 0.6 * hash(cx, cy, 31)) * cell;
                        let py = (cy as f32 + 0.2 + 0.6 * hash(cx, cy, 47)) * cell;
                        let d = (px - x as f32).powi(2) + (py - y as f32).powi(2);
                        if d < best.0 {
                            best = (d, img.sample(px, py));
                        }
                    }
                }
                best.1
            })
        }
        "color_halftone" => img.map(|_, x, y, p| {
            let rgb = straight(p);
            let cell = 7.0f32;
            let mut out = [1.0; 3];
            for c in 0..3 {
                let ox = (x as f32 + c as f32 * 2.3).rem_euclid(cell) - cell / 2.0;
                let oy = (y as f32 + c as f32 * 1.7).rem_euclid(cell) - cell / 2.0;
                let dist = (ox * ox + oy * oy).sqrt() / (cell / 2.0);
                out[c] = if dist < (1.0 - rgb[c]).sqrt() { rgb[c] * 0.55 } else { 1.0 };
            }
            premultiply(out, p[3])
        }),
        "emboss" => img.map(|img, x, y, p| {
            let a = luma(img.at(x - 1, y - 1));
            let b = luma(img.at(x + 1, y + 1));
            let grey = (0.5 + (b - a) * 2.4).clamp(0.0, 1.0);
            premultiply([grey, grey, grey], p[3])
        }),
        "find_edges" => img.map(|img, x, y, p| {
            let gx = luma(img.at(x + 1, y)) - luma(img.at(x - 1, y));
            let gy = luma(img.at(x, y + 1)) - luma(img.at(x, y - 1));
            let edge = (gx * gx + gy * gy).sqrt() * 2.6;
            let grey = (1.0 - edge).clamp(0.0, 1.0);
            premultiply([grey, grey, grey], p[3])
        }),
        "posterize" => img.map(|_, _, _, p| {
            let rgb = straight(p).map(|v| (v * 3.0).round() / 3.0);
            premultiply(rgb, p[3])
        }),
        "clouds" => img.map(|_, x, y, p| {
            let n = fbm(x as f32, y as f32, 5);
            let cloud = [0.16 + 0.84 * n, 0.2 + 0.8 * n, 0.3 + 0.7 * n];
            let a = p[3].max(0.9);
            let base = straight(p);
            premultiply(std::array::from_fn(|c| base[c] * 0.35 + cloud[c] * 0.65), a)
        }),
        "fibers" => img.map(|_, x, y, p| {
            let n = 0.6 * noise(x as f32, y as f32 * 0.12, 5.0, 71) + 0.4 * fbm(x as f32 * 1.6, y as f32 * 0.2, 83);
            let fibre = [0.25 + 0.75 * n, 0.22 + 0.72 * n, 0.18 + 0.68 * n];
            let a = p[3].max(0.9);
            let base = straight(p);
            premultiply(std::array::from_fn(|c| base[c] * 0.3 + fibre[c] * 0.7), a)
        }),
        "lens_flare" => {
            let (cx, cy) = (w as f32 * 0.68, h as f32 * 0.3);
            img.map(|_, x, y, p| {
                let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
                let glow = (-d / (w.max(h) as f32 * 0.22)).exp();
                let ring = (-((d - w as f32 * 0.3).abs()) / 6.0).exp() * 0.35;
                let add = glow + ring;
                let base = straight(p);
                let a = p[3].max((add * 0.85).clamp(0.0, 1.0));
                premultiply(
                    [base[0] + add, base[1] + add * 0.92, base[2] + add * 0.78],
                    a,
                )
            })
        }
        "add_noise" => img.map(|_, x, y, p| {
            let n = (hash(x, y, 97) - 0.5) * 0.55;
            premultiply(straight(p).map(|v| v + n), p[3])
        }),
        "median" | "dust_scratches" => {
            let radius = if key == "median" { 1 } else { 2 };
            img.map(|img, x, y, p| {
                let mut channels: [Vec<f32>; 4] = Default::default();
                for dy in -radius..=radius {
                    for dx in -radius..=radius {
                        let q = img.at(x + dx, y + dy);
                        for c in 0..4 {
                            channels[c].push(q[c]);
                        }
                    }
                }
                let median: Px = std::array::from_fn(|c| {
                    channels[c].sort_by(f32::total_cmp);
                    channels[c][channels[c].len() / 2]
                });
                if key == "median" {
                    median
                } else {
                    // only where the picture jumps from its neighbourhood (dust, a scratch)
                    let diff = (0..3).map(|c| (p[c] - median[c]).abs()).fold(0.0, f32::max);
                    if diff > 0.16 { median } else { p }
                }
            })
        }
        _ => return rgba[..w * h * 4].to_vec(),
    };
    out.px
        .iter()
        .flat_map(|p| clamp_px(*p).map(|v| (v * 255.0).round() as u8))
        .collect()
}

#[uniffi::export]
impl CanvasSession {
    /// The preview picture of gallery filter `id` over premultiplied RGBA `rgba` of
    /// `width` × `height` (a downsampled copy of the current layer), at the filter's
    /// starting values: what the gallery's items show, made only for the ones on screen
    /// and cached by the app. The same size back.
    pub fn filter_gallery_preview(&self, id: String, width: u32, height: u32, rgba: Vec<u8>) -> Vec<u8> {
        let key = id.rsplit('.').next().unwrap_or(&id);
        preview(key, width, height, &rgba)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 32×32 picture: a bright disc and a hard vertical edge on a mid ground, opaque.
    fn picture() -> Vec<u8> {
        let mut rgba = Vec::new();
        for y in 0..32i32 {
            for x in 0..32i32 {
                let disc = (x - 10).pow(2) + (y - 10).pow(2) < 36;
                let base = if disc {
                    [240, 200, 60]
                } else if x >= 20 {
                    [30, 60, 180]
                } else {
                    [120, 120, 120]
                };
                // grain over it, so the noise filters have something to take away
                let grain = ((x * 31 + y * 17) % 7) * 6 - 18;
                let px = [
                    (base[0] + grain).clamp(0, 255) as u8,
                    (base[1] + grain).clamp(0, 255) as u8,
                    (base[2] + grain).clamp(0, 255) as u8,
                    255,
                ];
                rgba.extend_from_slice(&px);
            }
        }
        rgba
    }

    fn at(rgba: &[u8], x: usize, y: usize) -> [u8; 4] {
        rgba[(y * 32 + x) * 4..(y * 32 + x) * 4 + 4].try_into().unwrap()
    }

    const KEYS: [&str; 21] = [
        "gaussian_blur", "motion_blur", "surface_blur",
        "sharpen", "unsharp_mask", "high_pass",
        "ripple", "spherize", "twirl",
        "mosaic", "crystallize", "color_halftone",
        "emboss", "find_edges", "posterize",
        "clouds", "fibers", "lens_flare",
        "add_noise", "median", "dust_scratches",
    ];

    #[test]
    fn every_gallery_preview_changes_the_picture_and_keeps_its_size() {
        let rgba = picture();
        for key in KEYS {
            let out = preview(key, 32, 32, &rgba);
            assert_eq!(out.len(), rgba.len(), "{key}");
            assert!(out != rgba, "{key} left the picture as it was");
        }
    }

    #[test]
    fn blur_softens_an_edge_and_sharpen_hardens_it() {
        let rgba = picture();
        let edge = |out: &[u8]| i32::from(at(out, 19, 26)[0]) - i32::from(at(out, 20, 26)[0]);
        let was = edge(&rgba);
        assert!(edge(&preview("gaussian_blur", 32, 32, &rgba)).abs() < was.abs(), "blur");
        assert!(edge(&preview("sharpen", 32, 32, &rgba)).abs() > was.abs(), "sharpen");
    }

    #[test]
    fn mosaic_makes_its_blocks_one_colour() {
        let out = preview("mosaic", 32, 32, &picture());
        for y in 16..24 {
            for x in 16..24 {
                assert_eq!(at(&out, x, y), at(&out, 16, 16), "block at {x},{y}");
            }
        }
    }

    #[test]
    fn noise_is_the_same_each_time_and_clouds_show_on_nothing() {
        let rgba = picture();
        assert_eq!(preview("add_noise", 32, 32, &rgba), preview("add_noise", 32, 32, &rgba));
        let empty = vec![0u8; 32 * 32 * 4];
        let clouds = preview("clouds", 32, 32, &empty);
        assert!(clouds.as_chunks::<4>().0.iter().any(|p| p[3] > 200 && p[0] > 40), "clouds on transparency");
        assert_ne!(preview("fibers", 32, 32, &empty), empty);
        assert_ne!(preview("lens_flare", 32, 32, &empty), empty);
    }

    #[test]
    fn an_unknown_filter_and_a_broken_picture_come_back_as_they_went_in() {
        let rgba = picture();
        assert_eq!(preview("nope", 32, 32, &rgba), rgba);
        assert_eq!(preview("gaussian_blur", 0, 0, &[]), Vec::<u8>::new());
        assert_eq!(preview("gaussian_blur", 32, 32, &[1, 2, 3]), vec![1, 2, 3]);
    }
}
