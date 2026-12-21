"""The geometric stamps: rings, polygons, stars, hexagrams and pentagrams, sparkles, a heart and a
drop. Each is one shape from stamp_kit with a few numbers (size, turn, line width, softness)."""
import numpy as np

import stamp_kit as k
from common import Picture, down, grid


def polygon(n, r, rot=0.0, dx=0.0, dy=0.0, grow=0.0, sy=1.0):
    pts = k.place(k.regular(n, r, rot), 1.0, sy, 0.0, dx, dy)
    return k.fill([pts], grow)


def star_fill(n, r_out, r_in, rot=0.0, dy=0.0, grow=0.0):
    pts = k.place(k.star(n, r_out, r_in, rot), dy=dy)
    return k.fill([pts], grow)


def star_outline(n, r_out, r_in, width, rot=0.0, dy=0.0):
    pts = k.place(k.star(n, r_out, r_in, rot), dy=dy)
    return k.outline_of([pts], width)


def star_lines(n, step, r, width, rot=0.0, dy=0.0, ring_r=0.0, ring_w=0.0):
    """A star drawn as straight lines joining every `step`-th corner of a regular `n`-gon, with a
    circle round it if `ring_r` is set."""
    c = k.place(k.regular(n, r, rot), dy=dy)
    if n % step == 0 and step > 1:
        polys = [c[i::step] for i in range(step)]
    else:
        polys = [c[(np.arange(n) * step) % n]]
    v = k.line(polys, width)
    if ring_r:
        v = np.maximum(v, k.ring(ring_r, ring_w, cy=128 + dy))
    return v


def heart(s, sy, dy, lobe, point):
    """A heart from a smooth closed curve: `lobe` widens the top bumps, `point` sharpens the tip."""
    def fx(t):
        return 128 + s * np.sin(t) ** 3 * 16
    def fy(t):
        return 128 + dy - s * sy * (13 * np.cos(t) - lobe * np.cos(2 * t) - 2 * np.cos(3 * t) - point * np.cos(4 * t))
    return k.fill([k.curve(fx, fy, 1440)])


def diamond_sparkle(rx, ry, power, rot=0.0, width=0.0):
    """A four-point sparkle with curved-in sides: |x / rx|^p + |y / ry|^p <= 1 with p below 1;
    drawn as a line `width` wide just inside that edge if `width` is set."""
    pts = k.curve(lambda t: 128 + rx * np.sign(np.sin(t)) * np.abs(np.sin(t)) ** (2 / power),
                  lambda t: 128 - ry * np.sign(np.cos(t)) * np.abs(np.cos(t)) ** (2 / power), 2880)
    pts = k.place(pts, rot=rot)
    return k.outline_of([pts], width) if width else k.fill([pts])


def glow_edge(depth, w_in, w_out, power, level=1.0):
    """Light on an edge (`depth` pixels inside it, negative outside) falling off as
    exp(-|d / w|^power), `w_in` inward and `w_out` outward."""
    w = np.where(depth > 0, w_in, w_out)
    return down(np.clip(level * np.exp(-np.abs(depth / w) ** power), 0, 1), k.SS)


def glow_ring(r, w_in, w_out, power, level=1.0):
    y, x = grid(256, 256, k.SS)
    return glow_edge(r - np.hypot(x - 128, y - 128), w_in, w_out, power, level)


def glow_polygon(n, r, w_in, w_out, power, level=1.0, rot=0.0, dy=0.0):
    return glow_edge(k.convex_depth(k.place(k.regular(n, r, rot), dy=dy)), w_in, w_out, power, level)


def triangle(x0, y0, x1, y1, x2, y2):
    return k.fill([np.array([[x0, y0], [x1, y1], [x2, y2]])])


def lit_ring(r, w_in, w_out, power, fill, level=1.0):
    """A ring of light at radius `r` (see glow_edge) over a faint disc of `fill` inside it."""
    y, x = grid(256, 256, k.SS)
    depth = r - np.hypot(x - 128, y - 128)
    w = np.where(depth > 0, w_in, w_out)
    v = level * np.exp(-np.abs(depth / w) ** power)
    v = 1 - (1 - v) * (1 - fill * (depth > 0))
    return down(np.clip(v, 0, 1), k.SS)


