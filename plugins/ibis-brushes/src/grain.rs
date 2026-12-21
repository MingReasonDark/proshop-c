//! Pictures the plugin draws when it loads, from a few numbers (a [`Recipe`]), rather than
//! carrying them: grains that tile, and grain held in a ragged shape for a tip. A grain's pixels
//! are noise and pack badly, so the plugin keeps the numbers (`pictures/recipes.tsv`, written by
//! `tools/brush_pictures/generated.py`, this file's twin step for step: the same random numbers and
//! spectra in the same order) and draws them here. Plain floating point and `libm` throughout, so
//! every build, native or not, draws the same bytes.

use std::f64::consts::PI;

use libm::{atan2, cos, exp, log, pow, sin, sqrt};

/// A drawn picture's side, pixels.
pub const SIDE: usize = 256;
const N: usize = SIDE * SIDE;
const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;
const SPREAD_SEED: u64 = 0x632B_E59B_D9B4_E019;

/// The numbers a picture is drawn from (see `generated.py`'s `DEFAULTS` for each one's meaning).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recipe {
    pub seed: f64,
    pub slope: f64,
    pub stretch: f64,
    pub angle: f64,
    pub low_cut: f64,
    pub high_cut: f64,
    pub ridge: f64,
    pub slope2: f64,
    pub stretch2: f64,
    pub angle2: f64,
    pub low_cut2: f64,
    pub mix2: f64,
    pub wave: f64,
    pub wu: f64,
    pub wv: f64,
    pub wu2: f64,
    pub wv2: f64,
    pub wu3: f64,
    pub wv3: f64,
    pub emboss: f64,
    pub light: f64,
    pub mean: f64,
    pub spread: f64,
    pub skew: f64,
    pub shape: f64,
    pub cx: f64,
    pub cy: f64,
    pub rx: f64,
    pub ry: f64,
    pub corner: f64,
    pub lobes: f64,
    pub lobe: f64,
    pub turn: f64,
    pub hole: f64,
    pub ragged: f64,
    pub rough: f64,
    pub soft: f64,
    pub fade: f64,
}

impl Recipe {
    /// The numbers a recipe leaves out.
    pub const DEFAULT: Recipe = Recipe {
        seed: 1.0,
        slope: -2.5,
        stretch: 1.0,
        angle: 0.0,
        low_cut: 0.0,
        high_cut: 0.0,
        ridge: 0.0,
        slope2: -2.5,
        stretch2: 1.0,
        angle2: 90.0,
        low_cut2: 0.0,
        mix2: 0.0,
        wave: 0.0,
        wu: 0.0,
        wv: 0.0,
        wu2: 0.0,
        wv2: 0.0,
        wu3: 0.0,
        wv3: 0.0,
        emboss: 0.0,
        light: 135.0,
        mean: 0.5,
        spread: 0.15,
        skew: 0.0,
        shape: 0.0,
        cx: 128.0,
        cy: 128.0,
        rx: 100.0,
        ry: 100.0,
        corner: 0.0,
        lobes: 0.0,
        lobe: 0.0,
        turn: 0.0,
        hole: 0.0,
        ragged: 0.0,
        rough: -3.0,
        soft: 1.0,
        fade: 0.0,
    };
}

/// The picture `r` draws: [`SIDE`] × [`SIDE`] bytes of coverage.
pub fn draw(r: &Recipe) -> Vec<u8> {
    let g = grain(r);
    let edge = (r.shape != 0.0).then(|| outline(r));
    (0..N)
        .map(|i| {
            let c = match &edge {
                None => g[i],
                Some(e) if r.fade > 0.0 => (g[i] - r.fade * (1.0 - e[i])).clamp(0.0, 1.0),
                Some(e) => g[i] * e[i],
            };
            (c * 255.0).round() as u8
        })
        .collect()
}

/// `n` uniform numbers in (0, 1] from SplitMix64 stream `stream`.
fn uniforms(stream: u64, n: usize) -> impl Iterator<Item = f64> {
    let start = stream.wrapping_mul(SPREAD_SEED);
    (1..=n as u64).map(move |i| {
        let mut z = start.wrapping_add(i.wrapping_mul(GOLDEN));
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        ((z >> 11) as f64 + 1.0) / 9_007_199_254_740_992.0
    })
}

