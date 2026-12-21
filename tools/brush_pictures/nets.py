"""The nets: hand-spaced straight lines that taper at both ends, laid across, down and slantwise,
and a few single strokes (spindles, a wedge, a speed line). Lines are measured as where they lie and
how long they run; their weight, taper and tilt are a few numbers."""
import numpy as np

from common import Picture, down, grid, shaped_noise, smoothstep

# The across lines of the nets: where each crosses the middle (pixels from the top) and where it
# starts and ends (pixels from the left).
ACROSS = [(38.0, 22, 230), (62.9, 21, 233), (86.6, 19, 237), (115.8, 16, 242),
          (139.7, 17, 240), (165.5, 22, 233), (193.9, 19, 232), (218.2, 22, 228)]
# The lines down: from the left, and where each starts and ends from the top.
DOWN = [(37.0, 29, 231), (61.9, 25, 232), (85.8, 23, 232), (114.9, 19, 238),
        (138.9, 20, 237), (164.8, 24, 232), (192.9, 25, 232), (217.1, 31, 232)]
# The slant lines, each way: how far each lies from the middle, across the line (rising ones counted
# up and left, falling ones down and left).
RISING = [-115.5, -90.5, -65.5, -37.3, -12.5, 13.0, 41.0, 65.5, 90.0, 119.5]
FALLING = [-120.5, -91.0, -66.4, -41.6, -13.5, 11.6, 36.0, 65.0, 90.0, 115.0]


def stroke(u, s, s0, s1, width, taper):
    """A line's coverage at `u` across it and `s` along it: `width` wide, narrowing to nothing over
    `taper` at each end of `s0`..`s1`, its edge smoothed over a pixel."""
    w = width * smoothstep(s0 - 1, s0 + taper, s) * smoothstep(s1 + 1, s1 - taper, s)
    return np.clip(w / 2 - np.abs(u) + 0.5, 0, 1) * (w > 0)


def frame(side, y, x, inset, taper):
    """A soft frame: 1 inside, falling to 0 over `taper` toward a square `inset` from the sides."""
    d = np.minimum(np.minimum(x - inset, side - inset - x), np.minimum(y - inset, side - inset - y))
    return smoothstep(0, taper, d)


def net(side=256, sets='h', width=3.9, taper=50.0, tilt_h=-0.0035, tilt_v=0.0, shift_v=0.0,
        inset=18.0, edge=40.0, slant=3.9, turn_r=0.0, turn_f=0.0, move_r=0.0, move_f=0.0):
    """Lines across (h), down (v), rising (r, bottom left to top right) and falling (f), the larger
    coverage where they cross; the slant ones may lean `turn` off 45 degrees and move `move` across.
    `sets` may also be how many of 'hvrf' to take."""
    sets = sets if isinstance(sets, str) else 'hvrf'[:int(sets)]
    y, x = grid(int(side), int(side), 2)
    m = side / 2
    v = np.zeros_like(x)
    if 'h' in sets:
        for yc, x0, x1 in ACROSS:
            v = np.maximum(v, stroke(y - yc - tilt_h * (x - m), x, x0, x1, width, taper))
    if 'v' in sets:
        for xc, y0, y1 in DOWN:
            v = np.maximum(v, stroke(x - xc - shift_v - tilt_v * (y - m), y, y0, y1, width, taper))
    for key, offsets, sgn, turn, move in (('r', RISING, -1, turn_r, move_r), ('f', FALLING, 1, turn_f, move_f)):
        if key in sets:
            a = np.pi / 4 + turn
            u = (y - m) * sgn * np.cos(a) - (x - m) * np.sin(a) - move
            near = np.min(np.abs(u[..., None] - np.array(offsets)), axis=-1)
            line = np.clip(slant / 2 - near + 0.5, 0, 1) * frame(side, y, x, inset, edge)
            v = np.maximum(v, line)
    return down(v, 2)


def spindle(side=256, x0=9.0, xm=128.0, x1=246.0, width=13.7, a=2.0, b=1.0, level=1.0, cy=128.0):
    """A stroke across, `width` wide at `xm`, narrowing as (1 - d^a)^b to nothing at `x0` and `x1`
    (d the share of the way there); cut square where `x0` is `xm`."""
    y, x = grid(int(side), int(side), 2)
    d = np.where(x >= xm, (x - xm) / max(x1 - xm, 1e-6), (xm - x) / max(xm - x0, 1e-6))
    w = width * np.clip(1 - np.clip(d, 0, 1) ** a, 0, 1) ** b * (x >= x0) * (x <= x1)
    return down(level * np.clip(w / 2 - np.abs(y - cy) + 0.5, 0, 1) * (w > 0), 2)


def rope(side=256, width=4.0, taper=46.72, tilt=-0.00225):
    """Four of the nets' across lines, a pixel higher."""
    y, x = grid(int(side), int(side), 2)
    v = np.zeros_like(x)
    for yc, x0, x1 in ACROSS[2:6]:
        v = np.maximum(v, stroke(y - yc + 1 - tilt * (x - side / 2), x, x0, x1, width, taper))
    return down(v, 2)


