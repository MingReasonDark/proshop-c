"""The detailed stamps, drawn as our own vectors: flowers, leaves, gears, a lens flare and more.
Each is a small model (petals round a middle, a leaf's two edges, a gear's teeth) with a few
numbers; the outline versions draw the same shape as a line."""
import numpy as np

import stamp_kit as k
from common import Picture, down, grid


def _polar(r_of, rot=0.0, dx=0.0, dy=0.0, n=1440):
    """A closed outline whose distance from the middle at angle t (from straight up, clockwise)
    is r_of(t)."""
    a = np.radians(rot)
    return k.curve(lambda t: 128 + dx + r_of(t) * np.sin(t + a),
                   lambda t: 128 + dy - r_of(t) * np.cos(t + a), n)


def _ellipse(cx, cy, a, b, turn, n=180):
    """An ellipse round (cx, cy), `a` along the direction `turn` (radians from up) and `b` across."""
    t = 2 * np.pi * np.arange(n) / n
    u, v = a * np.cos(t), b * np.sin(t)
    s, c = np.sin(turn), np.cos(turn)
    return np.stack([cx + u * s + v * c, cy - u * c + v * s], 1)


def flare(r, w_in, w_out, power, core, core_r, level=1.0):
    """A lens flare: a bright rim at radius `r` fading inward over `w_in` and outward over
    `w_out`, and a soft light `core` strong in the middle, `core_r` wide."""
    y, x = grid(256, 256, 2)
    d = r - np.hypot(x - 128, y - 128)
    w = np.where(d > 0, w_in, w_out)
    v = level * np.exp(-np.abs(d / w) ** power)
    v = 1 - (1 - v) * (1 - core * np.exp(-(np.hypot(x - 128, y - 128) / core_r) ** 2))
    return down(np.clip(v, 0, 1), 2)


def petal_shapes(n, dist, a, b, rot, centre):
    """`n` elliptic petals `dist` from the middle (`a` long, `b` wide), turned `rot` degrees, and
    a round middle `centre` wide."""
    polys = [_ellipse(128 + dist * np.sin(t), 128 - dist * np.cos(t), a, b, t)
             for t in np.radians(rot) + 2 * np.pi * np.arange(n) / n]
    return polys, k.circle(centre) if centre > 0 else None


def flower(n, dist, a, b, rot, centre, gap):
    """A flower: petals filled, a ring `gap` wide left empty round the filled middle."""
    polys, mid = petal_shapes(n, dist, a, b, rot, centre)
    m = k.union(*[k.inside([p]) for p in polys])
    if mid is not None:
        y, x = grid(256, 256, k.SS)
        r = np.hypot(x - 128, y - 128)
        m = (m & (r > centre + gap)) | (r < centre)
    return down(m.astype(float), k.SS)


def flower_outline(n, dist, a, b, rot, centre, width):
    """The flower's outer edge drawn as a line, and its middle as a circle."""
    polys, mid = petal_shapes(n, dist, a, b, rot, centre)
    m = k.union(*[k.inside([p]) for p in polys])
    if mid is not None:
        y, x = grid(256, 256, k.SS)
        m |= np.hypot(x - 128, y - 128) < centre
    edge = _edge_of(m, width)
    if mid is not None:
        edge = np.maximum(edge, k.ring(centre - width / 2, width))
    return edge


def _edge_of(mask, width):
    """A line `width` wide just inside the edge of a filled mask (at stamp_kit's samples)."""
    ss = k.SS
    rad = max(1, int(round(width * ss)))
    inner = mask.copy()
    # erode by a disc of `rad` samples: shift-and-and over the disc's offsets on a coarse ring
    for t in np.linspace(0, 2 * np.pi, 24, endpoint=False):
        for f in (0.5, 1.0):
            dy, dx = int(round(rad * f * np.sin(t))), int(round(rad * f * np.cos(t)))
            inner &= np.roll(np.roll(mask, dy, 0), dx, 1)
    return down((mask & ~inner).astype(float), ss)