#[derive(Clone, Copy)]
struct C {
    re: f64,
    im: f64,
}

/// Gaussian noise (Box-Muller, one number from each pair of uniforms).
fn white(stream: u64) -> Vec<C> {
    let u: Vec<f64> = uniforms(stream, 2 * N).collect();
    u.as_chunks::<2>().0.iter().map(|p| C { re: sqrt(-2.0 * log(p[0])) * cos(2.0 * PI * p[1]), im: 0.0 }).collect()
}

/// An FFT of one row or column of [`SIDE`] (radix 2), unscaled either way.
fn fft(a: &mut [C], inverse: bool) {
    let n = a.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            a.swap(i, j);
        }
    }
    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2;
    while len <= n {
        for k in 0..len / 2 {
            let t = sign * 2.0 * PI * k as f64 / len as f64;
            let w = C { re: cos(t), im: sin(t) };
            for s in (0..n).step_by(len) {
                let (p, q) = (a[s + k], a[s + k + len / 2]);
                let wq = C { re: w.re * q.re - w.im * q.im, im: w.re * q.im + w.im * q.re };
                a[s + k] = C { re: p.re + wq.re, im: p.im + wq.im };
                a[s + k + len / 2] = C { re: p.re - wq.re, im: p.im - wq.im };
            }
        }
        len <<= 1;
    }
}

/// A 2-D FFT of a [`SIDE`] × [`SIDE`] picture; the inverse scaled by 1 / N.
fn fft2(a: &mut [C], inverse: bool) {
    for row in a.as_chunks_mut::<SIDE>().0 {
        fft(row, inverse);
    }
    let mut col = vec![C { re: 0.0, im: 0.0 }; SIDE];
    for x in 0..SIDE {
        for y in 0..SIDE {
            col[y] = a[y * SIDE + x];
        }
        fft(&mut col, inverse);
        for y in 0..SIDE {
            a[y * SIDE + x] = col[y];
        }
    }
    if inverse {
        for c in a.iter_mut() {
            c.re /= N as f64;
            c.im /= N as f64;
        }
    }
}

/// The frequency of FFT bin `k`, cycles a pixel.
fn freq(k: usize) -> f64 {
    (if k < SIDE / 2 { k as f64 } else { k as f64 - SIDE as f64 }) / SIDE as f64
}

/// Mean 0, spread 1.
fn norm(mut a: Vec<f64>) -> Vec<f64> {
    let mean = a.iter().sum::<f64>() / N as f64;
    a.iter_mut().for_each(|v| *v -= mean);
    let sd = sqrt(a.iter().map(|v| v * v).sum::<f64>() / N as f64);
    a.iter_mut().for_each(|v| *v /= sd);
    a
}

/// Noise of a power-law spectrum, its grains `stretch` times longer along `angle` degrees.
fn layer(stream: u64, slope: f64, stretch: f64, angle: f64, cuts: (f64, f64)) -> Vec<f64> {
    let (low_cut, high_cut) = cuts;
    let mut w = white(stream);
    fft2(&mut w, false);
    let a = angle.to_radians();
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (fy, fx) = (freq(y), freq(x));
            let along = fx * cos(a) + fy * sin(a);
            let across = -fx * sin(a) + fy * cos(a);
            let f = sqrt((along * stretch) * (along * stretch) + across * across);
            let mut amp = if x == 0 && y == 0 { 0.0 } else { pow(f, slope / 2.0) };
            if low_cut > 0.0 {
                amp *= 1.0 - exp(-((f / low_cut) * (f / low_cut)));
            }
            if high_cut > 0.0 {
                amp *= exp(-((f / high_cut) * (f / high_cut)));
            }
            let c = &mut w[y * SIDE + x];
            c.re *= amp;
            c.im *= amp;
        }
    }
    fft2(&mut w, true);
    norm(w.iter().map(|c| c.re).collect())
}