def glow_band(depth, wr, g_in, w_in, g_out, w_out, power):
    """A solid line `wr` wide inside an edge (`depth` pixels in, negative outside), light of
    strength `g_in` fading inward over `w_in` and `g_out` outward over `w_out`."""
    inner = g_in * np.exp(-np.abs(np.maximum(depth - wr, 0) / w_in) ** power)
    outer = g_out * np.exp(-np.abs(np.minimum(depth, 0) / w_out) ** power)
    v = np.where(depth > wr, inner, np.where(depth < 0, outer, 1.0))
    return down(np.clip(v, 0, 1), k.SS)


def band_circle(r, wr, g_in, w_in, g_out, w_out, power):
    y, x = grid(256, 256, k.SS)
    return glow_band(r - np.hypot(x - 128, y - 128), wr, g_in, w_in, g_out, w_out, power)


def ray_sparkle(n, length, width, taper, glow, glow_r, rot=0.0, edge=2.0, alt=1.0, glow_p=2.0):
    """A sparkle of `n` rays from the middle, each `width` across at the root narrowing to nothing
    at `length` (a power `taper` of the way left), soft across as exp(-|v / w|^edge); a round glow
    `glow` strong and `glow_r` wide on top; every other ray `alt` as long."""
    y, x = grid(256, 256, 2)
    dx, dy = x - 128, y - 128
    v = np.zeros_like(x)
    for i in range(n):
        t = np.radians(rot) + 2 * np.pi * i / n
        along = dx * np.sin(t) - dy * np.cos(t)
        across = dx * np.cos(t) + dy * np.sin(t)
        reach = length * (alt if i % 2 else 1.0)
        w = width * np.clip(1 - along / reach, 0, 1) ** taper
        ray = np.where(along > 0, np.exp(-np.abs(across / np.maximum(w, 1e-3)) ** edge), 0) * (w > 1e-3)
        v = 1 - (1 - v) * (1 - ray)
    r = np.hypot(dx, dy)
    v = 1 - (1 - v) * (1 - glow * np.exp(-(r / glow_r) ** glow_p))
    return down(np.clip(v, 0, 1), 2)


def drop2_points(radius, cy, tip, bend):
    """A drop's edge: a circle of `radius` round (128, cy) below, its sides drawn up to a point at
    height `tip`; `bend` curves the sides in (positive) or out (negative)."""
    dist = cy - tip
    a = np.arccos(min(1.0, radius / dist))
    # tangent points, measured from straight up round the circle
    left = np.array([128 - radius * np.sin(a), cy - radius * np.cos(a)])
    arc_t = np.linspace(a, 2 * np.pi - a, 361)
    arc = np.stack([128 + radius * np.sin(arc_t), cy - radius * np.cos(arc_t)], 1)
    s = np.linspace(0, 1, 121)[1:-1]
    p0, p1 = np.array([128.0, tip]), left
    mid = (p0 + p1) / 2 + bend * np.array([1.0, 0.0]) * np.hypot(*(p1 - p0)) / 4
    side = ((1 - s) ** 2)[:, None] * p0 + (2 * s * (1 - s))[:, None] * mid + (s ** 2)[:, None] * p1
    right = side[::-1] * (-1, 1) + (256, 0)
    return np.concatenate([[p0], right[::-1], arc[::-1], side[::-1]])


def drop2(radius, cy, tip, bend):
    return k.fill([drop2_points(radius, cy, tip, bend)])


def drop2_outline(radius, cy, tip, bend, width):
    return k.outline_of([drop2_points(radius, cy, tip, bend)], width)


def coarse(v, step=4):
    """Coverage kept to every `step`-th of the 256 levels: soft light needs no finer steps and
    packs far smaller."""
    return np.round(v * 255 / step) * step / 255