def leaf_points(length, width, rot, dx, dy, tip, base):
    """A leaf's outline along its middle line: half-width `width` * shape(u), u from base 0 to tip 1,
    with `tip` and `base` sharpening each end; turned `rot` degrees, middle at (128+dx, 128+dy)."""
    u = np.linspace(0, 1, 361)
    h = np.sin(np.pi * u ** (1 / (1 + base))) ** tip
    h = h / h.max() * width
    top = np.stack([u * length - length / 2, -h], 1)
    bot = np.stack([u * length - length / 2, h], 1)[::-1][1:-1]
    p = np.concatenate([top, bot])
    a = np.radians(rot)
    x = p[:, 0] * np.cos(a) - p[:, 1] * np.sin(a)
    y = p[:, 0] * np.sin(a) + p[:, 1] * np.cos(a)
    return np.stack([128 + dx + x, 128 + dy + y], 1)


def leaf(length, width, rot, dx, dy, tip, base, vein=0.0):
    pts = leaf_points(length, width, rot, dx, dy, tip, base)
    v = k.fill([pts])
    if vein > 0:
        a = np.radians(rot)
        mid = np.array([[128 + dx - np.cos(a) * length * 0.45, 128 + dy - np.sin(a) * length * 0.45],
                        [128 + dx + np.cos(a) * length * 0.4, 128 + dy + np.sin(a) * length * 0.4]])
        v = np.clip(v - k.line([mid], vein, closed=False), 0, 1)
    return v


def leaf_outline(length, width, rot, dx, dy, tip, base, line_w):
    return k.outline_of([leaf_points(length, width, rot, dx, dy, tip, base)], line_w)


def gear_points(n, r_root, r_tip, duty, slope, rot):
    """A gear's edge: `n` teeth from `r_root` out to `r_tip`, each `duty` of its step wide at the
    tip, its sides sloping over `slope` of the step."""
    def r_of(t):
        f = (t * n / (2 * np.pi)) % 1.0
        d = np.abs(f - 0.5)
        up = np.clip((duty / 2 + slope - d) / max(slope, 1e-3), 0, 1)
        return r_root + (r_tip - r_root) * up
    return _polar(r_of, rot)


def gear(n, r_root, r_tip, duty, slope, rot, hole):
    polys = [gear_points(n, r_root, r_tip, duty, slope, rot)]
    if hole > 0:
        polys.append(k.circle(hole))
    return k.fill(polys)


def gear_outline(n, r_root, r_tip, duty, slope, rot, hole, width):
    polys = [gear_points(n, r_root, r_tip, duty, slope, rot)]
    if hole > 0:
        polys.append(k.circle(hole))
    return k.outline_of(polys, width)


def _spoked_mask(n, r_root, r_tip, duty, slope, rot, rim, spokes, spoke_w, hub, hole):
    outer = k.inside([gear_points(n, r_root, r_tip, duty, slope, rot)])
    y, x = grid(256, 256, k.SS)
    r = np.hypot(x - 128, y - 128)
    m = outer & ~(r < r_root - rim)
    m |= (r < hub) & (r > hole)
    for i in range(int(spokes)):
        t = np.radians(rot) + 2 * np.pi * i / int(spokes) + np.pi / n
        across = np.abs((x - 128) * np.cos(t) + (y - 128) * np.sin(t))
        along = (x - 128) * np.sin(t) - (y - 128) * np.cos(t)
        m |= (across < spoke_w / 2) & (along > 0) & (r < r_root - rim / 2) & (r > hole)
    return m


def spoked_gear(n, r_root, r_tip, duty, slope, rot, rim, spokes, spoke_w, hub, hole):
    """A gear with an open wheel inside: a rim `rim` thick, `spokes` bars `spoke_w` wide, a hub."""
    return down(_spoked_mask(n, r_root, r_tip, duty, slope, rot, rim, spokes, spoke_w, hub, hole).astype(float), k.SS)


def spoked_gear_outline(n, r_root, r_tip, duty, slope, rot, rim, spokes, spoke_w, hub, hole, width):
    return _edge_of(_spoked_mask(n, r_root, r_tip, duty, slope, rot, rim, spokes, spoke_w, hub, hole), width)


def _polar_grid(rot, dx, dy):
    """Each sample's distance from the middle and its angle from straight up (clockwise, less `rot`)."""
    y, x = grid(256, 256, k.SS)
    X, Y = x - 128 - dx, y - 128 - dy
    return np.hypot(X, Y), np.arctan2(X, -Y) - np.radians(rot)


