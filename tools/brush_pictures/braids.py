"""Braids and ropes in red: discs of diagonal stripes in two colours (a stamp row reads as a braided
cord), lengths of braid whose curved, pointed strands lie over each other, lined with thin hairs
(red, or pale ringed in red), and strips of net crossed by thin cords."""
import numpy as np

from colour_kit import S, edge, finish, flat, red, xy


def disc(cx=128.0, cy=128.0, r=110.0, angle=45.0, period=40.0, duty=0.5, phase=0.0, ag=0.0, ab=0.0, br=1.0,
         bg=1.0, bb=1.0, shade=0.3, spokes=0, ring=30.0, twist=0.0):
    """A disc of stripes: colour A is red with `ag`, `ab` of green and blue; colour B is (br, bg, bb).
    With `spokes`, the stripes run out from the middle instead, each ring `ring` wide turned on by
    `twist` of a spoke."""
    y, x = xy()
    dx, dy = x - cx, y - cy
    rho = np.hypot(dx, dy)
    along = (dx * np.cos(np.radians(angle)) + dy * np.sin(np.radians(angle))) / max(period, 2) + phase
    if spokes:
        turn = (np.arctan2(dy, dx) + np.radians(angle)) / (2 * np.pi) * spokes
        along = turn + phase + twist * np.floor(rho / max(ring, 2))
    b = (along % 1.0) > np.clip(duty, 0, 1)
    rgb = np.where(b[..., None], np.array([br, bg, bb]), np.array([1.0, ag, ab]))
    rim = 1 - np.clip(shade, 0, 1) * np.clip(rho / max(r, 1), 0, 1) ** 4
    return finish([(np.clip(rgb * rim[..., None], 0, 1), edge(r - rho))])


def lobe(y, x, cx, cy, a, b, tilt, bend, point):
    """A curved, pointed strand: along `u` it reaches `a` each side, across it is `b` thick each
    side, thinning as (1 - (u/a)^2)^`point`, its middle line bowed by `bend`. Returns the distance
    inside it (pixels) and where across it a point lies (-1 to 1)."""
    t = np.radians(tilt)
    u = (x - cx) * np.cos(t) + (y - cy) * np.sin(t)
    v = -(x - cx) * np.sin(t) + (y - cy) * np.cos(t)
    s = np.clip(u / max(a, 1), -1, 1)
    v = v - bend * b * (s * s - 0.5)
    half = b * np.clip(1 - s * s, 0, 1) ** max(point, 0.05)
    inside = np.minimum(half - np.abs(v), (max(a, 1) - np.abs(u)) * 0.5)
    return inside, v / np.maximum(half, 1e-3)


def plait(n=2, fade=250.0, fade_w=30.0, fill=1.0, fill_white=1.0, line=1.0, line_white=0.0, ow=3.0,
          hairs=5, hw=0.7, hair_a=0.6, **kw):
    """One length of a braid: `n` strands laid over each other (the last on top), each strand `i`
    a curved pointed lobe from its numbers `xi, yi, ai, bi, ti, ki, pi` (place, length, thickness,
    tilt, bow, point), filled and ringed, with `hairs` thin lines running along it; the right end
    fades out from `fade` over `fade_w` pixels so lengths join."""
    y, x = xy()
    fill_c, line_c = np.array(red(fill, fill_white)), np.array(red(line, line_white))
    keep = np.clip((fade - x) / max(fade_w, 1), 0, 1)
    layers = []
    for i in range(1, int(n) + 1):
        g = {k: float(kw.get(f'{k}{i}', d)) for k, d in
             (('x', 128.0), ('y', 128.0), ('a', 100.0), ('b', 40.0), ('t', 0.0), ('k', 0.0), ('p', 0.7))}
        inside, across = lobe(y, x, g['x'], g['y'], g['a'], g['b'], g['t'], g['k'], g['p'])
        ink = edge(ow - inside)
        if hairs and hair_a > 0:
            lv = across * hairs + 0.37 * i
            dist = np.abs(lv - np.round(lv)) * g['b'] / max(hairs, 1)
            ink = np.maximum(ink, hair_a * edge(hw / 2 - dist) * np.clip(inside / max(ow * 2, 1), 0, 1))
        rgb = fill_c + (line_c - fill_c) * ink[..., None]
        layers.append((rgb, edge(inside) * keep))
    return finish(layers)


