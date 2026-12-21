"""Objects in red: a glossy bead, rings shaded as a bent tube (a bone bangle, a hose), a cube of three
lit faces, zip teeth on their tape, hair strands, wavy paint dabs, a spiral of knitted stitches,
overlapping scales, ribbed pasta (and tubes of it seen end on) and red ovals strung on a pale bar."""
import numpy as np

from colour_kit import LIGHT, S, edge, finish, flat, red, tube, xy


def lit(col, nx, ny, nz, amb=0.3, gloss=0.5, power=30.0):
    diff = np.clip(nx * LIGHT[0] + ny * LIGHT[1] + nz * LIGHT[2], 0, 1)
    h = np.array([LIGHT[0], LIGHT[1], LIGHT[2] + 1]) / np.linalg.norm([LIGHT[0], LIGHT[1], LIGHT[2] + 1])
    spec = np.clip(nx * h[0] + ny * h[1] + nz * h[2], 0, 1) ** power
    return np.clip(np.array(col) * (amb + (1 - amb) * diff)[..., None] + gloss * spec[..., None], 0, 1)


def bead(cx=128.0, cy=128.0, r=120.0, level=0.9, white=0.1, gloss=0.7, amb=0.3):
    y, x = xy()
    dx, dy = (x - cx) / max(r, 1), (y - cy) / max(r, 1)
    q = np.hypot(dx, dy)
    nz = np.sqrt(np.clip(1 - q * q, 0, 1))
    return finish([(lit(red(level, white), dx, dy, nz, amb, gloss), edge((1 - q) * r))])


def ring(cx=128.0, cy=128.0, mid=80.0, t=30.0, level=0.8, white=0.8, gloss=0.4, amb=0.35):
    y, x = xy()
    rho = np.hypot(x - cx, y - cy)
    k = np.sign(rho - mid) / np.maximum(rho, 1e-6)
    return finish([tube(np.abs(rho - mid), (x - cx) * k, (y - cy) * k, t, red(level, white), amb, gloss)])


def cube(cx=128.0, cy=128.0, s=90.0, turn=0.0, top=1.0, left=0.75, right=0.5, white=0.1):
    """An upright cube seen from above a corner: a hexagon of three faces, top lightest."""
    y, x = xy()
    u, v = (x - cx) / max(s, 1), (y - cy) / max(s, 1)
    c, sn = np.cos(np.radians(turn)), np.sin(np.radians(turn))
    u, v = u * c + v * sn, -u * sn + v * c
    hexd = np.maximum(0.5774 * np.abs(u) + np.abs(v), 1.1547 * np.abs(u))
    top_f = v < -0.5774 * np.abs(u)
    face = np.clip(np.where(top_f, top, np.where(u < 0, left, right)), 0.25, 1)
    col = np.array(red(1.0, white))[None, None, :] * face[..., None]
    return finish([(np.clip(col, 0, 1), edge((1 - hexd) * s))])


def teeth(cx=128.0, angle=0.0, tape=60.0, tape_level=0.6, period=24.0, length=40.0, w=8.0, phase=0.0,
          level=1.0, white=0.2):
    """Zip teeth across a band: tape `tape` wide each side, teeth from each side meeting in turn."""
    y, x = xy()
    t = np.radians(angle)
    across = (x - cx) * np.cos(t) + (y - 128) * np.sin(t)
    along = -(x - cx) * np.sin(t) + (y - 128) * np.cos(t)
    layers = [(np.broadcast_to(np.array(red(tape_level)), x.shape + (3,)), edge(tape - np.abs(across)))]
    for side in (-1, 1):
        f = ((along / max(period, 4) + phase + (0.25 if side > 0 else -0.25)) % 1.0 - 0.5) * period
        inside = np.minimum(w - np.abs(f), np.minimum(length - side * across, side * across + length * 0.15))
        shade = 0.7 + 0.3 * np.clip(-f / max(w, 1), -1, 1)
        layers.append((np.clip(np.array(red(level, white)) * shade[..., None], 0, 1), edge(inside)))
    return finish(layers)


def strands(n=30, seed=1, top=40.0, span=170.0, wave=10.0, waves=1.5, w=1.2, level=0.6, white=0.0,
            tilt=0.0):
    y, x = xy()
    rng = np.random.default_rng(seed)
    cov, layers = np.zeros_like(x), []
    for _ in range(n):
        x0, ph = rng.uniform(20, 236), rng.uniform(0, 6.28)
        s = (y - top) / max(span, 1)
        mid = x0 + tilt * s * span + wave * np.sin(ph + s * waves * 6.28)
        c = edge(w - np.abs(x - mid)) * (s >= 0) * (s <= rng.uniform(0.7, 1.0))
        cov = np.maximum(cov, c)
    layers.append((np.broadcast_to(np.array(red(level, white)), x.shape + (3,)), cov))
    return finish(layers)


