"""Blots, clouds and washes the plugin draws from their numbers when it loads (see generated.py):
soft or solid shapes with ragged, bumpy or bled edges and cloudy insides."""
from generated import Recipe

RECIPES = [
    Recipe('dcdbe31009399b0dfa670640dfe774bd', 'cloud-pale', 'pattern-mono', 'blot',
           dict(seed=61, shape=1, cx=126.0, cy=134.0, mean=0.255, spread=0.105, skew=0.275, slope=-3.237, rx=83.25, ry=63.0, ragged=3.75, soft=21.25)),
    Recipe('24a0b6a25173eb951cde62c3cb7216b8', 'cloud-dark', 'pattern-mono', 'blot',
           dict(seed=62, shape=3, lobes=5, cx=132.0, cy=131.0, mean=1.185, spread=0.455, slope=-6.781, rx=77.0, ry=81.25, lobe=0.06, ragged=6.6, soft=19.4)),
    Recipe('6a39acb07a2c2f99ab1fdada1fc77607', 'cloud-dabs', 'pattern-mono', 'blot',
           dict(seed=63, shape=1, angle=90.0, cx=118.0, cy=129.0, mean=0.135, spread=0.3, skew=0.51, slope=-3.438, stretch=9.25, rx=77.7, ry=79.65, ragged=5.875, soft=5.55)),
    Recipe('6e592d20e38c0456c46e63f8b4bcb2d0', 'ink-bumps', 'pattern-mono', 'blot',
           dict(seed=64, shape=3, lobes=9, cx=134.0, cy=122.0, lobe=0.1, mean=1.0, spread=0.0, rx=92.6, ry=103.8, ragged=2.063, soft=1.84)),
    Recipe('a5e12219bd277f3ec067fa29353fbef9', 'ink-bleed', 'pattern-mono', 'blot',
           dict(seed=65, shape=1, cx=128.0, cy=128.0, mean=1.0, spread=0.0, rx=125.0, ry=125.0, ragged=0.55, rough=-2.15, soft=2.625)),
    Recipe('f429306daa84c7b069bf35ff1d63d88a', 'ink-pierced', 'pattern-mono', 'blot',
           dict(seed=66, shape=3, lobes=4, cx=126.0, cy=128.0, lobe=0.15, hole=0.25, mean=1.0, spread=0.0, rx=92.3, ry=87.15, soft=0.8612)),
    Recipe('80a25679617ca4a1e147b2bdb516429c', 'wash-bleed', 'pattern-mono', 'blot',
           dict(seed=67, shape=1, cx=134.0, cy=130.0, mean=0.535, spread=0.25, slope=-12.43, rx=107.4, ry=121.0, ragged=4.75, soft=17.48)),
    Recipe('52e18af9bb574b7f4b3f4352392d31b5', 'wash-dark', 'pattern-mono', 'blot',
           dict(seed=68, shape=1, cx=131.0, cy=130.0, mean=1.116, spread=0.2594, skew=-0.875, slope=-2.975, rx=114.7, ry=119.3, ragged=-0.4, soft=5.35)),
    Recipe('cf6f7cf6463970121446f8e46352aa7c', 'wash-pale', 'pattern-mono', 'blot',
           dict(seed=69, shape=3, lobes=3, cx=126.0, cy=128.0, mean=0.6387, spread=0.325, slope=-26.85, rx=106.5, ry=92.4, lobe=-0.03, ragged=11.1, soft=3.3)),
]