def net(cy=128.0, n=4, gap=26.0, rx0=78.0, rx1=178.0, lx0=12.0, lx1=244.0, th=3.0, taper=1.0,
        rect_white=1.0, level=1.0):
    """A strip of net: a pale band from the first strand to the last, crossed by `n` thin red cords
    `gap` apart that thin to points at both ends."""
    y, x = xy()
    top = cy - (n - 1) / 2 * gap
    band = np.minimum(np.minimum(x - rx0, rx1 - x), np.minimum(y - top, top + (n - 1) * gap - y))
    layers = [flat(band, red(1.0, rect_white))]
    mid, half = (lx0 + lx1) / 2, max((lx1 - lx0) / 2, 1)
    w = th * np.clip(1 - ((x - mid) / half) ** 2, 0, 1) ** max(taper, 0.05)
    for j in range(int(n)):
        layers.append(flat(w - np.abs(y - top - j * gap), red(level)))
    return finish(layers)


PICTURES = [
    S('6d5cc780abec18c9b65d90cd0de5f513', 'braid-3-line.png', 'braid', plait, fill_white=0.85, line_white=0.04, ow=3.3, hw=0.5, hair_a=0.3, x1=131.22, y1=165.0, a1=95.76, b1=65.0, t1=27.37, k1=0.03, p1=0.51, x2=127.5, y2=109.25, a2=97.75, b2=58.0, t2=14.2, k2=0.34, p2=0.87),
    S('6d9d308cc9c6e938449720b746d7ce47', 'braid-3.png', 'braid', plait, fill_white=0.0, line=0.0, ow=3.3, hair_a=0.3, x1=131.22, y1=165.0, a1=95.76, b1=65.0, t1=27.37, k1=0.04, p1=0.51, x2=127.5, y2=109.25, a2=97.75, b2=58.0, t2=14.2, k2=0.34, p2=0.87),
    S('06fe3bdc56735dd5ccb3c8cf69fc104b', 'braid-4.png', 'braid', plait, n=3, fill_white=0.0, line=0.0, ow=1.48, hair_a=0.31, x1=105.0, y1=150.0, a1=90.0, b1=57.5, t1=2.12, k1=-0.09, p1=0.78, x2=105.0, y2=100.0, a2=80.75, b2=45.0, t2=-18.62, k2=-0.04, p2=1.0, x3=75.97, y3=125.0, a3=60.56, b3=30.0, t3=13.31, k3=-0.27, p3=0.83),
    S('71f9a1987e2f8b6aef178b1388e766f9', 'braid-4-line.png', 'braid', plait, n=3, fill_white=0.85, line_white=0.3, ow=1.51, hw=0.54, hair_a=0.31, x1=105.0, y1=150.0, a1=90.0, b1=57.5, t1=2.12, k1=-0.08, p1=0.79, x2=105.0, y2=100.0, a2=80.75, b2=45.0, t2=-18.97, k2=-0.04, p2=1.04, x3=75.97, y3=125.0, a3=60.56, b3=30.0, t3=13.31, k3=-0.27, p3=0.83),
    S('4f593cc2b0dc734568de3d864802d664', 'braid-disc-1.png', 'braid', disc, r=110.53, angle=0.0, period=73.92, duty=0.31, phase=0.31, br=1.16, bg=0.81, bb=0.0, shade=0.0, spokes=8, ring=30.56, twist=0.25),
    S('4ea03de8e9194e572b1dc075192e2b60', 'braid-disc-2.png', 'braid', disc, angle=0.0, phase=0.25, ag=0.03, bg=0.96, bb=0.8, shade=0.0, spokes=8, ring=28.75, twist=0.25),
    S('bf8386a54e07372108831c396b184bf9', 'braid-disc-3.png', 'braid', disc, bb=0.8, shade=0.0, angle=0.0, ring=30.0, spokes=8, phase=0.25, twist=0.0),
    S('234ec7f0f0b98038ea14b888809e49db', 'braid-disc-4.png', 'braid', disc, angle=0.0, phase=0.25, ag=0.03, br=0.57, bg=0.96, bb=0.0, shade=0.0, spokes=8, ring=28.75, twist=0.25),
    S('c48aae62a374f70230533d3da28a971b', 'braid-disc-5.png', 'braid', disc, shade=0.0, angle=0.0, ring=30.0, spokes=8, phase=0.25, twist=0.0),
    S('9d9fc539661e7f125026d941068e689a', 'rope-1.png', 'braid', net, cy=130.0, gap=26.5),
    S('38ae57d653182daeba0987ca112ed1bc', 'rope-2.png', 'braid', net, cy=127.5, n=8, gap=25.6),
]