def _lobes(t, n, r0, amp, p, notch, notch_w):
    """`n` round lobes: radius r0 + amp * |cos(n t / 2)| ^ p, each with a dip `notch` deep at its top."""
    ph = (t * n / 2) % np.pi
    r = r0 + amp * np.abs(np.cos(ph)) ** max(p, 0.05)
    if notch:
        r = r - notch * np.exp(-(np.minimum(ph, np.pi - ph) / max(notch_w, 1e-3)) ** 2)
    return r


def _valley(t, n, rr):
    """Distance in pixels from each sample to the nearest ray between two lobes."""
    ph = (t * n / 2) % np.pi
    return rr * np.sin(np.minimum(np.abs(ph - np.pi / 2) * 2 / n, np.pi / 2))


def lobed_flower(n, r0, amp, p, rot, notch, notch_w, centre, gap, sep, dx=0.0, dy=0.0):
    """A flower as one lobed outline (a lobe a petal), white lines `sep` wide between the petals and
    a white ring `gap` wide round a filled middle `centre` wide."""
    n = max(int(n), 2)
    rr, t = _polar_grid(rot, dx, dy)
    m = rr < _lobes(t, n, r0, amp, p, notch, notch_w)
    if sep > 0:
        m &= ~((_valley(t, n, rr) < sep / 2) & (rr > centre))
    if centre > 0:
        m = (m & (rr > centre + gap)) | (rr < centre)
    return down(m.astype(float), k.SS)


def lobed_flower_outline(n, r0, amp, p, rot, notch, notch_w, centre, width, inner, dx=0.0, dy=0.0):
    """The lobed flower drawn as a line `width` wide: its edge, its middle's circle and, if `inner`,
    the lines between the petals."""
    n = max(int(n), 2)
    rr, t = _polar_grid(rot, dx, dy)
    r = _lobes(t, n, r0, amp, p, notch, notch_w)
    dr = (_lobes(t + 1e-3, n, r0, amp, p, notch, notch_w) - _lobes(t - 1e-3, n, r0, amp, p, notch, notch_w)) / 2e-3
    d = (rr - r) / np.sqrt(1 + (dr / np.maximum(r, 1)) ** 2)
    m = np.abs(d + width / 2) < width / 2
    if centre > 0:
        m |= np.abs(rr - centre) < width / 2
    if inner > 0:
        m |= (_valley(t, n, rr) < width / 2) & (rr > centre) & (rr < r)
    return down(m.astype(float), k.SS)


def leaf_full(length, width, rot, dx, dy, tip, base, vein, stem, stem_w):
    """A leaf with a white middle vein `vein` wide and a stem `stem` long out of its base."""
    v = leaf(length, width, rot, dx, dy, tip, base, vein)
    if stem > 0:
        a = np.radians(rot)
        b = np.array([128 + dx - np.cos(a) * length / 2, 128 + dy - np.sin(a) * length / 2])
        e = b - np.array([np.cos(a), np.sin(a)]) * stem
        v = np.maximum(v, k.line([np.array([b + (b - e) * 0.1, e])], stem_w, closed=False))
    return v


def leaf_line(length, width, rot, dx, dy, tip, base, line_w, vein, stem):
    """The leaf's edge as a line, with its middle vein (`vein` of its length) and stem drawn too."""
    v = leaf_outline(length, width, rot, dx, dy, tip, base, line_w)
    a = np.radians(rot)
    u = np.array([np.cos(a), np.sin(a)])
    b = np.array([128 + dx, 128 + dy]) - u * length / 2
    if vein > 0 or stem > 0:
        seg = np.array([b - u * stem, b + u * length * vein])
        v = np.maximum(v, k.line([seg], line_w, closed=False))
    return v



def _crown_mask(n, hw, hw_top, yb, band_h, ht, valley, mid, br, sep):
    """A crown: a band `band_h` tall and `2 hw` wide with its foot at `yb`, `n` points above it
    (the middle one `mid` taller) with a ball `br` round on each, the band parted by a line `sep`."""
    n = int(n)
    top = yb - band_h
    xs = np.linspace(-hw_top, hw_top, n)
    hs = ht + mid * (1 - np.abs(xs) / max(hw_top, 1))
    pts = [(128 - hw, yb), (128 + hw, yb)]
    for i in range(n - 1, -1, -1):
        pts.append((128 + xs[i], top - hs[i]))
        if i:
            pts.append((128 + (xs[i] + xs[i - 1]) / 2, top - valley))
    m = k.inside([np.array(pts)])
    y, x = grid(256, 256, k.SS)
    for xi, hi in zip(xs, hs):
        m |= np.hypot(x - 128 - xi, y - top + hi) < br
    if sep > 0:
        m &= ~(np.abs(y - top) < sep / 2)
    return m


