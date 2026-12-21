"""Chain links in red: a stadium loop seen from the front as a shaded round tube (or as a flat red
shape with a darker rim for the outline kind), with the next links seen edge on as short bars at
both ends, so a row of stamps reads as a chain."""
import numpy as np

from colour_kit import S, finish, loop, red, segment, tube, xy


def link(cx=176.0, cy=128.0, half=23.0, rad=29.0, t=8.0, angle=0.0, level=0.9, white=0.1, gloss=0.6,
         bx=64.0, bar=40.0, bar_t=8.0, rim=0.0, dark=0.6, solid=1):
    """A loop seen from the front at (cx, cy) and the next link seen edge on, a bar at (bx, cy)."""
    y, x = xy()
    level, white = np.clip(level, 0.3, 1), np.clip(white, 0, 1)
    d, nx, ny = segment(y, x, bx, cy, max(bar, 0), angle)
    layers = [look(d, nx, ny, bar_t, level, white, gloss, rim, dark, solid)]
    d, nx, ny = loop(y, x, cx, cy, max(half, 0), rad, angle)
    layers.append(look(d, nx, ny, t, level, white, gloss, rim, dark, solid))
    return finish(layers)


def look(d, nx, ny, t, level, white, gloss, rim, dark, solid):
    if solid:
        return tube(d, nx, ny, t, red(level, white), gloss=gloss)
    rgb, a = tube(d, nx, ny, t, red(level), amb=1.0, gloss=0.0)
    return rgb * np.where(d > t - rim, dark, 1.0)[..., None], a


PICTURES = [
    S('3e1ee44444c4ad27f07f7340c17ebaef', 'chain-1.png', 'chain', link, half=23.86, t=8.25, level=-0.05, white=1.0, gloss=-0.59, bx=78.4, bar=46.0, bar_t=14.5),
    S('ae2e023fa17666956c6eff0ccefaedd4', 'chain-1-flat.png', 'chain', link, half=23.86, rad=29.54, t=8.75, level=0.87, bx=78.4, bar_t=20.0, rim=-0.06, solid=0),
    S('98fb3964347fcba1620ced9bc8bdd678', 'chain-2.png', 'chain', link, cx=120.76, cy=122.34, half=2.24, rad=11.5, t=4.86, angle=1.25, level=-0.05, white=-0.02, gloss=-0.03, bx=42.69, bar=82.2, bar_t=14.15),
    S('f9a58f0d771dcd8bb77ddd9f51828618', 'chain-2-flat.png', 'chain', link, cx=148.63, cy=122.34, half=10.24, rad=10.5, t=19.43, level=0.93, bx=42.69, bar=82.2, bar_t=14.9, solid=0),
    S('c46610301bc107556cb3afc73ec2d704', 'chain-3.png', 'chain', link, cx=147.62, cy=138.0, half=19.2, rad=50.46, t=24.77, angle=-6.25, level=1.04, white=-0.02, gloss=1.11, bx=81.48, bar=17.11, bar_t=16.54),
    S('53fd2afb94fec6f540922eced73e7140', 'chain-3-flat.png', 'chain', link, cx=141.96, cy=142.53, half=20.52, rad=50.82, t=28.48, level=0.97, bx=78.53, bar=27.92, bar_t=9.37, rim=0.07, dark=0.33, solid=0),
    S('9ba89439453f511f19c8cb3e4f19510d', 'chain-4.png', 'chain', link, cx=129.58, cy=129.83, half=25.62, rad=43.01, t=24.23, angle=-2.5, level=0.6, white=0.01, gloss=0.02, bx=24.6, bar=40.09, bar_t=4.01),
    S('ab8beaa58b129d7e2c03e98178a5e285', 'chain-4-flat.png', 'chain', link, cx=132.67, cy=125.71, half=17.86, rad=48.08, t=21.9, angle=-10.0, level=0.97, bx=73.79, bar=10.39, bar_t=4.74, dark=0.78, solid=0),
    S('c5d71ded2940f43e83d81e301c3eaaf6', 'chain-5.png', 'chain', link, cx=100.59, cy=100.07, half=0.22, rad=10.43, t=4.09, angle=-29.96, level=0.98, white=-0.02, gloss=0.25, bx=73.6, bar=32.5, bar_t=24.0),
    S('b6f0745a67afd2d1a278fa1f92919451', 'chain-5-flat.png', 'chain', link, cx=129.55, cy=127.84, half=30.4, rad=56.26, t=13.23, angle=-13.71, level=0.87, bx=25.6, bar_t=-2.0, dark=0.56, solid=0),
    S('f55cb71cfe82d620ffc806b9264145a2', 'chain-6.png', 'chain', link, cx=117.6, cy=102.02, half=0.72, rad=10.17, t=16.09, angle=-29.96, level=0.63, white=0.04, bar=39.25, bar_t=10.0),
    S('350bf296e6b8c4af4caeacc6162bc089', 'chain-6-flat.png', 'chain', link, cx=165.94, cy=128.87, half=7.06, rad=50.56, t=16.71, angle=29.47, bx=67.6, bar=37.0, bar_t=11.25, rim=0.88, solid=0),
    S('9495e2193d1a372c67db02dae5f10008', 'chain-7.png', 'chain', link, cx=129.2, cy=128.0, half=0.0, rad=103.0, t=16.55, angle=11.25, level=1.0, white=0.04, gloss=0.02, bar=46.0, bar_t=-2.0),
    S('8acc1e0f3378c3613d4d7907c3e0a278', 'chain-7-flat.png', 'chain', link, cx=128.0, cy=128.0, half=0.0, rad=102.03, t=15.84, angle=40.0, level=0.89, bx=14.8, bar=34.0, bar_t=-1.5, rim=2.07, solid=0),
]
