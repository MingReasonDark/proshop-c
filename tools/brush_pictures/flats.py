"""The flat and bristle tips: columns of dots and dashes, bristle clusters, hatch ovals, fur and
oil strokes, drawn as seeded scatters of small soft ovals in a box or oval; and two plain shapes,
a slanted nib and a rounded bar."""
import numpy as np

from common import Picture, down, grid, smoothstep

POOL = 4096


def marks(side, seed, count, x0, x1, y0, y1, size, spread, aspect, soft, lmin, lmax=1.0, oval=0.0, levels=16):
    """`count` ovals, `aspect` times as tall as wide, half-width spread evenly in log from `spread` x
    `size` to `size` pixels, middles in the box `x0`..`x1`, `y0`..`y1` (in the oval inside it when
    `oval` is 1), each of a strength from `lmin` to `lmax` with its rim softened over `soft` of its
    size (plus a pixel), laid over each other, kept to `levels` steps of coverage. The marks come from one fixed draw of the seed, so
    more of them only adds marks."""
    side, n = int(side), max(1, min(POOL, int(round(count))))
    pool = np.random.default_rng(int(seed)).random((5, POOL))[:, :n]
    lo = np.log(max(0.3, size * min(max(spread, 0.01), 1.0)))
    hi = np.log(max(0.3, size))
    radii = np.exp(lo + (hi - lo) * pool[0])
    if oval >= 0.5:
        t, rr = pool[1] * 2 * np.pi, np.sqrt(pool[2])
        cx = (x0 + x1) / 2 + (x1 - x0) / 2 * rr * np.cos(t)
        cy = (y0 + y1) / 2 + (y1 - y0) / 2 * rr * np.sin(t)
    else:
        cx, cy = x0 + (x1 - x0) * pool[1], y0 + (y1 - y0) * pool[2]
    strength = np.clip(lmin + (lmax - lmin) * pool[3], 0, 1)
    asp = max(aspect, 0.05)
    y, x = grid(side, side)
    clear = np.ones((side, side))
    for r, px, py, s in zip(radii, cx, cy, strength):
        rim = max(soft, 0.0) * r + 1.0
        ry = r * asp
        xa, xb = int(max(0, px - r - 2)), int(min(side, px + r + 3))
        ya, yb = int(max(0, py - ry - 2)), int(min(side, py + ry + 3))
        if xa >= xb or ya >= yb:
            continue
        d = np.hypot(x[ya:yb, xa:xb] - px, (y[ya:yb, xa:xb] - py) / asp)
        clear[ya:yb, xa:xb] *= 1 - s * smoothstep(0.0, 1.0, (r - d) / rim)
    step = max(1, int(levels) - 1)
    return np.round((1 - clear) * step) / step


def nib(side=256, cx=128.0, cy=128.0, rx=115.0, ry=10.0, turn=0.5, soft=1.0):
    """A thin oval `rx` by `ry` turned `turn` radians up to the right, its rim smoothed over `soft`."""
    y, x = grid(int(side), int(side), 2)
    c, s = np.cos(turn), np.sin(turn)
    u, v = (x - cx) * c - (y - cy) * s, (x - cx) * s + (y - cy) * c
    e = (np.hypot(u / rx, v / ry) - 1) * min(rx, ry)
    return down(np.clip(0.5 - e / max(soft, 0.1), 0, 1), 2)


def bar(side=256, x0=14.0, x1=240.0, y0=80.0, y1=177.0, round_=12.0, low=0.5, split=0.75):
    """A rounded bar across, `round_` round at the corners, full above `split` of its height and
    `low` below."""
    y, x = grid(int(side), int(side), 2)
    hx, hy = (x1 - x0) / 2, (y1 - y0) / 2
    qx, qy = np.abs(x - (x0 + x1) / 2) - hx + round_, np.abs(y - (y0 + y1) / 2) - hy + round_
    d = np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - round_
    level = np.where(y < y0 + split * (y1 - y0), 1.0, low)
    return down(np.clip(0.5 - d, 0, 1) * level, 2)