def crown(n, hw, hw_top, yb, band_h, ht, valley, mid, br, sep):
    return down(_crown_mask(n, hw, hw_top, yb, band_h, ht, valley, mid, br, sep).astype(float), k.SS)


def crown_outline(n, hw, hw_top, yb, band_h, ht, valley, mid, br, sep, width):
    return _edge_of(_crown_mask(n, hw, hw_top, yb, band_h, ht, valley, mid, br, sep), width)


def snowflake(arm, w, f1, l1, f2, l2, f3, l3, wb, ang, hub, rot):
    """Six arms `arm` long and `w` wide, each with pairs of branches (`l1`..`l3` long, `wb` wide,
    `ang` degrees off the arm) at `f1`..`f3` of its length, round a hexagon `hub` wide."""
    arms, twigs = [], []
    for i in range(6):
        a = np.radians(rot + 60 * i)
        u = np.array([np.sin(a), -np.cos(a)])
        arms.append(np.array([(128, 128), (128, 128) + u * arm]))
        for f, ln in ((f1, l1), (f2, l2), (f3, l3)):
            if ln <= 0:
                continue
            b = np.array([128, 128]) + u * arm * f
            for sg in (1, -1):
                aa = a + sg * np.radians(ang)
                twigs.append(np.array([b, b + np.array([np.sin(aa), -np.cos(aa)]) * ln]))
    v = np.maximum(k.line(arms, w, closed=False), k.line(twigs, wb, closed=False) if twigs else 0)
    if hub > 0:
        v = np.maximum(v, k.fill([k.regular(6, hub, rot)]))
    return v


def _paw(m, y, x, cx, cy, s, rot, pad_w, pad_h, toe_w, toe_h, toe_r, toe_a, toe_in):
    """One paw print added to mask `m`: a pad and four toes on an arc `toe_r` from its middle,
    spread `toe_a` degrees, all scaled `s` and turned `rot` degrees round (cx, cy)."""
    c, sn = np.cos(np.radians(rot)), np.sin(np.radians(rot))
    X, Y = (x - cx) * c + (y - cy) * sn, -(x - cx) * sn + (y - cy) * c
    X, Y = X / s, Y / s
    m |= (X / pad_w) ** 2 + ((Y - pad_h * 0.35) / pad_h) ** 2 < 1
    for j, f in enumerate((-1.5, -0.5, 0.5, 1.5)):
        t = np.radians(f * toe_a / 1.5 * 0.5)
        r = toe_r - (toe_in if abs(f) > 1 else 0)
        tx, ty = r * np.sin(t), -r * np.cos(t)
        U, V = (X - tx) * np.cos(t) + (Y - ty) * np.sin(t), -(X - tx) * np.sin(t) + (Y - ty) * np.cos(t)
        m |= (U / toe_w) ** 2 + (V / toe_h) ** 2 < 1
    return m


def paw(s, rot, dx, dy, pad_w, pad_h, toe_w, toe_h, toe_r, toe_a, toe_in, line=0.0):
    y, x = grid(256, 256, k.SS)
    m = _paw(np.zeros(x.shape, bool), y, x, 128 + dx, 128 + dy, s, rot, pad_w, pad_h, toe_w, toe_h, toe_r, toe_a, toe_in)
    return _edge_of(m, line) if line > 0 else down(m.astype(float), k.SS)


def paws(s, rot1, x1, y1, rot2, x2, y2, pad_w, pad_h, toe_w, toe_h, toe_r, toe_a, toe_in, line=0.0):
    """Two paw prints of one shape at (x1, y1) and (x2, y2), each turned its own way."""
    y, x = grid(256, 256, k.SS)
    m = np.zeros(x.shape, bool)
    for cx, cy, rt in ((x1, y1, rot1), (x2, y2, rot2)):
        m = _paw(m, y, x, cx, cy, s, rt, pad_w, pad_h, toe_w, toe_h, toe_r, toe_a, toe_in)
    return _edge_of(m, line) if line > 0 else down(m.astype(float), k.SS)


