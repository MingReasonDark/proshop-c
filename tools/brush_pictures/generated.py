"""Pictures the plugin draws itself when it loads, from a few numbers (a recipe), rather than
carrying them: grains that tile, and grain held in a ragged shape for a tip. A grain's pixels are
noise and pack badly, so the plugin keeps the numbers and draws the same pixels each time.

This is the twin of the plugin's `src/grain.rs`, step for step: the same random numbers (SplitMix64,
Box-Muller), the same spectra and the same order of steps, so what is tuned and scored here is what
the plugin draws. `run.py` writes every recipe to `pictures/recipes.tsv`, which the plugin reads."""
from dataclasses import dataclass, field

import numpy as np

SIDE = 256
GOLDEN = 0x9E3779B97F4A7C15
SPREAD_SEED = 0x632BE59BD9B4E019
MASK = (1 << 64) - 1

# Every number a recipe has, and its value when a recipe leaves it out.
DEFAULTS = dict(
    seed=1,
    # the main noise: spectrum slope, grains longer along `angle` (degrees) by `stretch`,
    # low frequencies cut below `low_cut` and high ones above `high_cut`, folded into creases by `ridge`
    slope=-2.5, stretch=1.0, angle=0.0, low_cut=0.0, high_cut=0.0, ridge=0.0,
    # a second noise mixed in by `mix2`
    slope2=-2.5, stretch2=1.0, angle2=90.0, low_cut2=0.0, mix2=0.0,
    # a weave: up to three waves of whole cycles across the tile, (wu, wv) and so on, `wave` strong
    wave=0.0, wu=0.0, wv=0.0, wu2=0.0, wv2=0.0, wu3=0.0, wv3=0.0,
    # lit from `light` degrees: 0 flat, 1 all relief
    emboss=0.0, light=135.0,
    # coverage: mean, spread, skew (a longer dark tail when positive)
    mean=0.5, spread=0.15, skew=0.0,
    # a tip's shape (0 none: the tile; 1 a disc; 2 a bar; 3 lobes), its numbers, and a hole of
    # `hole` of its size in a disc or lobes
    shape=0.0, cx=128.0, cy=128.0, rx=100.0, ry=100.0, corner=0.0, lobes=0.0, lobe=0.0, turn=0.0,
    hole=0.0, ragged=0.0, rough=-3.0, soft=1.0,
    # how the shape fades the grain: 0 by its coverage, else by taking `fade` off outside it (so
    # the darkest grains last longest: specks thinning out rather than paling)
    fade=0.0,
)


@dataclass(frozen=True)
class Recipe:
    """A picture drawn from numbers: the digest a brush's code names it by, our name for it, its
    kind and group, and the numbers that differ from `DEFAULTS`."""

    digest: str
    name: str
    kind: str
    group: str
    numbers: dict = field(default_factory=dict)

    def draw(self) -> np.ndarray:
        return draw(**self.numbers)


def uniforms(stream: int, n: int) -> np.ndarray:
    """`n` uniform numbers in (0, 1] from SplitMix64 stream `stream`."""
    with np.errstate(over='ignore'):
        start = np.uint64((stream * SPREAD_SEED) & MASK)
        z = start + np.arange(1, n + 1, dtype=np.uint64) * np.uint64(GOLDEN)
        z = (z ^ (z >> np.uint64(30))) * np.uint64(0xBF58476D1CE4E5B9)
        z = (z ^ (z >> np.uint64(27))) * np.uint64(0x94D049BB133111EB)
        z = z ^ (z >> np.uint64(31))
    return ((z >> np.uint64(11)).astype(np.float64) + 1.0) / 9007199254740992.0


def white(stream: int) -> np.ndarray:
    """SIDE x SIDE Gaussian noise (Box-Muller, one number from each pair of uniforms)."""
    u = uniforms(stream, 2 * SIDE * SIDE).reshape(SIDE * SIDE, 2)
    return (np.sqrt(-2.0 * np.log(u[:, 0])) * np.cos(2.0 * np.pi * u[:, 1])).reshape(SIDE, SIDE)


def norm(a: np.ndarray) -> np.ndarray:
    a = a - a.mean()
    return a / np.sqrt((a * a).mean())


def freqs():
    f = np.fft.fftfreq(SIDE)
    return f[:, None] * np.ones((1, SIDE)), np.ones((SIDE, 1)) * f[None, :]


