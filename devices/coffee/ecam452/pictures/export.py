# Makes the drinks for the display from m/*.npz: pictures with 256 colours and alpha in four sizes.
import sys, os
import folders, numpy as np
from PIL import Image, ImageDraw
from comp import *

B8 = (
    np.array(
        [
            [0, 32, 8, 40, 2, 34, 10, 42],
            [48, 16, 56, 24, 50, 18, 58, 26],
            [12, 44, 4, 36, 14, 46, 6, 38],
            [60, 28, 52, 20, 62, 30, 54, 22],
            [3, 35, 11, 43, 1, 33, 9, 41],
            [51, 19, 59, 27, 49, 17, 57, 25],
            [15, 47, 7, 39, 13, 45, 5, 37],
            [63, 31, 55, 23, 61, 29, 53, 21],
        ]
    )
    / 64.0
    + 1 / 128.0
)


def straight(p, a):
    return np.where(a[..., None] > 1 / 255, p / np.maximum(a[..., None], 1 / 255), 0).clip(0, 1)


def tile(d, n, w=120, h=110):
    "The vessel, cut to its bounds, as large as fits; small drinks stay smaller than tall ones."
    P, A, px = load(d, n)
    z = np.load(f'{d}/{n}.npz')
    D = z['rgb'].max(2) / 65535.0
    al = np.maximum(z['a'] / 65535.0, D)
    m = (D > 0.06) & (al > 0.3)
    ys = np.where(m.sum(1) > 1)[0]
    xs = np.where(m.sum(0) > 1)[0]
    y0, y1, x0, x1 = ys[0], ys[-1] + 1, xs[0], xs[-1] + 1
    top = 22 if n in STEAM else 2
    foot = 9
    k = min((w - 4) / (x1 - x0), (h - top - foot) / (y1 - y0), 8.7 / px)
    cw, ch = w / k, h / k
    cx = (x0 + x1) / 2
    yb = y1 + foot / k
    box = (cx - cw / 2, yb - ch, cx + cw / 2, yb)
    C = np.dstack([P, A, outside(z['rgb'].max(2) / 65535.0)])
    q = int(max(cw, ch))
    C = np.pad(C, ((q, q), (q, q), (0, 0)))
    b = tuple(v + q for v in box)
    f = lambda c: np.asarray(Image.fromarray(c.astype('f4')).resize((w, h), Image.LANCZOS, box=b))
    r = np.dstack([f(C[..., i]) for i in range(5)])
    o = r[..., 4]
    r = r[..., :4]
    s = blur(r, 0.8)
    r = r + 0.35 * (r - s)
    e = np.clip((h - np.arange(h) - 0.5) / 5, 0, 1)[:, None, None]
    r = r * e
    if n in STEAM:  # the steam ends softly below the upper edge
        up = np.clip((np.arange(h) + 0.5) / (top + 4), 0, 1)
        r = r * (up * up * (3 - 2 * up))[:, None, None]
    x = np.arange(w)
    v = np.clip(r[..., :3].max(2) / 0.10, 0, 1)
    r = r * np.maximum(v, np.clip(np.minimum(x + 0.5, w - 0.5 - x) / 22, 0, 1)[None])[..., None]
    a = r[..., 3].clip(0, 1)
    return np.minimum(r[..., :3].clip(0, 1), a[..., None]), a, o


def kmeans(X, k, n=14, seed=1):
    r = np.random.default_rng(seed)
    S = X[r.choice(len(X), min(len(X), 9000), replace=False)]
    im = S[np.argsort(S[:, :3].sum(1))]
    C = im[np.linspace(0, len(im) - 1, k).astype(int)].copy()
    for _ in range(n):
        d = ((S[:, None] - C[None]) ** 2).sum(2)
        i = d.argmin(1)
        dm = d.min(1)
        for j in range(k):
            m = i == j
            if m.any():
                C[j] = S[m].mean(0)
            else:
                q = dm.argmax()
                C[j] = S[q]
                dm[q] = 0
    return C


def q565(c):  # colours that RGB565 shows exactly
    L = np.array([31, 63, 31])
    return np.round(c * L) / L