def notes(heads, hx, hy, ha, hb, tilt, gap, stem, sw, flag, fw, fl, beam_t, beam_dy):
    """Music notes: `heads` (1 or 2) oval heads `ha` by `hb` turned `tilt`, the first at (hx, hy) and the
    next `gap` to its right `beam_dy` higher; stems `stem` tall and `sw` wide; one note gets a flag
    `fl` long and `fw` thick, two get a beam `beam_t` thick."""
    y, x = grid(256, 256, k.SS)
    m = np.zeros(x.shape, bool)
    c, s = np.cos(np.radians(tilt)), np.sin(np.radians(tilt))
    tops = []
    for i in range(int(heads)):
        cx, cy = hx + i * gap, hy - i * beam_dy
        U, V = (x - cx) * c + (y - cy) * s, -(x - cx) * s + (y - cy) * c
        m |= (U / ha) ** 2 + (V / hb) ** 2 < 1
        sx = cx + ha * 0.92 - sw / 2
        m |= (np.abs(x - sx) < sw / 2) & (y < cy) & (y > cy - stem)
        tops.append((sx, cy - stem))
    if int(heads) == 1:
        sx, sy = tops[0]
        t = np.clip((y - sy) / max(fl, 1), 0, 1)
        cxl = sx + flag * np.sin(np.pi * t * 0.8)
        m |= (y > sy) & (y < sy + fl) & (x > sx) & (x < cxl + sw / 2) & (x > cxl - fw * (1 - t))
    else:
        (ax, ay), (bx, by) = tops[0], tops[-1]
        yy = ay + (x - ax) * (by - ay) / max(bx - ax, 1)
        m |= (x > ax - sw / 2) & (x < bx + sw / 2) & (y > yy) & (y < yy + beam_t)
    return down(m.astype(float), k.SS)


def gem(tw, gw, y0, y1, y2, lw, f, g, style):
    """A cut gem from the side: a table `2 tw` wide at `y0`, the girdle `2 gw` wide at `y1`, the point
    at `y2`; facet lines `lw` wide (crown lines at `f` of the table, pavilion lines from `g` of the
    girdle), white on a filled gem (style 0) or black lines (style 1)."""
    body = [np.array([(128 - tw, y0), (128 + tw, y0), (128 + gw, y1), (128, y2), (128 - gw, y1)])]
    facets = [np.array([(128 - gw, y1), (128 + gw, y1)])]
    for sg in (-1, 1):
        facets.append(np.array([(128 + sg * tw * f, y0), (128 + sg * gw * 0.5, y1)]))
        facets.append(np.array([(128 + sg * gw * g, y1), (128, y2)]))
    facets.append(np.array([(128, y0), (128 - gw * 0.5, y1)]) if f < 0 else np.array([(128 - tw * f, y0), (128 - gw * 0.5, y1)]))
    lines = k.line(facets, lw, closed=False)
    if style < 0.5:
        return np.clip(k.fill(body) - lines, 0, 1)
    return np.maximum(k.line(body, lw), lines * k.fill(body, 1.0))


def gem_top(R, rt, rs, lw, rot, style):
    """A cut gem from above: an octagon `R` round, its table `rt` round and a star between at `rs`,
    the facets as lines `lw` wide (white on filled for style 0, black lines for style 1)."""
    outer = k.regular(8, R, rot)
    table = k.regular(8, rt, rot + 22.5)
    starp = k.star(8, rs, rt, rot)
    lines = k.line([outer, table, starp], lw)
    spokes = [np.array([outer[i], table[i]]) for i in range(8)]
    lines = np.maximum(lines, k.line(spokes, lw, closed=False))
    if style < 0.5:
        return np.clip(k.fill([outer]) - lines * k.fill([outer], -lw), 0, 1)
    return lines


