"""Speckle clouds the plugin draws from their numbers when it loads (see generated.py): fine
noise kept only where darkest, thinning out from the middle."""
from generated import Recipe

RECIPES = [
    Recipe('c954dff660c390caf00f99b4da8725ce', 'air-speckle', 'pattern-mono', 'scatter',
           dict(seed=71, shape=1, cx=125.0, cy=128.0, ry=111.0, slope=-0.8375, mean=0.2063, spread=0.6, skew=1.178, rx=66.0, soft=23.89, fade=1.0)),
    Recipe('7c26e3a728d641932962771d98aefa31', 'air-speckle-dense', 'pattern-mono', 'scatter',
           dict(seed=72, shape=1, cx=129.0, cy=125.0, ry=96.25, slope=-1.76, mean=0.6484, spread=1.001, skew=4.84, rx=66.25, soft=28.11, fade=1.188)),
    Recipe('c0393782e1f5b148c09aa3d09d49a1e6', 'speckle-cluster', 'pattern-mono', 'scatter',
           dict(seed=73, shape=1, cx=128.0, cy=131.0, ry=118.0, slope=-0.8877, mean=0.47, spread=0.357, skew=0.434, rx=115.3, soft=27.23, fade=1.188)),
    Recipe('fabb96f19825c56f2ff31c416c28bebb', 'speckle-fine', 'pattern-mono', 'scatter',
           dict(seed=74, shape=1, cx=129.0, cy=127.0, slope=-1.217, mean=-0.2712, spread=0.5, skew=7.473, rx=102.0, ry=105.4, soft=27.64, fade=1.0)),
    Recipe('1543facecaeeab64ef0bcef1f1bcb004', 'speckle-streak', 'pattern-mono', 'scatter',
           dict(seed=75, shape=1, cx=126.0, cy=124.0, slope=-0.1307, mean=0.05972, spread=0.3008, skew=1.458, rx=19.34, ry=124.2, soft=6.434, fade=1.0)),
]
