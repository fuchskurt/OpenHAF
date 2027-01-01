# Puts the parts of a picture together: vessel, mirror image, steam. All premultiplied.
import numpy as np
from PIL import Image, ImageFilter

STEAM = {'hotwater': 1.7, 'tea': 0.8}


def ground(w, h, t):
    y, x = np.mgrid[0:h, 0:w]
    g = np.exp(-(((x / w - 0.5) / 0.42) ** 2 + ((y / h - 0.5) / 0.42) ** 2))[..., None]
    c = dict(hot=(34, 25, 18), cold=(10, 40, 66), neutral=(25, 27, 31))[t]
    return (np.array([8, 11, 16]) * (1 - g) + np.array(c) * g) / 255.0


def rs(a, w, h, f=Image.LANCZOS):
    return np.dstack([np.asarray(Image.fromarray(a[..., i].astype('f4')).resize((w, h), f)) for i in range(a.shape[2])])


def blur(a, r):
    n = int(r * 3) + 1
    k = np.exp(-0.5 * (np.arange(-n, n + 1) / r) ** 2)
    k /= k.sum()
    for ax in (0, 1):
        a = np.apply_along_axis(lambda v: np.convolve(np.pad(v, n, 'edge'), k, 'valid'), ax, a)
    return a


def vnoise(rng, x, y, per=32):
    g = rng.random((per, per)).astype('f4')
    i = np.floor(x).astype(int)
    j = np.floor(y).astype(int)
    u = x - i
    v = y - j
    u = u * u * u * (u * (u * 6 - 15) + 10)
    v = v * v * v * (v * (v * 6 - 15) + 10)
    f = lambda a, b: g[b % per, a % per]
    return (f(i, j) * (1 - u) + f(i + 1, j) * u) * (1 - v) + (f(i, j + 1) * (1 - u) + f(i + 1, j + 1) * u) * v


def steam(w, h, cx, y0, top, wid, k, seed=11, ph=0.0):
    "Veils that rise from y0 to top, fold and fade; pixels of the picture, ph moves them upwards."
    r = np.random.default_rng(seed)
    y, x = np.mgrid[0:h, 0:w].astype('f4')
    L = y0 - top
    t = (y0 - y) / L
    X = (x - cx) / wid
    Y = t * L / wid - ph
    q = np.clip(t, 0, 1)
    a = vnoise(r, X * 1.1 + 9, Y * 0.8 + 50) - 0.5
    b = vnoise(r, X * 2.4 + 9, Y * 1.5 + 50) - 0.5
    X2 = X + q**0.8 * (a * 1.5 + b * 0.55)
    n1 = vnoise(r, X2 * 2.3 + 7, Y * 0.42 + 50)
    n2 = vnoise(r, X2 * 4.6 + 3 + b, Y * 0.9 + 50)
    rid = 1 - np.abs(2 * n1 - 1)
    rid2 = 1 - np.abs(2 * n2 - 1)
    d = rid**5 * 0.75 + rid**2 * rid2**4 * 0.5 + 0.16 * n1
    sp = 0.62 + 0.25 * q
    d = d * np.exp(-(np.abs(X2 / sp) ** 3)) * np.clip((t + 0.06) / 0.20, 0, 1) * np.clip(1 - t, 0, 1) ** 1.15 * (t > -0.06)
    return np.clip(d * k * 0.85, 0, 0.7)


def outside(D):
    "1 beside the vessel, where only shadow, mirror image and steam are."
    h, w = D.shape
    m = D > 0.07
    x = np.arange(w)[None]
    l = np.where(m.any(1), m.argmax(1), w)[:, None]
    e = np.where(m.any(1), w - 1 - m[:, ::-1].argmax(1), -1)[:, None]
    y = np.where(m.sum(1) > 2)[0].max()
    o = ((x < l) | (x > e)).astype('f8')
    o[y + 1 :] = 1
    return o


def ground_dither(p, a, o, k=0.6):
    "Faint shadow and mirror image as a pattern of clear and stronger pixels: the blender cuts to RGB565, and a faint alpha would leave a hard outline."
    n = (o > 0.5) & (a < 0.03)
    a = np.where(n, 0, a)
    p = np.where(n[..., None], 0, p)
    h, w = a.shape
    y, x = np.mgrid[0:h, 0:w]
    T = np.modf(52.9829189 * np.modf(0.06711056 * x + 0.00583715 * y)[0])[0]
    lum = p.max(2) / np.maximum(a, 1e-3)
    m = (o > 0.5) & (a < k) & (lum < 0.35)
    on = a / k > T
    q = p * (k / np.maximum(a, 1e-3))[..., None]
    p = np.where(m[..., None], np.where(on[..., None], q, 0), p)
    return p, np.where(m, np.where(on, k, 0), a)