def web(n, R, rings, sag, w, rot, r0):
    """A spider web: `n` threads out to `R` and `rings` rings between `r0` and `R`, each sagging
    `sag` of its radius toward the middle between two threads; lines `w` wide."""
    n, rings = max(int(n), 3), max(int(rings), 1)
    a0 = np.radians(rot) + 2 * np.pi * np.arange(n) / n
    lines = [np.array([(128, 128), (128 + R * np.sin(a), 128 - R * np.cos(a))]) for a in a0]
    t = np.radians(rot) + 2 * np.pi * np.arange(n * 8) / (n * 8)
    dip = 1 - sag * np.sin(np.pi * ((t - np.radians(rot)) * n / (2 * np.pi) % 1.0))
    for i in range(rings):
        r = r0 + (R - r0) * i / max(rings - 1, 1)
        lines.append(np.stack([128 + r * dip * np.sin(t), 128 - r * dip * np.cos(t)], 1))
    return np.maximum(k.line(lines[:n], w, closed=False), k.line(lines[n:], w))


def _pinwheel_mask(n, R, kk, span, rot, hub, stick_w, stick_len, dx, dy):
    """`n` blades, each from the middle out to a tip `R` away and back by a corner `kk R` away
    `span` degrees on; a hub `hub` round and a stick `stick_w` wide hanging `stick_len` down."""
    y, x = grid(256, 256, k.SS)
    cx, cy = 128 + dx, 128 + dy
    polys = []
    for i in range(max(int(n), 2)):
        a = np.radians(rot) + 2 * np.pi * i / max(int(n), 2)
        b = a + np.radians(span)
        polys.append(np.array([(cx, cy), (cx + R * np.sin(a), cy - R * np.cos(a)), (cx + kk * R * np.sin(b), cy - kk * R * np.cos(b))]))
    m = k.union(*[k.inside([p]) for p in polys])
    m |= np.hypot(x - cx, y - cy) < hub
    m |= (np.abs(x - cx) < stick_w / 2) & (y > cy) & (y < cy + stick_len)
    return m


def pinwheel(n, R, kk, span, rot, hub, stick_w, stick_len, dx, dy, line=0.0):
    m = _pinwheel_mask(n, R, kk, span, rot, hub, stick_w, stick_len, dx, dy)
    return _edge_of(m, line) if line > 0 else down(m.astype(float), k.SS)


def waterwheel(R, rim, inner, spokes, spoke_w, pads, pad_l, pad_w, hub, rot, line=0.0):
    """A water wheel: a rim `rim` thick at `R`, an inner ring `inner` in, `spokes` bars, `pads`
    paddles `pad_l` long and `pad_w` wide standing out of the rim, and a hub."""
    y, x = grid(256, 256, k.SS)
    X, Y = x - 128, y - 128
    r = np.hypot(X, Y)
    m = (r < R) & (r > R - rim)
    if inner > 0:
        m |= (r < R - inner) & (r > R - inner - rim * 0.6)
    m |= r < hub
    for i in range(max(int(spokes), 0)):
        t = np.radians(rot) + np.pi * i / max(int(spokes), 1)
        m |= (np.abs(X * np.cos(t) + Y * np.sin(t)) < spoke_w / 2) & (r < R)
    for i in range(max(int(pads), 0)):
        t = np.radians(rot) + 2 * np.pi * (i + 0.5) / max(int(pads), 1)
        along = X * np.sin(t) - Y * np.cos(t)
        m |= (np.abs(X * np.cos(t) + Y * np.sin(t)) < pad_w / 2) & (along > R - rim) & (along < R + pad_l)
    return _edge_of(m, line) if line > 0 else down(m.astype(float), k.SS)


def _wings_mask(rot, dy, body_w, body_l, head, wings):
    """A body `body_l` long and `body_w` wide, a head, and wings given as (along, a, b, angle):
    ellipses fixed `along` down the body, `a` long, `b` wide, `angle` degrees off the body,
    mirrored on both sides."""
    y, x = grid(256, 256, k.SS)
    c, s = np.cos(np.radians(rot)), np.sin(np.radians(rot))
    X, Y = (x - 128) * c + (y - 128 - dy) * s, -(x - 128) * s + (y - 128 - dy) * c
    top = -body_l / 2
    m = (np.abs(X) < body_w / 2) & (Y > top) & (Y < -top)
    m |= np.hypot(X, Y - top) < head
    for along, a, b, ang in wings:
        for sg in (1, -1):
            t = np.radians(ang)
            ex, ey = sg * a * np.cos(t), top + along - a * np.sin(t)
            U = (sg * X - a * np.cos(t)) * np.cos(t) - (Y - ey) * np.sin(t) * -1
            V = -(sg * X - a * np.cos(t)) * np.sin(t) * -1 + (Y - ey) * np.cos(t)
            m |= (U / a) ** 2 + (V / b) ** 2 < 1
    return m


