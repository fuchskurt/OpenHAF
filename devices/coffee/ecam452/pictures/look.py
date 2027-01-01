"""Background of all pages and films"""

import numpy as np


def blur(a, s):
    n = int(s * 3) + 1
    k = np.exp(-((np.arange(-n, n + 1) / s) ** 2) / 2)
    k /= k.sum()
    for ax in (0, 1):
        p = [(0, 0)] * a.ndim
        p[ax] = (n, n)
        b = np.pad(a, p, 'edge')
        a = sum(k[i] * np.take(b, range(i, i + a.shape[ax]), ax) for i in range(2 * n + 1))
    return a


BASE = (8, 11, 16)


def glow_xy(cx, cy=150.0, rx=150.0, ry=135.0):
    """The glow is a product of a row and a column, so the chip adds it up from two tables of bytes while it clears the page.
    It is 0 from 24 points before each edge on."""
    w = lambda u, n, c, r: (
        (lambda t: t * t * (3 - 2 * t))(np.clip((np.minimum(u, n - u) - 24) / 104.0, 0, 1)) * np.exp(-(((u - c) / r) ** 2))
    )
    return w(np.arange(480) + 0.5, 480, cx, rx), w(np.arange(320) + 0.5, 320, cy, ry)


def glow(cx, tint, cy=150.0, k=1.0):
    "Background of all pages and films, float 0..1: BASE, and the tint at the middle of the vessel."
    gx, gy = glow_xy(cx, cy)
    g = (gy[:, None] * gx[None])[..., None] * k / (gx.max() * gy.max())
    e = np.array(BASE) / 255.0
    return e + (np.array(tint) / 255.0 - e) * g


TINT = dict(hot=(34, 25, 18), cold=(16, 22, 30), care=(20, 23, 29), togo=(25, 27, 31), gold=(32, 26, 16), night=(13, 16, 21))