def dab(cx=128.0, cy=128.0, rx=100.0, ry=40.0, angle=0.0, wave=0.15, waves=3.0, streak=0.3, streaks=9.0,
        level=0.85, white=0.15, soft=6.0):
    """A wavy paint dab: an ellipse whose edge waves, streaked along its length."""
    y, x = xy()
    t = np.radians(angle)
    u = (x - cx) * np.cos(t) + (y - cy) * np.sin(t)
    v = -(x - cx) * np.sin(t) + (y - cy) * np.cos(t)
    vv = v - wave * ry * np.sin(u / max(rx, 1) * np.pi * waves)
    q = np.hypot(u / max(rx, 1), vv / max(ry, 1))
    cov = np.clip((1 - q) * min(rx, ry) / max(soft, 0.5), 0, 1)
    tone = 1 - streak * (0.5 + 0.5 * np.sin(vv / max(ry, 1) * np.pi * streaks))
    return finish([(np.clip(np.array(red(level, white)) * tone[..., None], 0, 1), cov)])


def scales(cx=128.0, cy=128.0, r=120.0, size=30.0, rows=1.0, level=0.8, white=0.4, blue=0.1, edge_dark=0.5):
    """A disc covered in rows of overlapping scales, each lighter at its middle and darker at its rim."""
    y, x = xy()
    row = np.floor(y / max(size * 0.6, 2))
    sx = x / max(size, 2) + 0.5 * (row % 2)
    fx = (sx % 1.0 - 0.5) * size
    fy = (y / max(size * 0.6, 2) - row) * size * 0.6
    q = np.clip(np.hypot(fx, fy) / (size * 0.62 * max(rows, 0.2)), 0, 1)
    tone = 1 - edge_dark * q ** 2
    col = np.array([level + (1 - level) * white, white * level, white * level + blue])
    return finish([(np.clip(col * tone[..., None], 0, 1), edge(r - np.hypot(x - cx, y - cy)))])


def pasta(cx=128.0, cy=128.0, length=100.0, w=40.0, angle=30.0, ridge=10.0, ridge_a=0.25, level=0.95,
          white=0.4, cut=0.5):
    """A ribbed tube of pasta cut on the slant at both ends."""
    y, x = xy()
    t = np.radians(angle)
    u = (x - cx) * np.cos(t) + (y - cy) * np.sin(t)
    v = -(x - cx) * np.sin(t) + (y - cy) * np.cos(t)
    inside = np.minimum(w - np.abs(v), length - np.abs(u + cut * v))
    vz = np.clip(v / max(w, 1), -1, 1)
    tone = 0.55 + 0.45 * np.sqrt(1 - vz * vz) - 0.2 * vz
    tone = tone * (1 - ridge_a * (0.5 + 0.5 * np.cos(u / max(ridge, 1) * 2 * np.pi)))
    return finish([(np.clip(np.array(red(level, white)) * tone[..., None], 0, 1), edge(inside))])


def rungs(cx=129.0, top=17.0, bottom=239.0, w=4.0, n=5, dw=11.0, dh=4.5, level=1.0, bar_white=1.0):
    """A thin pale bar from `top` to `bottom` with `n` red ovals spaced evenly along it."""
    y, x = xy()
    layers = [flat(np.minimum(w - np.abs(x - cx), np.minimum(y - top, bottom - y)), red(1.0, bar_white))]
    for j in range(int(n)):
        yj = top + j * (bottom - top) / max(int(n) - 1, 1)
        q = np.hypot((x - cx) / max(dw, 0.5), (y - yj) / max(dh, 0.5))
        layers.append(flat((1 - q) * min(dw, dh), red(level)))
    return finish(layers)


def swirl(cx=128.0, cy=128.0, r=100.0, soft=40.0, period=14.0, arms=6.0, dashes=20.0, twist=1.0, sharp=2.0,
          floor_a=0.2, hot_from=0.6, level=0.8):
    """A round patch of short stitches wound in a spiral: bands `period` apart run out along `arms`
    spiral arms and are cut into `dashes` a turn; the patch fades out over its last `soft` pixels."""
    y, x = xy()
    dx, dy = x - cx, y - cy
    rho, th = np.hypot(dx, dy), np.arctan2(dy, dx) / (2 * np.pi)
    band = rho / max(period, 2) + round(arms) * th
    cut = round(dashes) * th + twist * rho / max(period, 2)
    m = ((0.5 + 0.5 * np.cos(2 * np.pi * band)) * (0.5 + 0.5 * np.cos(2 * np.pi * cut))) ** max(sharp, 0.1)
    env = np.clip((r - rho) / max(soft, 1), 0, 1)
    cov = env * (floor_a + (1 - floor_a) * m)
    hot = np.clip((m - hot_from) / max(1 - hot_from, 0.05), 0, 1)
    rgb = np.stack([np.full_like(m, 1.0), hot, hot], -1) * (level + (1 - level) * hot)[..., None]
    return finish([(np.clip(rgb, 0, 1), np.clip(cov, 0, 1))])