/// A grain that tiles, as coverage 0..1.
fn grain(r: &Recipe) -> Vec<f64> {
    let seed = r.seed as u64;
    let mut h = layer(seed * 4, r.slope, r.stretch, r.angle, (r.low_cut, r.high_cut));
    if r.ridge > 0.0 {
        h = norm(h.iter().map(|v| (1.0 - r.ridge) * v - r.ridge * v.abs()).collect());
    }
    if r.mix2 > 0.0 {
        let b = layer(seed * 4 + 1, r.slope2, r.stretch2, r.angle2, (r.low_cut2, 0.0));
        h = norm(h.iter().zip(&b).map(|(v, b)| (1.0 - r.mix2) * v + r.mix2 * b).collect());
    }
    if r.wave > 0.0 {
        let t = 2.0 * PI / SIDE as f64;
        let waves = [(r.wu, r.wv), (r.wu2, r.wv2), (r.wu3, r.wv3)].map(|(u, v)| (u.round(), v.round()));
        h = norm(
            (h.iter().enumerate())
                .map(|(i, v)| {
                    let (y, x) = ((i / SIDE) as f64, (i % SIDE) as f64);
                    let s: f64 = waves.iter().map(|&(u, w)| sin(t * (u * x + w * y))).sum();
                    v + r.wave * s
                })
                .collect(),
        );
    }
    if r.emboss > 0.0 {
        let mut d: Vec<C> = h.iter().map(|&re| C { re, im: 0.0 }).collect();
        fft2(&mut d, false);
        let a = r.light.to_radians();
        for y in 0..SIDE {
            for x in 0..SIDE {
                let s = 2.0 * PI * (freq(x) * cos(a) + freq(y) * sin(a));
                let c = &mut d[y * SIDE + x];
                *c = C { re: -c.im * s, im: c.re * s };
            }
        }
        fft2(&mut d, true);
        let d = norm(d.iter().map(|c| c.re).collect());
        h = norm(h.iter().zip(&d).map(|(v, d)| (1.0 - r.emboss) * v + r.emboss * d).collect());
    }
    let v = norm(h.iter().map(|v| v + r.skew * (v * v - 1.0)).collect());
    v.iter().map(|v| (r.mean + r.spread * v).clamp(0.0, 1.0)).collect()
}

/// How much of each pixel a tip's shape covers: a disc, a bar or lobes (with a hole of `hole` of
/// its size, but for a bar), edged over `soft` pixels, its edge ragged by `ragged` pixels of noise
/// of slope `rough`.
fn outline(r: &Recipe) -> Vec<f64> {
    let rag = (r.ragged > 0.0).then(|| layer(r.seed as u64 * 4 + 2, r.rough, 1.0, 0.0, (0.0, 0.0)));
    (0..N)
        .map(|i| {
            let (dx, dy) = ((i % SIDE) as f64 + 0.5 - r.cx, (i / SIDE) as f64 + 0.5 - r.cy);
            let mut hollow = 0.0;
            let mut inside = if r.shape == 2.0 {
                let (qx, qy) = (dx.abs() - r.rx + r.corner, dy.abs() - r.ry + r.corner);
                let out = sqrt(qx.max(0.0) * qx.max(0.0) + qy.max(0.0) * qy.max(0.0));
                r.corner - out - qx.max(qy).min(0.0)
            } else {
                let mut d = sqrt((dx / r.rx) * (dx / r.rx) + (dy / r.ry) * (dy / r.ry));
                if r.shape == 3.0 {
                    d /= 1.0 + r.lobe * cos(r.lobes * (atan2(dy, dx) - r.turn.to_radians()));
                }
                if r.hole > 0.0 {
                    hollow = (r.hole - d) * r.rx.min(r.ry);
                }
                (1.0 - d) * r.rx.min(r.ry)
            };
            if let Some(rag) = &rag {
                inside += r.ragged * rag[i];
                hollow -= r.ragged * rag[i];
            }
            let smooth = |v: f64| {
                let t = ((v + r.soft) / (2.0 * r.soft)).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            };
            if r.hole > 0.0 && r.shape != 2.0 { smooth(inside) * (1.0 - smooth(hollow)) } else { smooth(inside) }
        })
        .collect()
}
