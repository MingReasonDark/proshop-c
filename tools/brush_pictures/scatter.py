"""Scattered tips: dots, squares and dashes strewn round the middle. Each is a few numbers: how many,
how big (and how much their sizes vary), how far out they go and how they thin towards the edge, how
dark, and for dashes their length and whether they point out from the middle. Positions come from a
fixed seed."""
from functools import partial

import numpy as np

from common import Picture, down


def dots(side=256, seed=1, count=50, size=3.0, size_var=0.0, extent=0.8, falloff=0.5, inner=0.0, squash=1.0,
         shape=0, aspect=1.0, radial=0, ink=1.0, ink_var=0.0, soft=0.7, ss=4):
    """`count` marks of radius about `size` pixels (spread by `size_var`, a log-normal), out to
    `extent` of the half side from `inner` (density thinning out as `falloff` grows past 0.5),
    across squeezed by `squash`; `shape` 0 a disc, 1 a square turned at random, 2 a dash `aspect`
    times as long as wide (pointing out when `radial`); coverage `ink` give or take `ink_var`."""
    rng = np.random.default_rng(int(seed))
    n = int(round(count))
    half = int(side) / 2
    r = (inner + (extent - inner) * rng.random(n) ** falloff) * half
    a = rng.random(n) * 2 * np.pi
    cx, cy = half + r * np.cos(a) * squash, half + r * np.sin(a)
    sizes = size * np.exp(size_var * rng.standard_normal(n))
    turns = a if radial else rng.random(n) * 2 * np.pi
    inks = np.clip(ink + ink_var * rng.standard_normal(n), 0.05, 1)
    side = int(side)
    big = np.zeros((side * ss, side * ss))
    for x0, y0, s, t, k in zip(cx, cy, sizes, turns, inks):
        reach = s * max(aspect, 1.5) + soft + 1
        xa, xb = int(max((x0 - reach) * ss, 0)), int(min((x0 + reach) * ss, side * ss))
        ya, yb = int(max((y0 - reach) * ss, 0)), int(min((y0 + reach) * ss, side * ss))
        if xa >= xb or ya >= yb:
            continue
        y, x = np.mgrid[ya:yb, xa:xb]
        dx, dy = (x + 0.5) / ss - x0, (y + 0.5) / ss - y0
        u, v = dx * np.cos(t) + dy * np.sin(t), -dx * np.sin(t) + dy * np.cos(t)
        if shape == 1:
            inside = s - np.maximum(np.abs(u), np.abs(v))
        elif shape == 2:
            inside = s - np.hypot(u / aspect, v)
        else:
            inside = s - np.hypot(u, v)
        cover = k * np.clip(inside / soft + 0.5, 0, 1)
        big[ya:yb, xa:xb] = 1 - (1 - big[ya:yb, xa:xb]) * (1 - cover)
    return down(big, ss)


def _p(digest, file, **numbers):
    return Picture(digest, file, 'pattern-mono', 'scatter', partial(dots, **numbers))


PICTURES = [
    _p('831ecc6eff96f142ed029ca6864dc562', 'burst.png', side=128, seed=33, shape=2, radial=1, inner=0.3, extent=0.85, count=35, size=1.7, aspect=5.534, ink=0.69, soft=2.822),
    _p('9205b22f2999890ae16aacb9cb1bf254', 'specks-few.png', side=128, seed=34, count=30, size=0.9338, extent=0.95, ink=1.0),
    _p('54e40aaf742c41b8c5b560b0794afb5d', 'squares.png', side=128, seed=35, shape=1, count=13, size=6.475, extent=0.8181),
    _p('dcf921d3eb6f5649695c4f931c51d72d', 'specks.png', side=128, seed=36, count=49, size=1.5, extent=0.95),
    _p('d1a0e852cbc67b94751345cf47f407d0', 'dashes.png', side=128, seed=37, shape=2, radial=1, count=76, size=0.84, aspect=3.25, extent=1.021),
    _p('c85f0a9bd400c95f5ee7feb306224ed2', 'dots-small.png', seed=39, count=53, size=3.4, size_var=0.05, extent=0.7781),
    _p('f3ef11084b9b9d9d127f2dca4d5fda93', 'dots-medium.png', seed=40, count=49, size=5.3, size_var=0.245, extent=0.8625),
    _p('076ec2da54ecfe63fcc5be77f3daebd4', 'splatter.png', seed=43, extent=0.7, falloff=0.5, count=19, size=3.675, size_var=0.9),
    _p('9955eb947933f8c91dfc2bd3215a0f66', 'splatter-small.png', seed=44, count=147, size=1.445, size_var=0.445, extent=0.7225),
]