def dragonfly(rot, dy, body_w, body_l, head, f_at, f_a, f_b, f_ang, r_at, r_a, r_b, r_ang, line=0.0):
    m = _wings_mask(rot, dy, body_w, body_l, head, [(f_at, f_a, f_b, f_ang), (r_at, r_a, r_b, r_ang)])
    return _edge_of(m, line) if line > 0 else down(m.astype(float), k.SS)


def butterfly(rot, dy, body_w, body_l, head, u_at, u_a, u_b, u_ang, l_at, l_a, l_b, l_ang, tail, tail_w):
    """A butterfly: big upper wings, smaller lower wings, each lower wing with a tail `tail` long."""
    m = _wings_mask(rot, dy, body_w, body_l, head, [(u_at, u_a, u_b, u_ang), (l_at, l_a, l_b, l_ang)])
    v = down(m.astype(float), k.SS)
    if tail > 0:
        segs = []
        t = np.radians(l_ang)
        for sg in (1, -1):
            bx, by = sg * 1.9 * l_a * np.cos(t), -body_l / 2 + l_at - 1.9 * l_a * np.sin(t)
            segs.append(place(np.array([(bx, by), (bx * 1.05, by + tail)]), rot, dy))
        v = np.maximum(v, k.line(segs, tail_w, closed=False))
    return v


def place(p, rot, dy):
    c, s = np.cos(np.radians(rot)), np.sin(np.radians(rot))
    return np.stack([128 + p[:, 0] * c - p[:, 1] * s, 128 + dy + p[:, 0] * s + p[:, 1] * c], 1)


def grass(n, bx, by, length, spread, drop, bend, bw, alt):
    """A tuft of `n` blades from (bx, by), fanned over `spread` degrees, the outer ones `drop`
    shorter, every other one `alt` shorter, each bending `bend` degrees outward and tapering from
    `bw` wide to a point."""
    n = max(int(n), 1)
    polys = []
    for i in range(n):
        f = (i / (n - 1) - 0.5) * 2 if n > 1 else 0.0
        a = np.radians(f * spread / 2)
        L = length * (1 - drop * f * f) * (1 - alt * (i % 2))
        s = np.linspace(0, 1, 40)
        ang = a + np.radians(bend) * f * s * s
        ds = L / 39
        px = bx + np.concatenate([[0], np.cumsum(np.sin(ang[:-1]) * ds)])
        py = by - np.concatenate([[0], np.cumsum(np.cos(ang[:-1]) * ds)])
        hw = bw / 2 * (1 - s)
        nx, ny = np.cos(ang), np.sin(ang)
        left = np.stack([px - nx * hw, py - ny * hw], 1)
        right = np.stack([px + nx * hw, py + ny * hw], 1)[::-1]
        polys.append(np.concatenate([left, right]))
    return down(k.union(*[k.inside([p]) for p in polys]).astype(float), k.SS)

