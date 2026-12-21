"""Shared pieces for the colour brush patterns: shaded tubes, discs and flat shapes drawn on a
supersampled grid, laid over each other and averaged back to pixels. Red stands for the brush's
colour, so every shape is drawn in red tones (white highlights, darker red shade)."""
from functools import partial

import struct
import zlib

import numpy as np

from common import Picture, down, grid

SS = 3  # samples a pixel side
SIDE = 256
# The light comes from the upper left, a little in front.
LIGHT = np.array([-0.45, -0.55, 0.70]) / np.linalg.norm([-0.45, -0.55, 0.70])
HALF = (LIGHT + np.array([0, 0, 1.0])) / np.linalg.norm(LIGHT + np.array([0, 0, 1.0]))

# Every colour pattern's numbers by digest, for tools that adjust them.
ARGS = {}


def S(digest, file, group, draw, **kw):
    """One colour pattern: its digest, our file, its group, the drawing function and its numbers."""
    ARGS[digest] = (draw, kw)
    return Picture(digest, file, 'pattern-colour', group, partial(draw, **kw))


def xy():
    y, x = grid(SIDE, SIDE, SS)
    return y, x


def edge(inside):
    """Coverage of a signed distance (pixels inside > 0) at sample scale."""
    return np.clip(inside * SS + 0.5, 0, 1)


def segment(y, x, cx, cy, half, angle):
    """Distance from a segment `half` long each side of (cx, cy), turned `angle` degrees, and the
    unit offset from its nearest point."""
    ux, uy = np.cos(np.radians(angle)), np.sin(np.radians(angle))
    px, py = x - cx, y - cy
    s = np.clip(px * ux + py * uy, -half, half)
    dx, dy = px - s * ux, py - s * uy
    d = np.hypot(dx, dy)
    k = 1 / np.maximum(d, 1e-6)
    return d, dx * k, dy * k


def loop(y, x, cx, cy, half, rad, angle):
    """Distance from a stadium loop (a segment grown by `rad`), and the unit offset away from it."""
    d, nx, ny = segment(y, x, cx, cy, half, angle)
    s = np.sign(d - rad)
    return np.abs(d - rad), nx * s, ny * s


def tube(d, nx, ny, t, colour, amb=0.35, gloss=0.6, power=24.0):
    """A round tube `t` thick each side of its middle line: straight RGB and coverage."""
    u = np.clip(d / t, 0, 1)
    nz = np.sqrt(1 - u * u)
    n = (nx * u, ny * u, nz)
    diff = np.clip(n[0] * LIGHT[0] + n[1] * LIGHT[1] + n[2] * LIGHT[2], 0, 1)
    spec = np.clip(n[0] * HALF[0] + n[1] * HALF[1] + n[2] * HALF[2], 0, 1) ** power
    shade = amb + (1 - amb) * diff
    rgb = np.stack([c * shade + gloss * spec for c in colour], axis=-1)
    return np.clip(rgb, 0, 1), edge(t - d)


def flat(inside, colour):
    """A flat shape in one colour from its signed distance."""
    a = edge(inside)
    return np.broadcast_to(np.array(colour, float), a.shape + (3,)), a


def red(level=1.0, white=0.0):
    """A red tone: `level` its brightness, `white` how far towards white it is mixed."""
    return (level + (1 - level) * white, white * level, white * level)


def over(layers):
    """Layers (straight RGB, coverage) laid bottom first; returns premultiplied RGB and coverage."""
    if not layers:
        layers = [(np.zeros(xy()[0].shape + (3,)), np.zeros(xy()[0].shape))]
    pm = np.zeros(layers[0][1].shape + (3,))
    a = np.zeros(layers[0][1].shape)
    for rgb, la in layers:
        pm = rgb * la[..., None] + pm * (1 - la[..., None])
        a = la + a * (1 - la)
    return pm, a


def finish(layers):
    """Averages the laid layers back to pixels as straight RGBA 0..1."""
    pm, a = over(layers)
    pm, a = down(pm, SS), down(a, SS)
    rgb = pm / np.maximum(a, 1e-9)[..., None]
    return few(np.concatenate([np.clip(rgb, 0, 1), a[..., None]], axis=2))


def few(rgba):
    """The same picture in at most 256 colours (so it packs as an indexed PNG): coverage in 16
    steps, colour in as many even steps as fit, clear pixels black."""
    a = np.round(rgba[..., 3:] * 15) / 15
    for q in (10, 8, 6, 5, 4, 3):
        rgb = np.round(rgba[..., :3] * q) / q * (a > 0)
        out = np.concatenate([rgb, a], axis=2)
        if len(np.unique(np.round(out * 255).reshape(-1, 4), axis=0)) <= 256:
            return out
    return out


def indexed_png(pixels: np.ndarray) -> bytes:
    """An indexed PNG (a palette of at most 256 RGBA colours) of H x W x 4 pixels; plain RGBA ones
    of more colours go to common.png."""
    h, w = pixels.shape[:2]
    colours, idx = np.unique(pixels.reshape(-1, 4), axis=0, return_inverse=True)
    assert len(colours) <= 256
    rows = idx.reshape(h, w).astype(np.uint8)
    up = np.vstack([rows[:1], (rows[1:].astype(np.int16) - rows[:-1]) % 256]).astype(np.uint8)
    # each picture takes the smaller of no filter and the row-above filter (the first row unfiltered)
    raw = min((b''.join(b'\x00' + r.tobytes() for r in rows),
               b'\x00' + rows[0].tobytes() + b''.join(b'\x02' + r.tobytes() for r in up[1:])),
              key=lambda r: len(zlib.compress(r, 9)))

    def chunk(kind: bytes, data: bytes) -> bytes:
        return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data) & 0xFFFFFFFF)

    return (b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 3, 0, 0, 0))
            + chunk(b'PLTE', colours[:, :3].tobytes()) + chunk(b'tRNS', colours[:, 3].tobytes())
            + chunk(b'IDAT', zlib.compress(raw, 9)) + chunk(b'IEND', b''))
