"""Shared pieces for drawing the brush pictures: the PNG writer, a picture's record and the
procedural tools every group uses (distance fields, smooth steps, shaped noise)."""
import struct
import zlib
from dataclasses import dataclass
from typing import Callable

import numpy as np

# The kinds a picture is used as: a brush's tip in one tone (its coverage), a tip in its own colours
# (red standing for the brush's colour), a paper texture laid under strokes, a blur shape.
KINDS = ('pattern-mono', 'pattern-colour', 'texture', 'blur')


@dataclass(frozen=True)
class Picture:
    """One picture: the digest a brush's code names it by, our file's name, its kind and group, and
    the function drawing it (coverage 0..1 for one tone, straight RGBA 0..1 for colour)."""

    digest: str
    file: str
    kind: str
    group: str
    draw: Callable[[], np.ndarray]


def png(pixels: np.ndarray) -> bytes:
    """A PNG of 8-bit pixels: H x W grey, or H x W x 4 RGBA. Each row takes the filter that packs
    smallest by the usual sum-of-magnitudes guess."""
    grey = pixels.ndim == 2
    h, w = pixels.shape[:2]
    bpp = 1 if grey else 4
    rows = pixels.reshape(h, w * bpp).astype(np.int16)
    out = bytearray()
    prev = np.zeros(w * bpp, np.int16)
    for row in rows:
        left = np.concatenate([np.zeros(bpp, np.int16), row[:-bpp]])
        upleft = np.concatenate([np.zeros(bpp, np.int16), prev[:-bpp]])
        p = left + prev - upleft
        pa, pb, pc = np.abs(p - left), np.abs(p - prev), np.abs(p - upleft)
        paeth = np.where((pa <= pb) & (pa <= pc), left, np.where(pb <= pc, prev, upleft))
        options = [row, row - left, row - prev, row - (left + prev) // 2, row - paeth]
        sums = [int(np.abs(((o + 128) % 256) - 128).sum()) for o in options]
        k = int(np.argmin(sums))
        out.append(k)
        out += (options[k] % 256).astype(np.uint8).tobytes()
        prev = row

    def chunk(kind: bytes, data: bytes) -> bytes:
        return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data))

    header = struct.pack('>IIBBBBB', w, h, 8, 0 if grey else 6, 0, 0, 0)
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', header) + chunk(b'IDAT', zlib.compress(bytes(out), 9)) + chunk(b'IEND', b'')


def to_bytes(picture: Picture, drawn: np.ndarray) -> np.ndarray:
    """A drawing as the bytes stored: one tone as black ink on white (grey = 255 - coverage, so a
    picture viewer shows it as drawn and a reader of coverage gets it back); colour as RGBA."""
    v = np.clip(np.round(drawn * 255), 0, 255).astype(np.uint8)
    return v if picture.kind == 'pattern-colour' else 255 - v


def grid(h: int, w: int, ss: int = 1):
    """Pixel-centre coordinates (y, x) of an h x w picture, `ss` x `ss` samples a pixel."""
    ys = (np.arange(h * ss) + 0.5) / ss
    xs = (np.arange(w * ss) + 0.5) / ss
    return np.meshgrid(ys, xs, indexing='ij')


def down(a: np.ndarray, ss: int) -> np.ndarray:
    """Averaged back from `ss` x `ss` samples a pixel."""
    if ss == 1:
        return a
    h, w = a.shape[0] // ss, a.shape[1] // ss
    return a.reshape(h, ss, w, ss, *a.shape[2:]).mean(axis=(1, 3))


def radius(h: int, w: int, ss: int = 4):
    """Distance from the middle in units of half the shorter side, at `ss` samples a pixel."""
    y, x = grid(h, w, ss)
    return np.hypot(x - w / 2, y - h / 2) / (min(h, w) / 2)


def smoothstep(e0: float, e1: float, x):
    t = np.clip((x - e0) / (e1 - e0), 0, 1)
    return t * t * (3 - 2 * t)


def shaped_noise(h: int, w: int, seed: int, slope: float, stretch: float = 1.0, low_cut: float = 0.0) -> np.ndarray:
    """Gaussian noise of a power-law spectrum (power falling as frequency^slope; slope 0 is white),
    `stretch` > 1 making grains longer across than down, scaled to mean 0 and spread 1. It wraps
    round both ways, so a texture made of it tiles without seams."""
    rng = np.random.default_rng(seed)
    white = rng.standard_normal((h, w))
    fy = np.fft.fftfreq(h)[:, None]
    fx = np.fft.fftfreq(w)[None, :]
    f = np.hypot(fx * stretch, fy)
    f[0, 0] = 1.0
    amp = f ** (slope / 2)
    if low_cut > 0:
        amp *= 1 - np.exp(-((f / low_cut) ** 2))
    amp[0, 0] = 0.0
    n = np.real(np.fft.ifft2(np.fft.fft2(white) * amp))
    return (n - n.mean()) / n.std()


def to_quantiles(n: np.ndarray, mean: float, spread: float, skew: float = 0.0) -> np.ndarray:
    """Noise of mean 0 and spread 1 put to a coverage of about `mean` and `spread`, bent by `skew`
    (positive: a longer bright tail), clipped to 0..1."""
    v = n + skew * (n * n - 1)
    v = (v - v.mean()) / v.std()
    return np.clip(mean + spread * v, 0, 1)
