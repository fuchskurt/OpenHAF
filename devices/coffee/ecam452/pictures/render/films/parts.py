"""The parts of the films as the firmware gets them: RGB565 pictures (ordered dithering), A8 and A4 masks, L8 loops. Each is also packed with LZ4."""

import sys, os, math, json, re, numpy as np
from render.common import folders
from render.scene import vessel_camera as geo
from render.common import store
from render.common.look import glow, blur, TINT

B4 = np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]])
BY = (np.block([[4 * B4, 4 * B4 + 2], [4 * B4 + 3, 4 * B4 + 1]]) + 0.5) / 64 - 0.5


def q565(a, x0=0, y0=0):
    "0..255 picture to RGB565 by an ordered dithering that is fixed to the place on the display"
    h, w = a.shape[:2]
    d = BY[(np.arange(h)[:, None] + y0) % 8, (np.arange(w)[None] + x0) % 8][..., None]
    n = np.array([31, 63, 31])
    v = np.clip(np.floor(a / 255 * n + d * 0.93 + 0.5), 0, n).astype('u2')
    return (v[..., 0] << 11 | v[..., 1] << 5 | v[..., 2]).astype('<u2')


def d565(p):
    p = p.astype('i4')
    r = p >> 11
    g = p >> 5 & 63
    b = p & 31
    return np.stack([r << 3 | r >> 2, g << 2 | g >> 4, b << 3 | b >> 2], -1).astype('f4')


PARTS = {}


def put(film, name, kind, a, at=(0, 0), colours=None):
    PARTS[name] = (kind, a, at[:2], colours)
    return a


def keep(film):
    "The parts of a film go to the folder of the finished parts"
    for n, (kind, a, at, c) in PARTS.items():
        n = n if n in store.FILMS else f'{film}/{n}'
        if n in store.FILMS:
            store.save('films', n, kind, a, at, c)
        else:
            print('only for the film:', n, flush=True)


def palette(X, k=256, n=9):
    "Colours of a set of points (n, c): cells of 6 bits, then k-means with weights"
    q = np.round(X * 63).astype('i8')
    key = (q * (64 ** np.arange(X.shape[1]))).sum(1)
    _, inv, cnt = np.unique(key, return_inverse=True, return_counts=True)
    inv = inv.ravel()
    U = np.stack([np.bincount(inv, X[:, i]) / cnt for i in range(X.shape[1])], 1).astype('f4')
    w = np.sqrt(cnt)
    if len(U) <= k:
        return U, inv
    o = np.argsort(U.sum(1))
    cum = np.cumsum(w[o])
    C = U[o[np.searchsorted(cum, (np.arange(k) + 0.5) / k * cum[-1])]].copy()

    def near(C):
        r = np.empty(len(U), 'i8')
        c2 = (C * C).sum(1)
        for i in range(0, len(U), 20000):
            r[i : i + 20000] = (c2 - 2 * U[i : i + 20000] @ C.T).argmin(1)
        return r

    for _ in range(n):
        m = near(C)
        s = np.bincount(m, w, k)
        N_ = np.stack([np.bincount(m, w * U[:, i], k) for i in range(U.shape[1])], 1)
        C = np.where(s[:, None] > 0, N_ / np.maximum(s, 1e-9)[:, None], C).astype('f4')
    e = ((U - C[near(C)]) ** 2).sum(1) * w
    return C, near(C)[inv]


def l8(film, name, a, at=(0, 0)):
    """One byte for each point and a table of 256 colours with alpha: what the blender of the chip reads. a: (..,3) opaque or (..,4) premultiplied, 0..1. Returns the same as it is stored."""
    s = a.shape
    X = a.reshape(-1, s[-1]).astype('f4')
    C, ix = palette(X)
    al = np.round(C[:, 3:] * 255) / 255.0 if s[-1] == 4 else np.ones((len(C), 1))
    C = np.round(np.clip(C[:, :3] / np.maximum(al, 1 / 255.0), 0, 1) * 255) / 255.0 * (al > 0)
    put(film, name, 'colours', ix.reshape(s[:-1]).astype('u1'), at, np.round(np.hstack([C, al]) * 255).astype('u1'))
    return (np.hstack([C * al, al]) if s[-1] == 4 else C)[ix].reshape(s).astype('f4')


def a4(film, name, m):
    "4 bits of alpha with dithering, returns 0..1"
    h, w = m.shape[-2:]
    d = BY[np.arange(h)[:, None] % 8, np.arange(w)[None] % 8]
    v = np.clip(np.floor(m * 15 + d * 0.9 + 0.5), 0, 15).astype('u1')
    put(film, name, 'mask', v * 17)
    return v / 15.0


def raw(n):
    d = np.load(f'r/{n}.npz')
    rgb = d['rgb'] / 65535.0
    return rgb, np.maximum(d['a'] / 65535.0, rgb.max(2)) if 0 else (np.clip(rgb, 0, 1), np.clip(d['a'] / 65535.0, 0, 1))


def rd(n):
    d = np.load(f'r/{n}.npz')
    rgb = d['rgb'] / 65535.0
    return rgb.astype('f4'), np.maximum(d['a'] / 65535.0, rgb.max(2)).astype('f4')


