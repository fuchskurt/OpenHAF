"""Drops of water that run down a cold glass: one with its trail, one that hangs, and a bead."""

import numpy as np
from render.common import folders
from render.drinks import export
from render.common import store

W, H, K = 17, 56, 8


def drop(cx, cy, rx, ry, trail=0.0):
    "Color multiplied with alpha, and alpha, of a drop that bends the light of a lamp at the upper left"
    y, x = np.mgrid[0 : H * K, 0 : W * K] / K + 0.5 / K
    v = (y - cy) / ry
    narrow = np.where(v < 0, 1 - 0.38 * v * v, 1)  # like a tear: narrow above
    u = (x - cx) / (rx * narrow)
    r = np.sqrt(u * u + v * v)
    inside = np.clip((1 - r) * 6, 0, 1)
    edge = np.clip((r - 0.55) / 0.45, 0, 1) ** 2
    upper = np.clip(0.5 - 0.5 * (u * 0.5 + v), 0, 1)
    dark = inside * edge * upper * 0.62
    light = inside * np.clip((u * 0.45 + v * 0.9 - 0.25) / 0.6, 0, 1) ** 1.5 * 0.85 + inside * 0.10
    spot = np.exp(-(((x - cx + rx * 0.34) / 0.75) ** 2 + ((y - cy + ry * 0.38) / 0.95) ** 2)) * inside
    if trail:
        t = np.clip((cy - ry * 0.5 - y) / 1.5, 0, 1) * np.clip((y - 1) / (cy - 4), 0, 1)
        light = np.maximum(light, t * np.exp(-(((x - cx) / (rx * 0.42)) ** 4)) * trail)
    white = np.clip(light + spot, 0, 1)
    alpha = np.clip(white + dark * (1 - white), 0, 1)
    small = lambda a: a.reshape(H, K, W, K).mean((1, 3))
    return np.repeat(small(white)[..., None], 3, 2) * np.array([0.93, 0.97, 1.0]), small(alpha)


frames = [drop(8.5, 46, 5.4, 7.6, 0.30), drop(8.5, 46, 5.0, 6.5), drop(8.5, 46, 2.9, 3.4)]
i, c = export.pack(np.vstack([p for p, _ in frames]), np.vstack([a for _, a in frames]), False)
store.save('films', 'dew', 'colours', i.reshape(3, H, W), (0, 0), c)