def chain(side=256, cx=75.0, cy=122.0, rx=58.0, ry=22.0, ring=6.0, bx0=140.0, bx1=238.0, by=128.0,
          bar=10.0, shade=0.5):
    """A chain seen from the side: one link face on (an oval ring, `ring` thick) and the next edge on
    (a bar across), the bar's middle lighter by `shade` (fuller if below 0)."""
    y, x = grid(int(side), int(side), 2)
    e = np.hypot((x - cx) / rx, (y - cy) / ry)
    v = np.clip((ring / 2 - np.abs(e - 1) * min(rx, ry)) + 0.5, 0, 1)
    across = np.abs(y - by) / (bar / 2)
    b = np.clip((bar / 2 - np.abs(y - by)) + 0.5, 0, 1) * smoothstep(bx0 - 2, bx0 + 4, x) * smoothstep(bx1 + 2, bx1 - 4, x)
    b *= 1 - shade * np.clip(1 - across, 0, 1) ** 2
    return down(np.clip(np.maximum(v, b), 0, 1), 2)


def lace(side=256, top=10.0, base=150.0, half=122.0, band=18.0, fill=0.6, spread=0.35, slope=-1.5, seed=5):
    """A lace edging: a dome of woven thread (noise of `fill` and `spread`) from a band `band` high
    along its foot at `base`, rising to `top` in the middle, `half` wide each side."""
    side = int(side)
    y, x = grid(side, side, 1)
    dome = np.sqrt(np.clip(1 - ((x - side / 2) / half) ** 2, 0, 1)) * (base - top)
    inside = smoothstep(-1.5, 1.5, y - (base - dome)) * smoothstep(1.5, -1.5, y - base)
    n = np.clip(fill + spread * shaped_noise(side, side, int(seed), slope), 0, 1)
    footing = smoothstep(-1.5, 1.5, y - (base - band)) * smoothstep(1.5, -1.5, y - base) * smoothstep(-2, 2, half - np.abs(x - side / 2))
    return np.maximum(inside * n, footing * np.clip(n + 0.25, 0, 1))


P = 'pattern-mono'
G = 'net'
PICTURES = [
    Picture('7eb0e500ab1eff28baf95d1ff1c06cb4', 'net-lines.png', P, G, lambda: net(sets='h', width=3.815, taper=46.72, tilt_h=-0.00225)),
    Picture('781a9356613b62ea47856e62ea20e736', 'net-grid.png', P, G, lambda: net(sets='hv', width=3.815, taper=46.72, tilt_h=-0.00225, tilt_v=0.005625, shift_v=-0.095)),
    Picture('5d99319ad94fa006b6f5a1c5f58a6c90', 'net-grid-slant.png', P, G, lambda: net(sets='hvr', width=3.815, taper=46.72, tilt_h=-0.00225, tilt_v=0.005625, shift_v=-0.095,
                                                                                      slant=3.266, inset=14.4, edge=37.5)),
    Picture('072350dbf15fac8fdf5c269771a4680b', 'net-lattice.png', P, G, lambda: net(sets='hvrf', width=3.815, taper=46.72, tilt_h=-0.00225, tilt_v=0.005625, shift_v=-0.095,
                                                                                    slant=3.205, inset=14, edge=37.03)),
    Picture('036f220df53c453956220cf5bf8cb2ab', 'net-spindle.png', P, G, lambda: spindle(x0=9.56, width=14.04, a=1.675, b=1.062)),
    Picture('8b6abe2c10d47fc7ce61bd45a7ff9335', 'net-spindle-half.png', P, G, lambda: spindle(x0=0, xm=0, x1=228.8, width=13.53, a=1.925, b=0.9625)),
    Picture('fb20d9501363e74e69c0e62919725018', 'net-rope.png', P, G, lambda: rope(width=3.9, taper=49.06)),
    Picture('bb572b14be35fec3914dffc7b02c1342', 'net-speed.png', P, G, lambda: spindle(x0=3.71, x1=249.1, width=1.68, a=2.225, b=1.087, level=0.89)),
    Picture('21333608bcb71dbb07df97205306d541', 'net-wedge.png', P, G, lambda: spindle(x0=128, width=14.38, a=1.55, b=1.05)),
    Picture('4f90d7af09bbfb50ce00a1f5a0d16dd6', 'net-chain.png', P, G,
            lambda: chain(cx=82.5, cy=134.2, rx=44.95, ry=22.55, ring=5.025, bx0=127.8, by=131.2, bar=19.38, shade=-1.938)),
    Picture('96f1b7a981354257560157fe304f37f8', 'net-lace.png', P, G,
            lambda: lace(top=7.625, base=151.9, band=10.57, fill=0.8175, spread=0.7263)),
]
