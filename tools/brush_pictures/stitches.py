"""Stitched and plain rings in red: a disc filled pale, a ring of slanted dashes (or one unbroken
band) and a rim, so a row of stamps reads as a stitched seam or a ribbon."""
import numpy as np

from colour_kit import S, finish, flat, red, xy


def ring(cx=128.0, cy=128.0, r=110.0, fill=0.9, band=90.0, w=6.0, n=24.0, duty=0.5, phase=0.0, slant=0.0,
         ink=0.0, rim=0.0, rim_level=0.8):
    y, x = xy()
    rho = np.hypot(x - cx, y - cy)
    th = np.arctan2(y - cy, x - cx) / (2 * np.pi)
    layers = [flat(r - rho, red(1.0, fill))]
    if rim > 0:
        layers.append(flat(np.minimum(r - rho, rho - (r - rim)), red(rim_level)))
    across = w - np.abs(rho - band)
    n = int(round(n))
    if n > 0:
        f = (th * n + phase + slant * (rho - band) / max(w, 1)) % 1.0
        across = np.minimum(across, (np.minimum(f, duty - f) if duty < 1 else 1.0) * 2 * np.pi * band / n)
    layers.append(flat(np.minimum(across, r - rho), red(1.0, ink)))
    return finish(layers)


PICTURES = [
    S('79271c4690e87d6544c7f7c93e6598c7', 'stitch-1.png', 'stitch', ring, r=110.69, fill=0.79, band=124.42, w=13.09, n=8.87, duty=0.66, phase=0.25, slant=-1.61, ink=0.97),
    S('b68fdb0919bce7c0233bd7fc2a236d88', 'stitch-2.png', 'stitch', ring, r=111.13, fill=0.84, band=88.76, w=2.12, n=16.2, duty=0.22, phase=0.99, slant=1.9, ink=0.82),
    S('53e252addcd5dfe3044c2e4da55e5ad3', 'stitch-3.png', 'stitch', ring, r=109.45, fill=0.98, band=120.79, w=4.59, n=25.59, duty=0.45, phase=0.83, slant=-0.36, ink=0.31, rim=0.06, rim_level=1.04),
    S('9125ec56bf6fd7086c4cfcf2cffec37d', 'stitch-4.png', 'stitch', ring, fill=0.98, w=2.25, n=8.25, duty=0.29, phase=0.04),
    S('1d4349894dab75168c833a8c8d554b5b', 'stitch-5.png', 'stitch', ring, r=107.03, fill=1.0, band=110.46, w=3.58, n=21.95, duty=0.77, phase=0.15, slant=-1.81, ink=0.41, rim=0.09, rim_level=1.04),
    S('3155f145df428a48e0a6ab8094b4edc8', 'ring-1.png', 'stitch', ring, n=0, fill=0.2, band=100.0, w=10.0),
    S('49515ede5ee3b9f3b04016a66caf4801', 'ring-2.png', 'stitch', ring, n=0, fill=0.5, band=100.0, w=10.0),
    S('069da1a5a2eef7cc980030af27d3284b', 'ring-3.png', 'stitch', ring, n=0, fill=0.8, band=100.0, w=10.0),
]