P = 'pattern-mono'
G = 'flat'
PICTURES = [
    Picture('af8002ecf4fbd8e61013415f2b2830e4', 'flat-bristles.png', P, G, lambda: marks(side=128, seed=1, x0=50, x1=78, y0=10, y1=120, count=119.5, size=2, spread=0.725, aspect=3, soft=0.5, lmin=0.42)),
    Picture('d85bd81f17be9b096652ab3256475169', 'flat-spikes.png', P, G, lambda: marks(side=128, seed=2, x0=50, x1=78, y0=6, y1=122, count=148.1, size=1.5, spread=0.5, aspect=2, soft=0.3, lmin=0.6)),
    Picture('a5f18c7a95d9a4362296d1d2c6a80b1d', 'flat-dots.png', P, G, lambda: marks(side=128, seed=3, x0=50, x1=76, y0=6, y1=121, count=191.9, size=1.5, spread=0.6, aspect=1, soft=0.21, lmin=0.6)),
    Picture('0452b9613db4956afd4f13cb8d87f2dd', 'flat-dots-sparse.png', P, G, lambda: marks(side=128, seed=4, x0=49, x1=77, y0=15, y1=115, count=89, size=2, spread=0.6, aspect=1, soft=0.3, lmin=0.6)),
    Picture('ef23d4d156889bcd374594e538b118c1', 'flat-dashes.png', P, G, lambda: marks(side=128, seed=5, x0=48, x1=77, y0=5, y1=122, count=194.5, size=2, spread=0.5, aspect=2, soft=0.3, lmin=0.5, lmax=0.92)),
    Picture('0e08caed8ec97ad8c2b77022e224518f', 'flat-five-dots.png', P, G, lambda: marks(side=256, seed=6, x0=126, x1=129, y0=16, y1=239, count=15.5, size=3.9, spread=1.04, aspect=1, soft=0.2888, lmin=0.8)),
    Picture('332a562119d5048c48adab571964a772', 'flat-dot-oval.png', P, G, lambda: marks(side=256, seed=7, x0=69, x1=184, y0=9, y1=245, oval=1, count=2675, size=3, spread=0.6312, aspect=0.7375, soft=0.175, lmin=0.5)),
    Picture('0dda9cc415b1fcd6eb93d978bfd81cc4', 'flat-hatch-oval.png', P, G, lambda: marks(side=256, seed=8, x0=12, x1=227, y0=15, y1=250, oval=1, count=2539, size=12, spread=0.3, aspect=0.3, soft=0.5, lmin=0.265)),
    Picture('5306c8ac36e1b6fd057a6b62c9a38a75', 'flat-fur.png', P, G, lambda: marks(side=256, seed=9, x0=61, x1=182, y0=29, y1=229, oval=1, count=1515, size=2.15, spread=0.5, aspect=4.1, soft=-0.04, lmin=1.04)),
    Picture('d53e3d5cd0ea982bb79c1e4ae30f304e', 'flat-gauze.png', P, G, lambda: marks(side=256, seed=10, x0=37, x1=218, y0=37, y1=218, oval=1, count=2142, size=6, spread=0.295, aspect=2.425, soft=0.9625, lmin=-0.4125, lmax=0.64)),
    Picture('a91eda1f36b00adb9e80a01d15c7aa80', 'flat-ringed-blob.png', P, G, lambda: marks(side=256, seed=11, x0=12, x1=243, y0=25, y1=247, oval=1, count=601.5, size=8, spread=0.2, aspect=1, soft=0.4, lmin=0.2888)),
    Picture('ea6cb8515d87e482e755e86097aa5efb', 'flat-zigzag-hard.png', P, G, lambda: marks(side=256, seed=12, x0=88, x1=167, y0=44, y1=212, count=210.8, size=6, spread=0.4, aspect=1.025, soft=0.1625, lmin=0.2888)),
    Picture('1fe9fb89ec8e807c554a2f4968ad333e', 'flat-zigzag-soft.png', P, G, lambda: marks(side=256, seed=13, x0=88, x1=167, y0=44, y1=212, count=564, size=6, spread=0.4, aspect=2, soft=1, lmin=0.3, lmax=0.87)),
    Picture('a68ce1f28a79454b52d0bb8aa0f99d87', 'flat-soft-dots.png', P, G, lambda: marks(side=256, seed=14, x0=26, x1=243, y0=11, y1=244, count=170.2, size=10.7, spread=0.3563, aspect=1, soft=0.5, lmin=0.3875)),
    Picture('2f50aed4cf6b2ac6278111ff10668a4b', 'flat-nib.png', P, G, lambda: nib(side=256, cx=128, cy=128, rx=119.3, ry=17.12, turn=0.5188, soft=1.713)),
    Picture('59e486a73d33762164a1bb975332c69b', 'flat-bar.png', P, G, lambda: bar(side=256, x0=14, x1=240, y0=80, y1=177, round_=16.95, low=1.1, split=1.2)),
]
