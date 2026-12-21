"""Sparkles and glows in red: a white-hot core fading through pink to red, four long rays (and four
short ones between them) and a soft halo; a glowing heart of the same light."""
import numpy as np

from colour_kit import S, edge, finish, xy


def light(cov, hot):
    """Coverage and a hot (white) share as one straight RGBA layer list."""
    hot = np.clip(hot, 0, 1)
    rgb = np.stack([np.ones_like(hot), hot, hot], axis=-1)
    return [(rgb, np.clip(cov, 0, 1))]


def star(cx=128.0, cy=128.0, length=110.0, w=4.0, power=2.0, diag=0.4, angle=0.0, halo=30.0, halo_a=0.5,
         core=12.0, heat=1.0):
    y, x = xy()
    dx, dy = x - cx, y - cy
    r = np.hypot(dx, dy)
    th = np.arctan2(dy, dx) - np.radians(angle)
    rays = np.zeros_like(r)
    for k in range(8):
        a = th - k * np.pi / 4
        along, across = r * np.cos(a), np.abs(r * np.sin(a))
        reach, amp = (length, 1.0) if k % 2 == 0 else (length * diag, 1.0)
        if reach < 1:
            continue
        fade = np.clip(1 - along / reach, 0, 1) ** power * (along > 0)
        rays = np.maximum(rays, amp * fade * np.exp(-(across / np.maximum(w * (0.3 + fade), 0.3)) ** 2))
    cov = np.maximum(rays, halo_a * np.exp(-(r / max(halo, 1)) ** 2))
    cov = np.maximum(cov, np.exp(-(r / max(core, 1)) ** 4))
    return finish(light(cov, heat * np.exp(-(r / max(core * 1.6, 1)) ** 2) + 0.3 * rays * heat))


def heart(cx=128.0, cy=131.0, s=5.2, notch=1.0, angle=0.0, glow=12.0, power=1.5, glow_a=0.9, rim=3.0,
          hot=1.0):
    """A white-hot heart with a red glow: the heart curve (x = 16 sin^3 t, y = 13 cos t - 5 cos 2t -
    2 cos 3t - cos 4t, `notch` deepening the dip between the lobes) `s` pixels a unit; inside where a
    ray from a point within it meets the curve further out, the distance to the nearest curve point."""
    y, x = xy()
    t = np.linspace(-np.pi, np.pi, 541)[:-1]
    hx = 16 * np.sin(t) ** 3
    hy = 13 * np.cos(t) - 5 * notch * np.cos(2 * t) - 2 * np.cos(3 * t) - np.cos(4 * t) + 2
    order = np.argsort(np.arctan2(hy, hx))
    th_b, r_b = np.arctan2(hy, hx)[order], np.hypot(hx, hy)[order]
    c, n = np.cos(np.radians(angle)), np.sin(np.radians(angle))
    u0, v0 = (x - cx) / s, -(y - cy) / s
    u, v = u0 * c - v0 * n, u0 * n + v0 * c
    rb = np.interp(np.arctan2(v, u), th_b, r_b, period=2 * np.pi)
    uf, vf = u.astype(np.float32).ravel(), v.astype(np.float32).ravel()
    near = np.full(uf.shape, np.inf, np.float32)
    for i in range(0, len(t), 60):
        bx, by = hx[i:i + 60, None].astype(np.float32), hy[i:i + 60, None].astype(np.float32)
        near = np.minimum(near, ((uf - bx) ** 2 + (vf - by) ** 2).min(axis=0))
    inside = np.sqrt(near).reshape(u.shape) * s * np.where(np.hypot(u, v) < rb, 1, -1)
    body = edge(inside)
    halo = glow_a * np.exp(-(np.maximum(-inside, 0) / max(glow, 0.5)) ** max(power, 0.3))
    hot_share = hot * np.clip(inside / max(rim, 0.3), 0, 1)
    return finish(light(np.maximum(body, halo), hot_share))


def glow(cx=128.0, cy=128.0, r=40.0, power=2.0, core=10.0, heat=1.0):
    y, x = xy()
    d = np.hypot(x - cx, y - cy)
    cov = np.exp(-(d / max(r, 1)) ** power)
    return finish(light(cov, heat * np.exp(-(d / max(core, 1)) ** 2)))


PICTURES = [
    S('0e48fff3c12a780042da19c42878e781', 'sparkle-heart.png', 'sparkle', heart, cx=124.99, cy=138.69, s=5.45, notch=0.97, angle=3.75, glow=17.95, power=2.17, glow_a=1.0, rim=1.05, hot=1.72),
    S('f3d0b5f0a84bdf83f9306cebad523524', 'sparkle-1.png', 'sparkle', star),
    S('91bcb0ac6a318a515c0f021d77859235', 'sparkle-2.png', 'sparkle', star),
    S('85023075faa6bb83af5370398f35b358', 'sparkle-3.png', 'sparkle', star),
    S('97dd6128bb559bbb36cb7b2e04ae0866', 'sparkle-4.png', 'sparkle', star),
    S('05c5ea690952bf3334461497c9430aff', 'sparkle-5.png', 'sparkle', star),
    S('0fdc003b1329d196814193f94d09df58', 'sparkle-6.png', 'sparkle', star),
    S('d7305ae1a57c6bad429c1b13e077d5a6', 'glow-1.png', 'object', glow, cx=127.6, cy=129.09, r=50.47, power=2.45, core=39.56, heat=0.9),
]