D = 'stamp-detailed'
M = 'pattern-mono'
PICTURES = [
    Picture('a07edef672b68c8f1c3b270912e85368', 'stamp-flare.png', M, D, lambda: np.round(flare(121.0, 32.438, 2.875, 1.4, -0.259, 40.0, 0.65) * 63.75) / 63.75),
    Picture('9b92169173b552086d3c36dd13ac6460', 'stamp-leaf-c.png', M, D, lambda: leaf(191.675, 81.0, -85.5, -0.085, -0.005, 2.31, -0.28)),
    Picture('f5cb17875187c7df5e0f7b0a20dce3ce', 'stamp-flower-b.png', M, D, lambda: flower(5, 77.0, 48.812, 37.625, -0.015, 41.25, 0.0)),
    Picture('d647b4661b10f8656edee47e917f7ee0', 'stamp-flower-d.png', M, D, lambda: flower(5, 69.375, 52.5, 52.25, 0.03, 35.0, 1.95)),
    Picture('07d57e80887155544c25ba62a5dc07ed', 'stamp-flower-e.png', M, D, lambda: flower(5, 67.5, 42.5, 50.35, 0.0, 36.0, 0.0)),
    Picture('63717cb1da851dc423b522890570d493', 'stamp-flower-c.png', M, D, lambda: lobed_flower(n=8, r0=86.4, amp=39.6, p=0.131, rot=-0.12, notch=4.26, notch_w=0.866, centre=23.1, gap=0.0, sep=1.585)),
    Picture('9501b8c3aebac2e6dc779cf9827988a4', 'stamp-leaf-b.png', M, D, lambda: leaf_full(length=118.25, width=10.5, rot=88.312, dx=0.013, dy=0.02, tip=2.775, base=0.22, vein=0.0, stem=15.938, stem_w=119.438)),
    Picture('a8e0bfb2dc53fdf6416d84fa1f56fe13', 'stamp-gear-a.png', M, D, lambda: gear(n=12, r_root=125.0, r_tip=123.525, duty=0.855, slope=0.1, rot=0.015, hole=29.688)),
    Picture('c11bea9ae0869219282e3b070547d459', 'stamp-gear-b.png', M, D, lambda: spoked_gear(n=11, r_root=110.0, r_tip=125.05, duty=0.89, slope=0.583, rot=-0.04, rim=23.25, spokes=0, spoke_w=14.0, hub=31.5, hole=20.55)),
    Picture('3decf78b9ca708c0192b5e28699edf51', 'stamp-crown-a.png', M, D, lambda: crown(n=6, hw=74.375, hw_top=105.0, yb=200.0, band_h=64.0, ht=47.25, valley=73.5, mid=14.25, br=0.0, sep=0.0)),
    Picture('4e6dfff329e5c20a664b28e3ccd94c57', 'stamp-crown-b.png', M, D, lambda: crown(n=7, hw=68.0, hw_top=100.0, yb=217.5, band_h=49.5, ht=54.0, valley=37.0, mid=-42.625, br=1.0, sep=0.0)),
    Picture('d5d5d6c3aab6302a60c2b1a2fb321a76', 'stamp-snowflake-a.png', M, D, lambda: snowflake(arm=132.0, w=16.8, f1=0.45, l1=42.0, f2=0.709, l2=27.65, f3=0.25, l3=0.0, wb=11.7, ang=60.0, hub=20.0, rot=0.0)),
    Picture('1f3835f439ae5c245a71ed2d2c6d93ca', 'stamp-snowflake-b.png', M, D, lambda: snowflake(arm=96.0, w=16.8, f1=0.495, l1=30.0, f2=0.709, l2=34.65, f3=0.297, l3=27.188, wb=10.2, ang=63.0, hub=18.75, rot=0.01)),
    Picture('4870b5dca03149179c182468c70d8953', 'stamp-note.png', M, D, lambda: notes(heads=1, gap=0, beam_t=0, beam_dy=0, hx=103.5, hy=190.0, ha=28.5, hb=12.963, tilt=-30.75, stem=130.0, sw=3.937, flag=55.125, fw=64.0, fl=82.0)),
    Picture('a9296442adef24c61afbb1d5c57afd0e', 'stamp-notes.png', M, D, lambda: notes(heads=2, flag=0, fw=0, fl=0, hx=90.0, hy=200.0, ha=19.8, hb=16.0, tilt=-46.75, gap=88.75, stem=120.0, sw=3.5, beam_t=26.75, beam_dy=20.5)),
    Picture('847279c9fc9b8cbddfcbd55359901ba6', 'stamp-water-wheel.png', M, D, lambda: waterwheel(R=105.0, rim=72.5, inner=40.0, spokes=0, spoke_w=12.0, pads=10, pad_l=14.4, pad_w=76.0, hub=0.0, rot=0.007)),
    Picture('1a95caff8199fc8e7af392d71ebcf5ed', 'stamp-dragonfly.png', M, D, lambda: dragonfly(rot=-0.005, dy=0.213, body_w=27.5, body_l=130.0, head=14.1, f_at=44.5, f_a=57.0, f_b=12.95, f_ang=11.25, r_at=51.0, r_a=53.625, r_b=13.65, r_ang=-8.0)),
]