def layer(stream, slope, stretch, angle, low_cut, high_cut=0.0):
    """Noise of a power-law spectrum, its grains `stretch` times longer along `angle`."""
    fy, fx = freqs()
    a = np.radians(angle)
    along = fx * np.cos(a) + fy * np.sin(a)
    across = -fx * np.sin(a) + fy * np.cos(a)
    f = np.sqrt((along * stretch) ** 2 + across**2)
    f[0, 0] = 1.0
    amp = f ** (slope / 2)
    if low_cut > 0:
        amp = amp * (1 - np.exp(-((f / low_cut) ** 2)))
    if high_cut > 0:
        amp = amp * np.exp(-((f / high_cut) ** 2))
    amp[0, 0] = 0.0
    return norm(np.real(np.fft.ifft2(np.fft.fft2(white(stream)) * amp)))


def grain(seed, slope, stretch, angle, low_cut, high_cut, ridge, slope2, stretch2, angle2, low_cut2, mix2, wave, wu, wv,
          wu2, wv2, wu3, wv3, emboss, light, mean, spread, skew, **_):
    """A grain that tiles, as coverage 0..1."""
    h = layer(seed * 4, slope, stretch, angle, low_cut, high_cut)
    if ridge > 0:
        h = norm((1 - ridge) * h - ridge * np.abs(h))
    if mix2 > 0:
        h = norm((1 - mix2) * h + mix2 * layer(seed * 4 + 1, slope2, stretch2, angle2, low_cut2))
    if wave > 0:
        y, x = np.mgrid[0:SIDE, 0:SIDE].astype(np.float64)
        t = 2 * np.pi / SIDE
        h = norm(h + wave * (np.sin(t * (round(wu) * x + round(wv) * y)) + np.sin(t * (round(wu2) * x + round(wv2) * y))
                           + np.sin(t * (round(wu3) * x + round(wv3) * y))))
    if emboss > 0:
        fy, fx = freqs()
        a = np.radians(light)
        d = np.real(np.fft.ifft2(np.fft.fft2(h) * (2j * np.pi * (fx * np.cos(a) + fy * np.sin(a)))))
        h = norm((1 - emboss) * h + emboss * norm(d))
    v = norm(h + skew * (h * h - 1))
    return np.clip(mean + spread * v, 0, 1)


def smooth(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0, 1)
    return t * t * (3 - 2 * t)


def outline(seed, shape, cx, cy, rx, ry, corner, lobes, lobe, turn, hole, ragged, rough, soft, **_):
    """How far inside a tip's shape each pixel is, in pixels (negative outside), edged by
    `soft` pixels, its edge ragged by `ragged` pixels of noise of slope `rough`."""
    y, x = np.mgrid[0:SIDE, 0:SIDE].astype(np.float64) + 0.5
    dx, dy = x - cx, y - cy
    hollow = 0.0
    if shape == 2:
        qx, qy = np.abs(dx) - rx + corner, np.abs(dy) - ry + corner
        inside = corner - np.sqrt(np.maximum(qx, 0) ** 2 + np.maximum(qy, 0) ** 2) - np.minimum(np.maximum(qx, qy), 0)
    else:
        r = np.sqrt((dx / rx) ** 2 + (dy / ry) ** 2)
        if shape == 3:
            a = np.arctan2(dy, dx)
            r = r / (1 + lobe * np.cos(lobes * (a - np.radians(turn))))
        inside = (1 - r) * min(rx, ry)
        if hole > 0:
            hollow = (hole - r) * min(rx, ry)
    if ragged > 0:
        rag = ragged * layer(seed * 4 + 2, rough, 1.0, 0.0, 0.0)
        inside, hollow = inside + rag, hollow - rag
    edge = smooth(-soft, soft, inside)
    return edge * (1 - smooth(-soft, soft, hollow)) if hole > 0 and shape != 2 else edge


def draw(**numbers) -> np.ndarray:
    n = {**DEFAULTS, **numbers}
    n['seed'] = int(n['seed'])
    g = grain(**n)
    if n['shape'] == 0:
        return g
    e = outline(**n)
    return np.clip(g - n['fade'] * (1 - e), 0, 1) if n['fade'] > 0 else g * e


def numbers_line(numbers: dict) -> str:
    """A recipe's numbers as `key=value` words, in the order of `DEFAULTS`."""
    assert set(numbers) <= set(DEFAULTS), set(numbers) - set(DEFAULTS)
    return ' '.join(f'{k}={float(numbers[k])!r}' for k in DEFAULTS if k in numbers)
