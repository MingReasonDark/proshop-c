"""Grainy pictures: a hard pastel stick's bar and a fine paper grain. Each is shaped noise with a
few numbers tuned: its spectrum's slope, how much longer its grains run one way, its coverage's
mean, spread and skew, and for a tip the ragged bar it fills."""
import numpy as np

from common import Picture, grid, shaped_noise, smoothstep, to_quantiles


def pastel_bar(side=256, left=14, right=240, top=80, bottom=177, slope=-2.4, stretch=0.3, mean=0.546, spread=0.2185,
               skew=0.0625, ragged=0.3, seed=11):
    """A bar of pastel grain from `left` to `right` and `top` to `bottom`, its edges ragged by
    about `ragged` pixels, its grain in streaks running down it."""
    grain = to_quantiles(shaped_noise(side, side, seed, slope, stretch), mean, spread, skew)
    y, x = grid(side, side)
    edge = shaped_noise(side, side, seed + 1, -3.0) * ragged
    inside = np.minimum.reduce([x - left, right - x, y - top, bottom - y]) + edge
    return grain * smoothstep(-0.5, 1.5, inside)


def paper(side=256, slope=-2.95, stretch=1.62, mean=0.672, spread=0.155, skew=-0.1075, seed=21, low_cut=0.09):
    """A paper grain that tiles: fibres running across, coverage about `mean`."""
    return to_quantiles(shaped_noise(side, side, seed, slope, stretch, low_cut), mean, spread, skew)


PICTURES = [
    Picture('f636061b2a2be31038c7922979bc6743', 'chalk-pastel-hard.png', 'pattern-mono', 'chalk', pastel_bar),
    Picture('a5377aec73132113781652878d440abb', 'paper-01.png', 'texture', 'paper', paper),
]
