"""Streams, computed: 24 pictures of 1/60 s in a loop. Thickenings and lights fall with the liquid and accelerate; the stream is thick above and thin below.
Row 0 is the upper edge, the last row is the place of impact. Premultiplied colour and alpha, 0..1."""

import numpy as np

N = 24
H = 300
FPS = 60.0
T = N / FPS
V0 = 380.0
V1 = 900.0
ACC = (V1 * V1 - V0 * V0) / (2 * H)
SS = 4


def fall(s):
    return (np.sqrt(V0 * V0 + 2 * ACC * s) - V0) / ACC  # time of falling to the row s


def osc(seed, harm, fall_off=1.0):
    "periodic noise in T, about -1..1"
    g = np.random.default_rng(seed)
    h = [(k, g.uniform(0.6, 1) / k**fall_off, g.uniform(0, 2 * np.pi)) for k in harm]
    n = np.sqrt(sum(a * a for _, a, _ in h) * 0.5) * 1.6
    return lambda u: sum(a * np.sin(2 * np.pi * k * u / T + p) for k, a, p in h) / n


# r above and below, beads above and below, sway, width of the picture
KIND = dict(
    coffee=(4.3, 2.7, 0.03, 0.15, 0.9, 16),
    milk=(6.6, 4.6, 0.02, 0.07, 1.2, 22),
    water=(6.0, 4.3, 0.03, 0.13, 0.9, 20),
    rinse=(4.6, 3.2, 0.03, 0.16, 1.0, 16),
    brew=(1.9, 1.35, 0.10, 1.25, 0.5, 12),
)


def cover(x, c, r):
    return np.clip((r - np.abs(x - c)) * SS / 1.0 + 0.5, 0, 1)


def make(kind, seed):
    rt, rb, b0, b1, sway, W = KIND[kind]
    s = np.arange(H * 2) / 2.0 + 0.25
    tau = fall(s)
    q = s / H
    v = np.sqrt(V0 * V0 + 2 * ACC * s)
    base = rb + (rt - rb) * ((V0 / v) ** 0.9 - (V0 / V1) ** 0.9) / (1 - (V0 / V1) ** 0.9)
    bead = osc(seed, (1, 2, 3, 4, 5, 7), 0.35)
    sw = osc(seed + 1, (1, 2, 3), 0.8)
    li = osc(seed + 2, (1, 2, 3, 5, 8), 0.25)
    li2 = osc(seed + 3, (2, 3, 5, 7), 0.2)
    out = []
    x = (np.arange(W * SS) + 0.5) / SS - W / 2
    for k in range(N):
        u = tau - k / FPS
        A = b0 + (b1 - b0) * q**1.6
        n = bead(u)
        r = base * (1 + A * n)
        if kind == 'brew':
            r = base * np.clip(1 + A * n - 0.55 * q**2, 0, 2.1) * (1 + 0.25 * q)
        foot = np.exp(-(H - s) / 2.6)
        r = r * (1 + 0.55 * foot) if kind != 'brew' else r
        c = sway * sw(u) * np.clip(q * 2.5, 0, 1) * np.clip((H - s) / 30, 0, 1)
        X = x[None] - c[:, None]
        R = np.maximum(r, 0.05)[:, None]
        U = X / R
        al = cover(X, 0, r[:, None]) * (r[:, None] > 0.45)
        U = np.clip(U, -0.999, 0.999)
        th = np.sqrt(1 - U * U)
        L = li(u)[:, None]
        L2 = li2(u + 0.013)[:, None]
        sl = np.gradient(r, s)[:, None]
        if kind in ('coffee', 'brew'):
            K = np.array((0.20, 0.33, 0.62) if kind == 'coffee' else (0.12, 0.42, 0.95))
            back = np.array((0.92, 0.60, 0.27) if kind == 'coffee' else (0.74, 0.32, 0.13))
            path = 2 * R * th
            tr = np.exp(-path[..., None] * K) * back * (0.62 + 0.20 * U[..., None])
            core = np.array((0.150, 0.068, 0.030) if kind == 'coffee' else (0.22, 0.075, 0.030))
            col = core + tr
            g1 = np.exp(-(((U + 0.42 - 0.10 * L) / 0.15) ** 2)) * np.clip(0.48 + 0.60 * L - 6 * sl, 0, 1.25)
            g2 = np.exp(-(((U - 0.62) / 0.10) ** 2)) * np.clip(0.16 + 0.35 * L2, 0, 0.6)
            col = col + (g1 * 0.62 + g2 * 0.40)[..., None] * np.array((1.0, 0.80, 0.56))
        elif kind == 'milk':
            ph = np.arcsin(U)
            d = 0.5 + 0.5 * np.cos(ph + 0.62)
            d = d**0.8
            col = np.array((0.76, 0.665, 0.555)) * (1 - d)[..., None] + np.array((0.955, 0.905, 0.82)) * d[..., None]
            col = (
                col * (1 + 0.05 * L - 0.9 * np.clip(sl, -0.12, 0.12))[..., None]
                + (np.exp(-(((U + 0.34 - 0.05 * L) / 0.20) ** 2)) * np.clip(0.06 + 0.07 * L, 0, 0.2))[..., None]
                + (np.exp(-(((U - 0.93) / 0.10) ** 2)) * 0.10)[..., None] * np.array((1, 0.8, 0.6))
            )
        else:  # water: nearly clear in the middle, the light bends at the sides
            e = np.abs(U)
            rim = np.exp(-(((U + 0.80) / 0.13) ** 2)) * (0.78 + 0.20 * L) + np.exp(-(((U - 0.84) / 0.11) ** 2)) * (0.60 + 0.22 * L2)
            lens = np.exp(-(((U - 0.30 + 0.16 * L) / 0.13) ** 2)) * np.clip(0.16 + 0.34 * L2, 0, 0.6) + np.exp(
                -(((U + 0.35) / 0.10) ** 2)
            ) * np.clip(0.10 + 0.42 * L, 0, 0.6)
            dark = np.exp(-(((e - 0.60) / 0.12) ** 2)) * 0.30
            near = np.exp(-(H - s) / 16.0)[:, None]
            br = (0.10 + rim * 1.15 + lens * 1.1 + near * 0.25 * (0.5 + 0.5 * L))[..., None] * np.array((0.84, 0.93, 1.0))
            a = np.clip(0.17 + rim * 0.85 + lens * 0.9 + dark * 0.7 + near * 0.20, 0, 1)
            pm = np.minimum(br, 1) * al[..., None]
            A_ = np.maximum(a * al, pm.max(2))
            out.append(np.dstack([pm, A_]))
            continue
        col = np.clip(col, 0, 1)
        out.append(np.dstack([col * al[..., None], al]))
    o = np.array(out).reshape(N, H, 2, W, SS, 4).mean((2, 4))
    return o.astype('f4'), W / 2