G = 'stamp-geometric'
M = 'pattern-mono'
PICTURES = [
    Picture('23c69890b77ca84809f1172439ed820d', 'stamp-ring-thin.png', M, G, lambda: coarse(lit_ring(120.0, 5.0, 2.6, 6.25, 0.145, 5.4))),
    Picture('1c0e61af04fdfd07415bcb9622a4eaf6', 'stamp-drop.png', M, G, lambda: drop2(82.25, 170.0, 20.0, -0.585)),
    Picture('9db86da57f8b67e5e50831cc7a258c5b', 'stamp-drop-line.png', M, G, lambda: drop2_outline(84.0, 168.0, 3.0, -0.115, 3.06)),
    Picture('c9ad7668eed87ff24034f192fbfcd0e8', 'stamp-heart.png', M, G, lambda: heart(7.7, 1.0, -0.045, 5.25, 1.3)),
    Picture('0264f8fefb714935adb71e943c9d784b', 'stamp-star6-line.png', M, G, lambda: star_outline(6, 124.2, 72.0, 3.3, 0.0, -0.43)),
    Picture('d1bee6da34911e147ce590f7d93add32', 'stamp-star6-cross.png', M, G, lambda: star_lines(6, 2, 121.5, 3.6, 0.0, -0.35)),
    Picture('b1a987762dd0ce67ae4fb91ffe8cc6a5', 'stamp-star6-ring.png', M, G, lambda: star_lines(6, 2, 121.0, 3.6, -0.02, -0.225, 121.0, 6.12)),
    Picture('29102f53a85d64ace5ab782a1e96222a', 'stamp-glint4.png', M, G, lambda: coarse(ray_sparkle(4, 111.15, 8.745, 0.375, 1.904, 20.0, 0.0, 7.492))),
    Picture('a6973f1065a7c30d1eee6c6c9c970bcb', 'stamp-glint6.png', M, G, lambda: coarse(ray_sparkle(6, 108.225, 9.69, 0.486, 1.884, 20.0, 0.0, 5.022))),
    Picture('2a3b25f312b67a9cebe591dc4cd57369', 'stamp-glint8.png', M, G, lambda: coarse(ray_sparkle(8, 111.15, 10.03, 0.57, 1.519, 19.988, 0.0, 5.655))),
    Picture('29d79c1818bbba066f09cbee241b438f', 'stamp-twinkle.png', M, G, lambda: diamond_sparkle(70.5, 118.5, 0.6, 0.003)),
    Picture('2ca8b4d60cb1a695d66b4b9e4bc18541', 'stamp-twinkle-line.png', M, G, lambda: diamond_sparkle(72.0, 121.5, 0.6, 0.023, 3.6)),
    Picture('0e784a04119e20d3caa861e6f831a468', 'stamp-disc-glow-in.png', M, G, lambda: coarse(band_circle(120.0, 0.15, 0.645, 21.5, 0.175, 1.2, 2.75))),
    Picture('efafba648914b25f3c4ff76ea3353109', 'stamp-disc-glow-out.png', M, G, lambda: coarse(glow_ring(94.875, 1.4, 16.5, 2.175, 0.662))),
    Picture('07062c44fad28c0b28e559127a768121', 'stamp-star5-line.png', M, G, lambda: star_outline(5, 127.5, 48.875, 3.5, 0.02, -0.478)),
    Picture('3b29acbbd50fbdd47ad45ea02fe3821e', 'stamp-star5-cross.png', M, G, lambda: star_lines(5, 2, 121.5, 3.55, 0.003, -0.485)),
    Picture('d7f1dade773fce2380c9efe55bfc0f57', 'stamp-star5-ring.png', M, G, lambda: star_lines(5, 2, 122.5, 3.78, 0.0, -0.55, 124.0, 3.51)),
    Picture('4008e2ecb33b90617f0b9bb08aead95e', 'stamp-triangle.png', M, G, lambda: polygon(3, 122.66, 0.004, 0.416, -0.19)),
    Picture('6c5c1a4c76092a96916841bb227381fc', 'stamp-sliver.png', M, G, lambda: triangle(264.298, 63.5, 44.732, 195.738, 24.071, 102.468)),
    Picture('2e9b44996be4feb9604a080efddd1e89', 'stamp-pentagon.png', M, G, lambda: polygon(5, 119.53, 0.0, 0.039, 0.204)),
    Picture('07bd484b986db96a931c9eefb70d2efd', 'stamp-hexagon.png', M, G, lambda: polygon(6, 120.31, 0.0, 0.026, -0.702)),
    Picture('4d4439074c88a8442cec7da7411bd173', 'stamp-pentagon-glow-in.png', M, G, lambda: coarse(glow_polygon(5, 118.75, 18.75, 0.55, 2.525, 0.625))),
    Picture('51d675a763420c1bf1db4ac057498ace', 'stamp-pentagon-glow-out.png', M, G, lambda: coarse(glow_polygon(5, 101.25, 0.1, 16.875, 2.275, 0.625, 0.007))),
    Picture('a35bd179bd714c0af66fe70c6087ede5', 'stamp-diamond.png', M, G, lambda: polygon(4, 124.22)),
    Picture('072d9825e756d910ac6aaada83514c86', 'stamp-star5.png', M, G, lambda: star_fill(5, 120.31, 46.09, 0.0, 0.039)),
    Picture('1a5d5c163fbaacd32f9a8efcc05f5ad6', 'stamp-star5-round.png', M, G, lambda: star_fill(5, 88.0, 35.625, 0.333, -0.271, 8.5)),
]
