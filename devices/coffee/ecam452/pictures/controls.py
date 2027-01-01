"""Keys, controls and discs as the pages and the films use them. Each is a part of metal.py with its shadow, at the size of the display."""

import math, numpy as np
from PIL import Image, ImageFilter

GAP = 12
SCALE = 3
_c = {}  # the same as in metal.py
RING = 87  # radius of the line of light for the progress
DIAL = 48  # the same around a disc of the menu
LARGE = 22  # a large disc is wider than its 160 points by this at each side, for its groove
FLAT = ('slider', 'slider-light', 'ring', 'gauge-light', 'choice', 'switch-on', 'switch-off')  # no shadow


def part(n):
    "Premultiplied colour and alpha 0..1, with GAP points around the metal"
    if n not in _c:
        d = np.load(f'metal/{n}.npz')
        r = np.dstack([d['rgb'], d['a']]) / 65535.0
        h, w = r.shape[0] // SCALE, r.shape[1] // SCALE
        r = np.dstack([np.asarray(Image.fromarray(r[..., i].astype('f4')).resize((w, h), Image.LANCZOS)) for i in range(4)]).clip(0, 1)
        r[..., :3] = np.minimum(r[..., :3], r[..., 3:])
        if n.split('/')[1] not in FLAT:
            s = np.asarray(Image.fromarray((r[..., 3] * 255).astype('u1')).filter(ImageFilter.GaussianBlur(3))) / 255.0
            s = np.roll(s, 3, 0) * 0.55
            s[:3] = 0
            x = np.minimum(np.arange(w) + 0.5, w - 0.5 - np.arange(w))[None]
            y = (h - 0.5 - np.arange(h))[:, None]
            s = s * np.clip(np.minimum(x, y) / 5, 0, 1)
            r[..., 3] += s * (1 - r[..., 3])
        _c[n] = r.astype('f4')
    return _c[n]


def corners(r, w=None, h=None):
    "A smaller key of the four corners of the picture, as the display does it"
    for ax, n in ((1, w), (0, h)):
        if n is None:
            continue
        n += 2 * GAP
        L = r.shape[ax]
        a = n // 2
        r = r if n >= L else np.concatenate([np.take(r, range(a), ax), np.take(r, range(L - (n - a), L), ax)], ax)
    return r


def lay(im, r, x, y, al=1.0, show=None):
    "Part r with its metal at x, y; show: opacity of each point of the display"
    o = np.asarray(im).astype('f4').copy()
    x, y = int(round(x)) - GAP, int(round(y)) - GAP
    h, w = r.shape[:2]
    x0, y0, x1, y1 = max(x, 0), max(y, 0), min(x + w, 480), min(y + h, 320)
    if x1 <= x0 or y1 <= y0 or al <= 0:
        return im
    s = r[y0 - y : y1 - y, x0 - x : x1 - x] * al
    s = s if show is None else s * show[y0:y1, x0:x1, None]
    z = o[y0:y1, x0:x1]
    z[:] = z * (1 - s[..., 3:]) + s[..., :3] * 255
    return Image.fromarray(o.clip(0, 255).astype('u1'))


def put(im, n, x, y, w=None, al=1.0, h=None, show=None):
    return lay(im, corners(part(n), w, h), x, y, al, show)


def bar(im, x, y, w, q, al=1.0, knob=False):
    "Groove of 8 points around the line y, the light up to the share q"
    im = put(im, 'keys/slider', x, y - 4, w, al)
    e = x + 2 + (w - 4) * min(1, max(0, q))
    s = np.zeros((320, 480), 'f4')
    s[:, : int(round(e))] = 1
    im = put(im, 'keys/slider-light', x, y - 4, w, al, None, s)
    return put(im, 'keys/knob', e - 14, y - 14, None, al) if knob else im


def order(size=180, radius=RING):
    "When each point of the ring is lit: 1 at the top, then clockwise up to 250; 255 beside it"
    y, x = np.mgrid[0:size, 0:size] - (size - 1) / 2
    a = np.arctan2(x, -y) / (2 * np.pi) % 1
    return np.where(np.abs(np.hypot(x, y) - radius) < 3, 1 + np.floor(a * 250).clip(0, 249), 255).astype('u1')


def ring(im, x, y, q, al=1.0):
    "Line of light in the groove of a large disc whose middle is x, y, up to the share q"
    s = np.zeros((320, 480), 'f4')
    s[y - 90 : y + 90, x - 90 : x + 90] = order() <= round(250 * q)
    return put(im, 'keys/ring', x - 90, y - 90, None, al, None, s)
