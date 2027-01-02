# Puts the parts of a picture together: vessel and mirror image. All premultiplied.
import numpy as np
from PIL import Image, ImageFilter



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


def outside(D):
    "1 beside the vessel, where only shadow and mirror image are."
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
    A = np.maximum(A, P.max(2))
    v = np.clip(D.max(2) / 0.06, 0, 1)
    xs = np.arange(w)[None]
    ss = lambda t: (lambda t: t * t * (3 - 2 * t))(np.clip(t, 0, 1))
    g = ss(np.minimum(xs + 0.5, w - 0.5 - xs) / (0.22 * w)) * ss((h - 0.5 - ys) / (0.07 * h))
    f = np.where(D.max(2) < 0.05, ss(A / 0.30) * 0.9, 1.0)
    f = blur(np.broadcast_to(f, (h, w)).astype('f8'), 0.05 * px)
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
