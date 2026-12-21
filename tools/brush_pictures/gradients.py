"""The two colour tips that keep their own colours: a rainbow bar with rounded ends, and a prism
spindle, both running red at the top through yellow, green, cyan and blue to magenta at the bottom."""
import colorsys

import numpy as np

from common import Picture, down, grid, smoothstep

# Where the hue (degrees) stands down the picture (pixels from the top): the rainbow's stops.
HUES = [(0, 0), (20, 3), (64, 44), (96, 64), (128, 132), (160, 180), (192, 232), (224, 285), (255, 302)]


def rainbow_colours(h, w, ss):
    y, _ = grid(h, w, ss)
    hue = np.interp(y, [s[0] for s in HUES], [s[1] for s in HUES]) / 360
    rgb = np.vectorize(lambda v: colorsys.hsv_to_rgb(v, 1, 1), otypes=[float, float, float])(hue[:, :1])
    return np.concatenate([np.broadcast_to(c, hue.shape)[..., None] for c in rgb], axis=2)


def rainbow_bar(side=256, left=79, right=175, top=16, bottom=243, corner=17.6):
    """A bar from `left` to `right` and `top` to `bottom`, its corners rounded to `corner`."""
    ss = 4
    y, x = grid(side, side, ss)
    cx, cy = np.clip(x, left + corner, right - corner), np.clip(y, top + corner, bottom - corner)
    inside = corner - np.hypot(x - cx, y - cy)
    a = np.clip(inside * ss / ss + 0.5, 0, 1)
    rgb = rainbow_colours(side, side, ss)
    return down(np.concatenate([rgb, a[..., None]], axis=2), ss)


def prism(side=256, half=35.15, reach=155.6, fade_from=80.0, fade_to=132.3):
    """A spindle `half` pixels wide each side at its middle, narrowing as 1 - (d / reach)^2 with
    distance d from the middle, fading out towards its points from `fade_from` to `fade_to`."""
    ss = 4
    y, x = grid(side, side, ss)
    d = np.abs(y - side / 2)
    width = half * np.clip(1 - (d / reach) ** 2, 0, 1)
    a = np.clip(width - np.abs(x - side / 2) + 0.5, 0, 1) * (1 - smoothstep(fade_from, fade_to, d))
    rgb = rainbow_colours(side, side, ss)
    return down(np.concatenate([rgb, a[..., None]], axis=2), ss)


PICTURES = [
    Picture('c87f530aa3bc60ad2fc2c24437608b10', 'gradient-rainbow.png', 'pattern-colour', 'gradient', rainbow_bar),
    Picture('9c031d6aa002bc5f2ac77f0b5f2fc09e', 'gradient-prism.png', 'pattern-colour', 'gradient', prism),
]
