"""Plants in red: grass tufts of tapering blades fanning from a root, a shaded leaf with its midrib,
trees of a bumpy round crown on a trunk, and a bare trunk with a few branches."""
import numpy as np

from colour_kit import LIGHT, S, edge, finish, red, segment, xy


def blades(y, x, rng, n, cx, base, h, w, spread, bend, lean):
    """Coverage and height share (0 at the root, 1 at the tip) of `n` blades fanning from (cx, base)."""
    cov, up = np.zeros_like(x), np.zeros_like(x)
    for i in range(n):
        f = (i + 0.5) / n * 2 - 1
        ang = np.radians(lean + spread * f + rng.uniform(-6, 6))
        hh = h * rng.uniform(0.6, 1.0) * (1 - 0.3 * abs(f))
        x0 = cx + f * w * 2 + rng.uniform(-w, w)
        s = np.clip((base - y) / max(hh, 1), 0, 1)
        mid = x0 + np.tan(ang) * (base - y) + bend * np.sign(f + 1e-3) * s * s * hh * 0.4
        half = w * (1 - s) + 0.3
        c = edge(half - np.abs(x - mid)) * (y <= base) * (y >= base - hh)
        up = np.where(c > cov, s, up)
        cov = np.maximum(cov, c)
    return cov, up


def tuft(cx=128.0, base=230.0, h=180.0, w=6.0, spread=40.0, bend=0.5, lean=0.0, n=12, seed=1, root=0.5,
         tip=1.0, white=0.0):
    y, x = xy()
    cov, up = blades(y, x, np.random.default_rng(seed), n, cx, base, h, w, spread, bend, lean)
    level = root + (tip - root) * up
    rgb = np.stack([level, level * white, level * white], axis=-1)
    return finish([(np.clip(rgb, 0, 1), cov)])


def leaf(cx=128.0, cy=128.0, length=110.0, width=40.0, angle=-45.0, level=1.0, white=0.1, vein=2.0,
         dark=0.6, stem=20.0):
    y, x = xy()
    t = np.radians(angle)
    u = (x - cx) * np.cos(t) + (y - cy) * np.sin(t)
    v = -(x - cx) * np.sin(t) + (y - cy) * np.cos(t)
    half = width * np.clip(1 - (u / max(length, 1)) ** 2, 0, 1)
    inside = np.minimum(half - np.abs(v), length - np.abs(u))
    shade = 0.75 + 0.25 * np.sign(v) * (-1 if angle < 0 else 1)
    c = np.array(red(level, white)) * shade[..., None]
    c = np.where((np.abs(v) < vein)[..., None], c * dark, c)
    d, _, _ = segment(y, x, cx - (length + stem / 2) * np.cos(t), cy - (length + stem / 2) * np.sin(t),
                      stem / 2, angle)
    return finish([(np.clip(c, 0, 1), edge(inside)), (np.broadcast_to(np.array(red(level * dark)),
                                                                       x.shape + (3,)), edge(vein - d))])


def tree(cx=128.0, cy=100.0, rx=80.0, ry=80.0, bumps=7.0, bump=0.08, trunk=14.0, foot=250.0, level=0.8,
         white=0.1, wood=0.4):
    y, x = xy()
    dx, dy = (x - cx) / max(rx, 1), (y - cy) / max(ry, 1)
    q = np.hypot(dx, dy) / (1 + bump * np.cos(int(round(bumps)) * np.arctan2(dy, dx)))
    nz = np.sqrt(np.clip(1 - q * q, 0, 1))
    diff = np.clip(dx * LIGHT[0] + dy * LIGHT[1] + nz * LIGHT[2], 0, 1)
    crown = np.array(red(level, white)) * (0.35 + 0.65 * diff)[..., None]
    stem = edge(np.minimum(trunk * (0.6 + 0.4 * (y - cy) / max(foot - cy, 1)) - np.abs(x - cx), foot - y))
    stem = stem * (y > cy)
    return finish([(np.broadcast_to(np.array(red(wood)), x.shape + (3,)), stem),
                   (np.clip(crown, 0, 1), edge((1 - q) * min(rx, ry)))])


