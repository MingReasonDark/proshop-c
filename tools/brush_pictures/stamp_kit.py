"""Vector tools for the stamp pictures: outlines as lists of points (x, y in pixels), filled by the
even-odd rule or stroked as lines, at 4 samples a pixel and averaged back so every edge is smooth.
Shapes are made of a few numbers each: regular polygons, stars, circles, curves from a formula."""
import math

import numpy as np

from common import down, grid

SS = 4


def regular(n, r, rot=0.0, cx=128.0, cy=128.0):
    """Corners of a regular `n`-gon of radius `r`, the first at `rot` degrees from straight up."""
    a = np.radians(rot) + 2 * np.pi * np.arange(n) / n
    return np.stack([cx + r * np.sin(a), cy - r * np.cos(a)], 1)


def star(n, r_out, r_in, rot=0.0, cx=128.0, cy=128.0):
    """Corners of an `n`-point star: tips at `r_out`, notches at `r_in`, the first tip at `rot`."""
    a = np.radians(rot) + np.pi * np.arange(2 * n) / n
    r = np.where(np.arange(2 * n) % 2 == 0, r_out, r_in)
    return np.stack([cx + r * np.sin(a), cy - r * np.cos(a)], 1)


def circle(r, cx=128.0, cy=128.0, n=0):
    """A circle as a closed outline of `n` points (enough for a smooth edge if 0)."""
    n = n or max(32, int(2 * np.pi * r / 1.5))
    a = 2 * np.pi * np.arange(n) / n
    return np.stack([cx + r * np.sin(a), cy - r * np.cos(a)], 1)


def curve(fx, fy, n=720, t0=0.0, t1=2 * np.pi):
    """Points of a curve given by two functions of t over [t0, t1)."""
    t = np.linspace(t0, t1, n, endpoint=False)
    return np.stack([fx(t), fy(t)], 1)


def place(pts, sx=1.0, sy=None, rot=0.0, dx=0.0, dy=0.0, cx=128.0, cy=128.0):
    """Points scaled about (cx, cy), turned `rot` degrees clockwise, then moved by (dx, dy)."""
    sy = sx if sy is None else sy
    p = np.asarray(pts, float) - (cx, cy)
    p = p * (sx, sy)
    c, s = math.cos(math.radians(rot)), math.sin(math.radians(rot))
    p = np.stack([p[:, 0] * c - p[:, 1] * s, p[:, 0] * s + p[:, 1] * c], 1)
    return p + (cx + dx, cy + dy)


def inside(polys, h=256, w=256, ss=None):
    """Where the outlines enclose (even-odd: an outline inside another cuts a hole), at `ss`
    samples a pixel."""
    ss = ss or SS
    H, W = h * ss, w * ss
    ys = ((np.arange(H) + 0.5) / ss)[:, None]
    acc = np.zeros((H, W + 1), np.int32)
    for pts in polys:
        p = np.asarray(pts, float)
        q = np.roll(p, -1, axis=0)
        x0, y0, x1, y1 = p[:, 0], p[:, 1], q[:, 0], q[:, 1]
        cross = ((y0 <= ys) & (ys < y1)) | ((y1 <= ys) & (ys < y0))
        t = (ys - y0) / np.where(y1 == y0, 1, y1 - y0)
        x = x0 + t * (x1 - x0)
        col = np.clip(np.ceil(x * ss - 0.5), 0, W).astype(np.int64)
        row = np.broadcast_to(np.arange(H)[:, None], col.shape)
        np.add.at(acc, (row[cross], col[cross]), 1)
    return (np.cumsum(acc, axis=1)[:, :W] % 2) == 1


def union(*masks):
    out = masks[0].copy()
    for m in masks[1:]:
        out |= m
    return out


def edge_distance(polys, band, h=256, w=256, ss=None, closed=True):
    """Distance in pixels from each sample to the nearest outline segment, up to `band`."""
    ss = ss or SS
    H, W = h * ss, w * ss
    d2 = np.full((H, W), float(band) ** 2)
    for pts in polys:
        p = np.asarray(pts, float)
        q = np.roll(p, -1, axis=0)
        if not closed:
            p, q = p[:-1], q[:-1]
        for (ax, ay), (bx, by) in zip(p, q):
            i0 = max(0, int((min(ay, by) - band) * ss))
            i1 = min(H, int((max(ay, by) + band) * ss) + 2)
            j0 = max(0, int((min(ax, bx) - band) * ss))
            j1 = min(W, int((max(ax, bx) + band) * ss) + 2)
            if i0 >= i1 or j0 >= j1:
                continue
            y = ((np.arange(i0, i1) + 0.5) / ss)[:, None]
            x = ((np.arange(j0, j1) + 0.5) / ss)[None, :]
            ex, ey = bx - ax, by - ay
            ll = ex * ex + ey * ey
            t = np.clip(((x - ax) * ex + (y - ay) * ey) / (ll if ll > 0 else 1), 0, 1)
            dd = (x - ax - ex * t) ** 2 + (y - ay - ey * t) ** 2
            np.minimum(d2[i0:i1, j0:j1], dd, out=d2[i0:i1, j0:j1])
    return np.sqrt(d2)