def pack(p, a, exact=True):
    "L8 and 256 entries ARGB8888. Opaque entries are exact colours of RGB565, so the blender adds no error, if not for metal, whose grays would get a tint."
    h, w = a.shape
    s = straight(p, a)
    a = np.where(a < 0.02, 0, np.where(a > 0.975, 1, a))
    al = a
    X = np.dstack([s, al[..., None] * 0.9]).reshape(-1, 4)
    X[al.ravel() == 0] = 0
    vis = X[:, 3] > 0
    W = X.copy()
    W[:, :3] *= 0.35 + 0.65 * al.ravel()[:, None]
    C = kmeans(W[vis], 255)
    al_ = np.round(C[:, 3] / 0.9 * 63) / 63
    rgb = (C[:, :3] / (0.35 + 0.65 * al_[:, None])).clip(0, 1)
    rgb = q565(rgb) if exact else rgb
    C = np.hstack([rgb * (0.35 + 0.65 * al_[:, None]), al_[:, None] * 0.9])
    C = np.unique(C.round(6), axis=0)
    C = C[np.argsort(C @ np.array([0.3, 0.6, 0.1, 0.8]))]
    C = np.vstack([np.zeros(4), C[C[:, 3] > 0]])[:256]
    out = np.zeros(h * w, int)
    T = np.tile(B8, (h // 8 + 1, w // 8 + 1))[:h, :w].ravel()
    V = np.where(vis)[0]
    for i in range(0, len(V), 4000):  # between the two nearest colours the Bayer pattern decides
        v = V[i : i + 4000]
        d = ((W[v][:, None] - C[None, 1:]) ** 2).sum(2)
        o = np.argpartition(d, 1, 1)[:, :2]
        d0 = np.take_along_axis(d, o, 1)
        sw = d0[:, 0] > d0[:, 1]
        o[sw] = o[sw][:, ::-1]
        A_, B_ = C[1 + o[:, 0]], C[1 + o[:, 1]]
        u = B_ - A_
        t = ((W[v] - A_) * u).sum(1) / np.maximum((u * u).sum(1), 1e-9)
        lo = o[:, 0] < o[:, 1]
        tt = np.where(lo, t, 1 - t)
        lo_i = np.where(lo, o[:, 0], o[:, 1])
        hi_i = np.where(lo, o[:, 1], o[:, 0])
        near = (u * u).sum(1) < 0.02
        out[v] = 1 + np.where(near, np.where(tt > T[v], hi_i, lo_i), o[:, 0])
    ca = C[:, 3] / 0.9
    cr = (C[:, :3] / (0.35 + 0.65 * ca[:, None])).clip(0, 1)
    pal = np.zeros((256, 4), 'u1')
    pal[: len(C), :3] = np.round(cr * 255)
    pal[: len(C), 3] = np.round(ca * 255)
    idx = out.reshape(h, w).astype('u1')
    n = int(idx.max()) + 1
    return idx, pal[:n]


def show(idx, pal, bg):
    "What DMA2D puts on the screen: RGB565, each channel cut to its bits."
    c = pal[idx].astype(float)
    a = c[..., 3:] / 255
    h, w = idx.shape
    L = np.array([31, 63, 31])
    T = np.tile(B8, (h // 8 + 1, w // 8 + 1))[:h, :w, None]
    bg = np.floor(bg * L + T) / L
    o = c[..., :3] * a + bg * 255 * (1 - a)
    q = np.array([8, 4, 8])
    m = np.array([31, 63, 31])
    return (np.floor(o / q + 0.02).clip(0, m) * 255 / m).astype('u1')


if __name__ == '__main__':
    import store

    for n in sys.argv[1:] or store.names('DRINKS'):
        for s, (p, a, o) in (
            ('large', large('m', n, mask=True)),
            ('middle', large('m', n, 162, 211, mask=True)),
            ('small', large('m', n, 124, 161, mask=True)),
            ('tile', tile('m', n)),
        ):
            i, c_ = pack(*ground_dither(p, a, o))
            store.save('drinks', n, 'colours', i, (0, 0), c_, '-' + s)
        print(n, flush=True)
