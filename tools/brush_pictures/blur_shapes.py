"""The blur shapes drawn by formula: cones and rings about the middle, a grid of cones, crossed and
boxed triangle waves, sweeps round the middle and bands down the picture. Each is one curve of
distance, angle or position, with a number or two to it."""
import numpy as np

from common import Picture, down, grid


def tri(t):
    """A triangle wave of period 1: 0 at whole numbers, 1 halfway between."""
    return 1 - np.abs(2 * (t % 1.0) - 1)


# The shapes are laid on pixel corners: the middle falls on the corner at (side / 2, side / 2) in
# pixel numbers, half a pixel up and left of the picture's middle.
AT = 0.5


def polar(side, ss=4, at=AT):
    y, x = grid(side, side, ss)
    dx, dy = x - at - side / 2, y - at - side / 2
    return np.hypot(dx, dy) / (side / 2), np.arctan2(dy, dx)


def cone(side, outer=1.0, invert=False):
    """Full in the middle, falling straight to nothing at `outer` half-sides (or the other way round)."""
    r, _ = polar(side)
    v = np.clip(1 - r / outer, 0, 1)
    return down(1 - v if invert else v, 4)


def ring(side, peak=0.5, outer=1.0, level=1.0, invert=False):
    """Rising straight from the middle to `level` at `peak`, then falling to nothing at `outer`."""
    r, _ = polar(side)
    v = level * np.clip(np.minimum(r / peak, (outer - r) / (outer - peak)), 0, 1)
    return down(1 - v if invert else v, 4)


def cones(side, cells=3):
    """A `cells` x `cells` grid of cones, each falling to nothing at its cell's corners."""
    y, x = grid(side, side, 4)
    y, x = y - AT, x - AT
    c = side / cells
    d = np.hypot((x % c) - c / 2, (y % c) - c / 2) / (c / 2 * np.sqrt(2))
    return down(1 - d, 4)


def lattice(side, periods=5.0, shift=0.0, power=1.0, boxes=False):
    """Triangle waves across and down, `periods` to the side: their larger (a grid of soft crossing
    lines) or one less their larger (soft boxes between dark lines), bent by `power`, moved `shift`
    of a period."""
    y, x = grid(side, side, 4)
    y, x = y - AT, x - AT
    t = np.maximum(tri(x / side * periods + shift), tri(y / side * periods + shift)) ** power
    return down(1 - t if boxes else t, 4)


def sweep(side, teeth=1, at=0.0, power=1.0):
    """A triangle wave of the angle round the middle, `teeth` waves a turn, nothing on the right
    side, bent by `power`; one tooth sweeps from the right round to the left both ways. These sweep
    about the picture's middle (`at` 0)."""
    _, a = polar(side, at=at)
    return down(tri(a / (2 * np.pi) * teeth) ** power, 4)


def bands(side, periods=1.0, phase=0.0):
    """A triangle wave down the picture, `periods` waves top to bottom."""
    y, _ = grid(side, side, 4)
    return down(tri((y - AT) / side * periods + phase), 4)


B = 'blur'
G = 'blur-shape'
PICTURES = [
    Picture('52ab72191f7dc2a238eaf5ab06e0a46f', 'blur-cone.png', B, G, lambda: cone(128)),
    Picture('861e2d0b78b37992180d54840c97f5b4', 'blur-ring.png', B, G, lambda: ring(128, 0.5, 1.0, 0.5)),
    Picture('6aa7a16572ad56c6dcd6c7d7d4cc3342', 'blur-cone-hollow.png', B, G, lambda: cone(128, invert=True)),
    Picture('daa9b92847f528f68150fdef359b511f', 'blur-ring-hollow.png', B, G, lambda: ring(128, 0.5, 1.0, 0.5, invert=True)),
    Picture('e119c8767087fb3a02e45e90f3048670', 'blur-cones.png', B, G, lambda: cones(128)),
    Picture('8bb366c88c4db4fad86affe3901a0f74', 'blur-cross.png', B, G, lambda: lattice(128)),
    Picture('bcbd724d074ebd324c03715314521dbc', 'blur-boxes.png', B, G, lambda: lattice(128, boxes=True)),
    Picture('d830abc923f5a62009d7e326f15e591d', 'blur-sweep-1.png', B, G, lambda: sweep(128)),
    Picture('9a65ee365d86ce333b9483d011e33b12', 'blur-sweep-2.png', B, G, lambda: sweep(128, 2)),
    Picture('e5f7fdbc6957c3603b56dc21cd70056e', 'blur-sweep-3.png', B, G, lambda: sweep(128, 3)),
    Picture('bc9261863e3f4d87abd21986e79ce5fb', 'blur-band.png', B, G, lambda: bands(128)),
    Picture('14522f5f0582d616fc2c0c8ca9aa940d', 'blur-band-2.png', B, G, lambda: bands(128, 1, 0.5)),
    Picture('3a628ffd15b948c29112d10561a5aace', 'blur-bands.png', B, G, lambda: bands(128, 5)),
]