def signed(polys, band, h=256, w=256, ss=None):
    """Signed distance to the outlines (negative inside), good out to `band` pixels."""
    d = edge_distance(polys, band, h, w, ss)
    return np.where(inside(polys, h, w, ss), -d, d)


def fill(polys, grow=0.0, h=256, w=256):
    """The outlines filled, grown outward by `grow` pixels (negative shrinks), as coverage."""
    if grow == 0:
        return down(inside(polys, h, w).astype(float), SS)
    sd = signed(polys, abs(grow) + 1, h, w)
    return down((sd < grow).astype(float), SS)


def line(polys, width, closed=True, h=256, w=256):
    """The outlines drawn as lines `width` pixels wide, as coverage."""
    d = edge_distance(polys, width / 2 + 1, h, w, SS, closed)
    return down((d < width / 2).astype(float), SS)


def outline_of(polys, width, h=256, w=256):
    """A line `width` wide drawn just inside the outlines' edge."""
    sd = signed(polys, width + 1, h, w)
    return down(((sd < 0) & (sd > -width)).astype(float), SS)


def ring(r, width, cx=128.0, cy=128.0, h=256, w=256):
    """A circle's line, `width` wide, centred on radius `r`."""
    y, x = grid(h, w, SS)
    d = np.abs(np.hypot(x - cx, y - cy) - r)
    return down((d < width / 2).astype(float), SS)


def disc(r, cx=128.0, cy=128.0, h=256, w=256):
    y, x = grid(h, w, SS)
    return down((np.hypot(x - cx, y - cy) < r).astype(float), SS)


def convex_depth(pts, h=256, w=256, ss=None):
    """How far inside a convex outline each sample is, in pixels (negative outside)."""
    ss = ss or SS
    y, x = grid(h, w, ss)
    p = np.asarray(pts, float)
    q = np.roll(p, -1, axis=0)
    depth = np.full(x.shape, np.inf)
    sign = 1.0 if _area(p) > 0 else -1.0
    for (ax, ay), (bx, by) in zip(p, q):
        ex, ey = bx - ax, by - ay
        ll = math.hypot(ex, ey)
        depth = np.minimum(depth, sign * ((x - ax) * ey - (y - ay) * ex) / ll * -1)
    return depth


def _area(p):
    q = np.roll(p, -1, axis=0)
    return 0.5 * float((p[:, 0] * q[:, 1] - q[:, 0] * p[:, 1]).sum())


def fillet(pts, radii, n_arc=24):
    """The outline with each corner rounded by an arc of its radius (one number for all, or one
    a corner), the arc meeting both edges along them."""
    p = np.asarray(pts, float)
    radii = np.broadcast_to(np.asarray(radii, float), (len(p),))
    out = []
    for i, v in enumerate(p):
        a, b = p[i - 1], p[(i + 1) % len(p)]
        u1 = (a - v) / np.hypot(*(a - v))
        u2 = (b - v) / np.hypot(*(b - v))
        half = math.acos(float(np.clip(u1 @ u2, -1, 1))) / 2
        rho = radii[i]
        if rho <= 0 or half < 1e-3:
            out.append(v)
            continue
        bis = (u1 + u2) / np.hypot(*(u1 + u2))
        c = v + bis * rho / math.sin(half)
        t1, t2 = v + u1 * rho / math.tan(half), v + u2 * rho / math.tan(half)
        a1, a2 = math.atan2(*(t1 - c)[::-1]), math.atan2(*(t2 - c)[::-1])
        da = (a2 - a1 + math.pi) % (2 * math.pi) - math.pi
        for s in np.linspace(0, 1, n_arc):
            out.append(c + rho * np.array([math.cos(a1 + da * s), math.sin(a1 + da * s)]))
    return np.array(out)