def trunk(cx=128.0, top=20.0, foot=250.0, w=14.0, taper=0.4, arm=60.0, arm_w=5.0, level=0.4, lean=0.0):
    y, x = xy()
    s = np.clip((foot - y) / max(foot - top, 1), 0, 1)
    mid = cx + lean * s * s
    cov = edge(np.minimum(w * (1 - taper * s) - np.abs(x - mid), np.minimum(foot - y, y - top)))
    for k, (at, ang) in enumerate([(0.55, -40), (0.7, 35), (0.85, -30), (0.45, 45)]):
        bx = cx + lean * at * at
        by = foot - at * (foot - top)
        r = arm * (1 - 0.15 * k)
        a = np.radians(ang - 90)
        d, _, _ = segment(y, x, bx + np.cos(a) * r / 2, by + np.sin(a) * r / 2, r / 2, ang - 90)
        cov = np.maximum(cov, edge(arm_w * (1 - 0.15 * k) - d))
    return finish([(np.broadcast_to(np.array(red(level)), x.shape + (3,)), cov)])


PICTURES = [
    S('e1b8d6aa632b2e82396d0c9b13b2fa05', 'grass-1.png', 'plant', tuft, cx=118.41, base=222.63, h=72.83, w=8.01, spread=5.49, bend=-0.84, lean=-14.46, root=0.59, tip=0.93),
    S('6afd02b5ccba7c63233d2c86ddc4c904', 'grass-2.png', 'plant', tuft, cx=113.23, base=206.53, h=51.21, w=7.09, spread=36.53, bend=-0.16, lean=18.0, seed=2, root=0.52),
    S('ebb4a69a7c01ea1d6830d16804e15f41', 'grass-3.png', 'plant', tuft, cx=116.42, base=198.07, h=137.15, w=7.24, spread=17.22, bend=-0.48, lean=15.02, seed=3, root=0.18, tip=1.15),
    S('89618b66ed90e947ea5c668848648c75', 'grass-4.png', 'plant', tuft, cx=101.23, base=198.07, h=57.93, w=7.24, spread=20.26, bend=-0.42, lean=14.46, seed=4, root=0.57, tip=0.55),
    S('1b19f1b7937f30353d7a9f5b5bcefae3', 'grass-5.png', 'plant', tuft, cx=149.57, base=205.06, h=79.76, w=11.55, spread=5.3, bend=0.23, lean=-20.08, seed=5, root=0.48),
    S('5e5b9fde3cdf9ec928b619e02fe964df', 'grass-6.png', 'plant', tuft, cx=142.93, base=150.72, h=65.19, w=3.45, spread=8.48, bend=-0.54, lean=3.46, seed=6, root=0.52, tip=1.3, white=0.06),
    S('3724977f48eb739a64ffeae21d6539af', 'grass-7.png', 'plant', tuft, cx=103.25, base=184.8, h=41.22, w=2.41, spread=5.03, bend=-0.94, lean=7.49, seed=7, root=0.35, tip=0.85, white=0.05),
    S('f1ecf2b4cc477a34a32adffeae716ba5', 'leaf-1.png', 'plant', leaf, cx=135.84, cy=117.62, length=61.25, width=26.05, angle=-6.97, level=2.05, vein=-0.4),
    S('a9cd07903fcb263b79ad961eac8300d1', 'tree-1.png', 'plant', tree, cx=128.05, cy=119.93, rx=35.5, ry=78.99, bumps=8.5, bump=0.03, trunk=3.73, foot=158.68, level=0.86, white=0.11),
    S('7db33835ef46d81db408fddcad1a0940', 'tree-2.png', 'plant', tree, cx=128.02, cy=85.51, rx=90.33, ry=77.07, bump=0.02, trunk=12.08, foot=248.0, level=0.91, white=0.07, wood=0.46),
    S('d9a0855e1f4000a79380ed634bd3c597', 'trunk-1.png', 'plant', trunk, cx=133.1, top=64.99, foot=219.71, w=9.29, taper=0.13, arm=59.18, arm_w=2.69, level=0.46),
]