def ends(lx=68.0, ly1=60.0, ly2=180.0, rx=187.0, ry=127.0, r=58.0, hole=22.0, hsoft=8.0, level=1.0, white=0.0,
         hole_white=0.65, shade=0.4):
    """Three tubes of pasta seen end on: discs lit from the upper left, each with a pale hollow."""
    y, x = xy()
    layers = []
    for px, py in ((lx, ly1), (lx, ly2), (rx, ry)):
        dx, dy = x - px, y - py
        d = np.hypot(dx, dy)
        tone = np.clip(1 - shade * (dx + dy) / (max(r, 1) * 1.414), 0, 1.3)[..., None]
        mix = np.clip((hole - d) / max(hsoft, 0.5) + 0.5, 0, 1)[..., None]
        rgb = np.array(red(level, white)) * tone * (1 - mix) + np.array(red(1.0, hole_white)) * mix
        layers.append((np.clip(rgb, 0, 1), edge(r - d)))
    return finish(layers)


PICTURES = [
    S('84d6147e3677425d2052fbb57bad27ad', 'bead-1.png', 'object', bead, level=1.46, white=0.11, gloss=0.23, amb=0.39),
    S('74036237586bdd5826264ba10530b107', 'bangle-1.png', 'object', ring, cx=133.77, cy=110.44, mid=30.56, t=5.05, level=0.3, white=0.01, gloss=-0.56, amb=-5.89),
    S('72b51c638824465bdac79d989d7a0522', 'hose-1.png', 'object', ring, cx=127.67, cy=123.92, mid=47.49, t=54.09, level=0.42, white=0.18, gloss=-0.02, amb=1.16),
    S('0d3571e1d5c78c313fc5f56fb2ac37af', 'cube-1.png', 'object', cube, cx=127.63, cy=128.24, s=92.76, turn=0.67, top=0.04, left=0.04, right=0.04, white=0.04),
    S('34a1b3eda4e7436618bce69a7e0bcf9b', 'zip-1.png', 'object', teeth, cx=137.6, angle=89.76, tape=83.61, tape_level=1.0, period=57.24, length=10.19, w=2.02, phase=0.09, level=0.16, white=0.32),
    S('4657dc191752642a951a712a33fe1716', 'hair-1.png', 'object', strands, top=94.09, span=50.34, wave=0.12, waves=1.54, w=0.56, tilt=0.0),
    S('556de58978af345c4a0f481d6413d42f', 'hair-2.png', 'object', strands, seed=2, top=39.33, span=50.4, wave=27.84, waves=0.24, w=0.52, white=0.24, tilt=-0.46),
    S('6202fd94fbaec46fcf3e7a22c8dfa88b', 'dab-1.png', 'object', dab, cx=127.35, cy=153.86, rx=63.88, ry=44.6, angle=-73.5, wave=0.0, waves=4.58, streak=0.15, streaks=0.0, soft=19.68),
    S('f40efd71232e5558e7811a65b73120ab', 'dab-2.png', 'object', dab, cx=129.88, cy=107.47, rx=71.98, ry=44.6, angle=-76.0, wave=0.0, waves=2.83, streak=0.1, streaks=0.5, level=0.47, white=0.24, soft=19.68),
    S('a028efd769c9d1292f8f2a8ce9d01ba7', 'knit-1.png', 'object', swirl, r=110.0, soft=52.0, period=17.64, arms=6.0, dashes=12.0, twist=1.0, sharp=17.1, floor_a=0.39, hot_from=0.97, level=0.46),
    S('30647b5e29dfdf88f6efaf76a833aa1b', 'scales-1.png', 'object', scales, r=105.24, size=76.06, rows=1.47, level=0.54, white=0.61, blue=0.02, edge_dark=-0.03),
    S('fc3d02cf59e26359bb72ef0923ea509d', 'pasta-1.png', 'object', ends, ly1=61.5, ly2=195.8, ry=128.6, r=60.17, hole=28.6, hsoft=14.9, shade=0.38, white=0.07),
    S('1ed40465d97f27a9a7bb8e708eae984b', 'pasta-2.png', 'object', ends, ly1=60.75, ly2=195.8, ry=128.6, r=56.0, hole=0.0, shade=0.05, white=0.6),
    S('68015c4cc77364efefb32be865676587', 'pasta-3.png', 'object', pasta, cx=123.55, cy=168.4, length=70.47, w=20.81, angle=89.92, ridge=20.29, ridge_a=-0.12, level=0.99, white=0.38, cut=-0.03),
    S('8ec667df9fd3fe19d0b59714e1de2268', 'pasta-4.png', 'object', pasta, cx=125.91, cy=168.4, length=70.47, w=26.19, angle=89.92, ridge=28.55, ridge_a=-0.09, white=0.51, cut=-0.05),
    S('d59fca07b87dad9c019e18ab665af0f6', 'ripples-1.png', 'object', rungs, cx=128.2, w=4.53, dw=11.89, dh=4.25, bar_white=1.0),
]