def load(d, n):
    z = np.load(f'{d}/{n}.npz')
    D = z['rgb'] / 65535.0
    a = np.maximum(z['a'] / 65535.0, D.max(2))
    h, w = a.shape
    m = rs(z['mrgb'] / 65535.0, w, h, Image.BICUBIC)
    ma = rs(z['ma'][..., None] / 65535.0, w, h, Image.BICUBIC)[..., 0]
    cm = float(z['cm'])
    px = w / cm
    # mirror image: seen where the vessel is not, fades with the distance from the foot, a little rough
    y0 = np.where((D.max(2) > 0.12).sum(1) > 2)[0].max() - 0.9 * px
    ys = np.arange(h)[:, None]
    k = 0.30 * np.exp(-np.clip(ys - y0, 0, None) / (1.15 * px))
    e = np.clip((h - 1 - ys) / (0.7 * px), 0, 1)
    M = blur(np.dstack([m, ma]), 0.10 * px)
    M = np.clip(M, 0, 1) * (k * e)[..., None]
    sh = z['a'] / 65535.0
    free = (1 - a)[..., None]
    edge = np.clip(ys / 3.0, 0, 1)
    P = D + M[..., :3] * free
    A = np.maximum(a + M[..., 3] * 0.55 * free[..., 0], P.max(2))
    if n in STEAM:
        al = z['a'] / 65535.0
        xs = np.where((D.max(2) > 0.3).any(0))[0]
        top = dict(hotwater=7.6, tea=6.4)[n]
        cx = 0.5 * w - (1.05 if n == 'hotwater' else 0.55) * px
        s = steam(w, h, cx, h / 2 - (top - 6.1) * 0.9336 * px, h * 0.03, (3.4 if n == 'hotwater' else 4.0) * px, STEAM[n])[..., None]
        P = P * (1 - s) + s * np.array((0.86, 0.90, 0.95))
        A = A * (1 - s[..., 0]) + s[..., 0]
    A = np.maximum(A, P.max(2))
    v = np.clip(D.max(2) / 0.06, 0, 1)
    xs = np.arange(w)[None]
    ss = lambda t: (lambda t: t * t * (3 - 2 * t))(np.clip(t, 0, 1))
    g = ss(np.minimum(xs + 0.5, w - 0.5 - xs) / (0.22 * w)) * ss((h - 0.5 - ys) / (0.07 * h))
    f = np.where(D.max(2) < 0.05, ss(A / 0.30) * 0.9, 1.0) if n not in STEAM else 1.0
    f = blur(np.broadcast_to(f, (h, w)).astype('f8'), 0.05 * px) if n not in STEAM else f
    g = v + (1 - v) * g * f
    P *= g[..., None]
    A *= g  # no edge of the shadow
    return P.clip(0, 1), A.clip(0, 1), px


def large(d, n, w=200, h=260, margin=0.065, mask=False):
    "The picture at its size; a wide vessel is made smaller until handle and saucer keep a margin."
    P, A, px = load(d, n)
    D = np.load(f'{d}/{n}.npz')['rgb'].max(2) / 65535.0
    H, W = A.shape
    xs = np.where((D > 0.10).sum(0) > 1)[0]
    x0, x1 = xs[0], xs[-1] + 1
    k = min(1, W * (1 - 2 * margin) / (x1 - x0))
    cx = (x0 + x1) / 2 if k < 1 else W / 2
    cw, ch = W / k, H / k
    yb = H + (ch - H) * 0.25
    q = int(ch)
    C = np.pad(np.dstack([P, A, outside(D)]), ((q, q), (q, q), (0, 0)))
    b = tuple(v + q for v in (cx - cw / 2, yb - ch, cx + cw / 2, yb))
    r = np.dstack([np.asarray(Image.fromarray(C[..., i].astype('f4')).resize((w, h), Image.LANCZOS, box=b)) for i in range(5)]).clip(0, 1)
    return (r[..., :3], r[..., 3], r[..., 4])[: 3 if mask else 2]