class Ves:
    "A vessel on its background: pictures baked for the tint"

    def __init__(s, film, v, tint):
        s.f = film
        s.v = v
        s.cam = geo.Cam(v)
        s.box = s.cam.box
        s.bg = glow(s.cam.cx, TINT[tint]).astype('f4')
        s.bgq = s.bg * 255
        x0, y0, x1, y1 = s.box
        W = x1 - x0
        e = np.minimum(np.arange(W), W - 1 - np.arange(W)) if x1 < 480 else np.arange(W)
        s.side = np.clip(e / 12.0, 0, 1)[None, :, None]
        q = blur(rd(v + '_refl')[0], 1.6) * s.side
        f = (np.clip(1 - (np.arange(y0, y1) - s.cam.yb) / 44.0, 0, 1) ** 1.5)[:, None, None]
        s.under = s.bg.copy()
        s.under[y0:y1, x0:x1] += q * f * 0.20
        p = f'r/{v}.json'
        s.j = json.load(open(p)) if os.path.exists(p) else None
        if s.j:
            s.lv = np.array(s.j['level'])
            s.rr = np.array(s.j['r'])

    def bake(s, n, crop=None, name=None):
        "crop: box on the display that is stored"
        x0, y0, x1, y1 = s.box
        c, a = rd(n)
        if n[:6] in ('water_', 'bowl_f', 'bowl_l', 'bowl_s') and 'empty' not in n:
            c = np.clip(
                c * 1.18 + np.array((0.026, 0.050, 0.066), 'f4') * blur(np.clip(c.max(2) * 16 - 1.2, 0, 1), 1.2)[..., None], 0, 1
            )  # clear water, a little lighter and cooler than the empty glass
        fl = np.clip(1 - c.max(2) * 25, 0, 1)
        a = a * (1 - fl * (1 - s.side[..., 0]))
        if s.v == 'coil':  # its shadow ends before the edge of the display, as the camera sees it from far away
            own = -blur((a < 0.97) * 1.0, 0.8)
            far = np.hypot((np.arange(x0, x1)[None] - s.cam.cx) / 112.0, (np.arange(y0, y1)[:, None] - 276) / 42.0)
            a = a * np.maximum(ss(1, 0.45, far), ss(-0.99, -0.6, own))
        cx0, cy0, cx1, cy1 = crop or s.box
        k = np.s_[cy0 - y0 : cy1 - y0, cx0 - x0 : cx1 - x0]
        r = s.under[y0:y1, x0:x1] - s.bg[y0:y1, x0:x1]
        pm = c + r * (1 - a[..., None])
        al = np.maximum(a, pm.max(2))  # the mirror image is a part of the vessel
        if '_s' in n or re.search('_[cm][0-9]', n):
            im = np.clip(c + s.under[y0:y1, x0:x1] * (1 - a[..., None]), 0, 1)[k]
            return l8(s.f, name or n, im, (cx0, cy0)) * 255, (cx0, cy0, cx1, cy1)
        q = l8(s.f, name or n, np.clip(np.dstack([pm, al]), 0, 1)[k], (cx0, cy0))
        return (q[..., :3] + s.bg[cy0:cy1, cx0:cx1] * (1 - q[..., 3:])) * 255, (cx0, cy0, cx1, cy1)

    def R(s, z):
        return (
            float(np.interp(z, s.lv, s.rr))
            if z <= s.lv[-1]
            else float(s.rr[-1] + (z - s.lv[-1]) * (s.rr[-1] - s.rr[-2]) / (s.lv[-1] - s.lv[-2]))
        )

    def ell(s, z, r=None):
        "middle and half axes of a level on the display"
        r = s.R(z) if r is None else r
        p = s.cam.project
        yf = p(0, -r, z)[1]
        yb = p(0, r, z)[1]
        xr = max(p(r * math.cos(a), r * math.sin(a), z)[0] for a in np.linspace(-0.6, 0.3, 10))
        return s.cam.cx, (yf + yb) / 2, xr - s.cam.cx, (yf - yb) / 2


ss = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1))


def ripples(ves, z, src, r0, n=8, lam=(1.15, 0.62), amp=1.0, fade=1.6, spl=0, seed=0, pad=3):
    """Loop of rings around the places of impact: what shines (white) and what is dark (black), A4. The box is relative to the middle of the surface."""
    cx, cy, A, B = ves.ell(z)
    r = ves.R(z)
    w = int(A + pad)
    h = int(B + pad)
    ys, xs = np.mgrid[-h : h + 1, -w : w + 1]
    X = xs / A * r
    Y = -ys / B * r
    hi = []
    lo = []
    for k in range(n):
        t = k / n
        gx = gy = 0
        for i, (sx, sy) in enumerate(src):
            dx, dy = X - sx, Y - sy
            d = np.hypot(dx, dy) + 1e-6
            g = 0
            for m, (l, a) in enumerate(zip(lam, (1, 0.55))):
                g = g + a * np.sin(2 * np.pi * (d / l - (m + 1) * t + i * 0.37)) * np.exp(-d / fade) * ss(r0 * 0.6, r0 * 1.8, d)
            # waves that come back from the wall
            g2 = 0.35 * np.sin(2 * np.pi * ((2 * r - d) / lam[0] - t + i * 0.2)) * np.exp(-(2 * r - d) / (fade * 3))
            gx = gx + g * dx / d
            gy = gy + g * dy / d
            e = np.hypot(X, Y) + 1e-6
            gx = gx + g2 * X / e
            gy = gy + g2 * Y / e
        L = (gy * 0.85 - gx * 0.45) * amp
        ins = ss(1.0, 0.93, np.hypot(xs / A, ys / B))
        hi.append(np.clip(L - 0.10, 0, 1) ** 1.25 * ins)
        lo.append(np.clip(-L - 0.10, 0, 1) ** 1.15 * ins * 0.8)
    return np.array(hi), np.array(lo), w, h
