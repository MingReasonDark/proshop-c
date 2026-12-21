"""The round tips, hard to soft: fades out from the middle, solid discs and a glowing dot. Each is
one curve of distance from the middle, with a few numbers to it."""
import numpy as np

from common import Picture, down, grid, radius, smoothstep


def fade(side, outer, plateau, power, level=1.0):
    """Full (`level`) out to `plateau`, then falling as a power `power` of the way left to `outer`
    (distances in half-sides), drawn at 4 samples a pixel so the rim is smooth."""
    r = radius(side, side) / outer
    v = np.clip((1 - r) / (1 - plateau), 0, 1) ** power
    return down(level * v, 4)


def bell(side, spread, outer):
    """A bell curve of spread `spread`, ending at `outer`."""
    r = radius(side, side)
    v = np.exp(-0.5 * (r / spread) ** 2) * np.clip((outer - r) / 0.05, 0, 1)
    return down(v, 4)


def glow(side, core, power, outer, width=0.25, level=1.0):
    """A bright point whose light falls off as `level` / (1 + (r / core)^power), fading out over
    `width` to nothing at `outer`."""
    r = radius(side, side)
    v = np.minimum(level / (1 + (r / core) ** power), 1) * (1 - smoothstep(outer - width, outer, r))
    return down(v, 4)


def disc(side, outer, level=1.0, soft=1.0, dx=0.0, dy=0.0):
    """A solid disc of radius `outer` half-sides, its rim smoothed over `soft` pixels, its middle
    moved `dx`, `dy` pixels off the picture's."""
    y, x = grid(side, side, 4)
    r = np.hypot(x - side / 2 - dx, y - side / 2 - dy)
    v = np.clip((outer * side / 2 - r) / soft + 0.5, 0, 1)
    return down(level * v, 4)


PICTURES = [
    Picture('4fc3d62733be6456de273b517886c71e', 'round-air-1.png', 'pattern-mono', 'round', lambda: bell(128, 0.293, 1.03)),
    Picture('f03df40d99184157111d9ed6b770f9a1', 'round-air-2.png', 'pattern-mono', 'round', lambda: fade(128, 1.0, -0.024, 1.245)),
    Picture('d0ee840fda9a611d5dc7817c42bd64e0', 'round-air-3.png', 'pattern-mono', 'round', lambda: fade(128, 0.991, 0.2125, 1.3)),
    Picture('ae83e99ebe8a6a14aac7a17a8424788d', 'round-air-4.png', 'pattern-mono', 'round', lambda: fade(128, 0.991, 0.416, 1.328)),
    Picture('c5051292a3f526a7a85b07c7aaf70eb3', 'round-air-5.png', 'pattern-mono', 'round', lambda: fade(128, 0.997, 0.6, 1.433)),
    Picture('17297884faf9ed01306d8f02f7c5c14c', 'round-air-6.png', 'pattern-mono', 'round', lambda: fade(128, 1.0, 0.8, 1.62)),
    Picture('b0e8393669c5dbd484f4544091f27a46', 'round-pen-1.png', 'pattern-mono', 'round', lambda: disc(128, 0.937, soft=1.18, dx=-0.5, dy=0.5)),
    Picture('cd6a30b4772bb79465f02641ee317ec4', 'round-pen-2.png', 'pattern-mono', 'round', lambda: disc(256, 0.94, soft=0.01)),
    Picture('7225ecb53102594aea49dafb9a3e549f', 'round-pen-grey.png', 'pattern-mono', 'round', lambda: disc(256, 0.947, 0.748, soft=1.27, dx=-0.36, dy=0.45)),
    Picture('376e0533518373d9feb389ecaf01e214', 'round-glow.png', 'pattern-mono', 'round', lambda: glow(256, 0.1325, 1.505, 0.8375, 0.41, 0.906)),
]
