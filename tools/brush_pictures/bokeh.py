"""The bokeh blur shapes: soft round dots of mixed size, few and large to many and small. Each is a
seeded scatter of discs with a flat middle and a soft rim, laid one over another like paint of their
strength, with a handful of numbers to it: how many, how large, how soft and how strong."""
import numpy as np

from common import Picture, grid, smoothstep

POOL = 4096


def scatter(side, seed, count, size, spread, soft, lmin, lmax=1.0, levels=16):
    """`count` discs, radius spread evenly in log from `spread` x `size` up to `size` pixels, middles
    anywhere in the picture, each of a strength from `lmin` to `lmax` with its rim softened over
    `soft` of its radius (plus a pixel). Laid over each other ('over'), kept to `levels` steps of
    coverage. The dots come from one fixed draw of the seed, so more of them only adds dots."""
    side, n = int(side), max(1, min(POOL, int(round(count))))
    rng = np.random.default_rng(int(seed))
    pool = rng.random((4, POOL))[:, :n]
    lo = np.log(max(0.5, size * min(max(spread, 0.01), 1.0)))
    hi = np.log(max(0.5, size))
    radii = np.exp(lo + (hi - lo) * pool[0])
    cx, cy = pool[1] * side, pool[2] * side
    strength = lmin + (lmax - lmin) * pool[3]
    y, x = grid(side, side)
    clear = np.ones((side, side))
    for r, px, py, s in zip(radii, cx, cy, strength):
        rim = max(soft, 0.0) * r + 1.0
        x0, x1 = int(max(0, px - r - 1)), int(min(side, px + r + 2))
        y0, y1 = int(max(0, py - r - 1)), int(min(side, py + r + 2))
        if x0 >= x1 or y0 >= y1:
            continue
        d = np.hypot(x[y0:y1, x0:x1] - px, y[y0:y1, x0:x1] - py)
        a = np.clip(s, 0, 1) * smoothstep(0.0, 1.0, (r - d) / rim)
        clear[y0:y1, x0:x1] *= 1 - a
    step = max(1, int(levels) - 1)
    return np.round((1 - clear) * step) / step


B = 'blur'
G = 'bokeh'
PICTURES = [
    Picture('267cc80422db566f13f8c527db07c61f', 'bokeh-01.png', B, G, lambda: scatter(256, 1, count=10.5, size=53.6, spread=0.05812, soft=0.7125, lmin=0.8)),
    Picture('0e1205cd3e8e68b5e3c9f9a01dda8327', 'bokeh-02.png', B, G, lambda: scatter(256, 2, count=19.55, size=82.81, spread=0.05125, soft=0.5188, lmin=0.8)),
    Picture('66d774da373771f30b8857d3b714b49b', 'bokeh-03.png', B, G, lambda: scatter(256, 3, count=37, size=64.28, spread=0.2425, soft=0.8469, lmin=0.8)),
    Picture('1e76e228468e3ce08edcdb8eb4495c68', 'bokeh-04.png', B, G, lambda: scatter(256, 4, count=38.15, size=78.75, spread=0.0925, soft=0.7906, lmin=0.14)),
    Picture('cd5dd28cdf35a1fcfdac2c7d0cf871ec', 'bokeh-05.png', B, G, lambda: scatter(256, 5, count=35.4, size=55, spread=0.3337, soft=0.7062, lmin=0.8)),
    Picture('2e9a261b26b989f87aa6ed603dbd6165', 'bokeh-06.png', B, G, lambda: scatter(256, 6, count=44.8, size=62.4, spread=0.1263, soft=0.725, lmin=0.8)),
    Picture('fa1ef13bd9247c8bb8b757d979ac8e31', 'bokeh-07.png', B, G, lambda: scatter(256, 7, count=216.8, size=36, spread=0.095, soft=0.65, lmin=0.56)),
    Picture('88c5bae72980382c96edb96be3f20b8e', 'bokeh-08.png', B, G, lambda: scatter(128, 8, count=7.5, size=64, spread=0.5, soft=1, lmin=0.785)),
    Picture('9253b1f861124bcda5aa8ff0031a8be7', 'bokeh-09.png', B, G, lambda: scatter(256, 9, count=31.8, size=95.94, spread=0.3103, soft=1.6, lmin=0.86)),
    Picture('b2b4f30fca944962c531a2fa0538397e', 'bokeh-10.png', B, G, lambda: scatter(128, 10, count=34.4, size=52, spread=0.2675, soft=1.145, lmin=0.815)),
    Picture('decaa577b7f949ac9cffa7281df1087a', 'bokeh-11.png', B, G, lambda: scatter(256, 11, count=774.4, size=13.8, spread=0.2091, soft=0.64, lmin=0.56)),
    Picture('f59b19418e0dfc4902a51a8f8b251030', 'bokeh-12.png', B, G, lambda: scatter(256, 12, count=754.5, size=18, spread=0.1894, soft=0.79, lmin=0.785)),
    Picture('da56554a0d82b407cc8e1353b9c44673', 'bokeh-13.png', B, G, lambda: scatter(256, 13, count=1110, size=10.34, spread=0.39, soft=1, lmin=0.345, lmax=0.6)),
    Picture('baec7fc0c55668ca7c24a2712bbfc7f7', 'bokeh-14.png', B, G, lambda: scatter(256, 14, count=1075, size=25.05, spread=0.1131, soft=1.206, lmin=0.0975, lmax=0.6787)),
    Picture('7bad5f07777155aa8f9f2fbd638c00b1', 'bokeh-15.png', B, G, lambda: scatter(256, 15, count=991.9, size=14.21, spread=0.1925, soft=0.9437, lmin=0.435, lmax=0.6)),
    Picture('db8d94017ca11d0ab2938123870d4486', 'bokeh-16.png', B, G, lambda: scatter(256, 16, count=748, size=14.02, spread=0.09937, soft=0.7675, lmin=0.8)),
    Picture('0dbf1274d10ac34a5fce222b4e4d8188', 'bokeh-17.png', B, G, lambda: scatter(256, 17, count=628.2, size=20.36, spread=0.05312, soft=0.6475, lmin=0.56)),
    Picture('3c5801d201bb72bf5fa34d618098b217', 'bokeh-18.png', B, G, lambda: scatter(256, 18, count=325.5, size=32, spread=0.1463, soft=1.022, lmin=0.8)),
]
