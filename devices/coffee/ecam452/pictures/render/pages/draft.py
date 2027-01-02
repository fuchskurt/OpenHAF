# Base of the pages: pictures, keys, symbols, texts
import os, math
import numpy as np
from PIL import Image, ImageDraw, ImageFont, ImageFilter
from render.drinks import compose as comp
from render.common import texts
from render.controls import controls
from render.common.texts import t, num
from render.films import film as fl
from render.common.look import glow
from render.films.parts import q565, d565

WHITE = (246, 247, 249)
GREY = (196, 201, 209)
AMBER = (246, 178, 92)
ICE = (132, 200, 240)
SILVER = (214, 221, 230)
GOLD = (240, 200, 110)
DARK = (42, 22, 5)
INK = (255, 197, 118)
FAINT = (130, 136, 146)
from render.common.look import TINT

ACC = dict(hot=AMBER, cold=ICE, togo=SILVER, gold=GOLD, care=AMBER)
F = fl.F
YS, XS = np.mgrid[0:320, 0:480].astype('f4')
_c = {}


def memo(k, f):
    if k not in _c:
        _c[k] = f()
    return _c[k]


def bg(tint='hot', cx=240, cy=150.0):
    return memo(('bg', tint, cx, cy), lambda: (glow(cx, TINT[tint], cy) * 255).astype('f4')).copy()


# --- pictures, premultiplied RGBA 0..1
def drink(n):  # 400 x 520
    return memo(('d', n), lambda: (lambda p, a, *_: np.dstack([p, a]).astype('f4'))(*comp.large('m', n, 400, 520)))


def part(n):
    def f():
        c, a = fl.rd(n)
        r = np.dstack([c, a]).astype('f4')
        h, w = a.shape
        if n in ('bowl_full', 'coil_lime', 'cap_empty'):
            x = np.arange(w)[None]
            y = np.arange(h)[:, None]
            g = np.clip(np.minimum(np.minimum(x, w - 1 - x) / 40.0, (h - 1 - y) / 34.0), 0, 1)
            g = g * g * (3 - 2 * g)
            v = np.clip(c.max(2) * 9 - 0.5, 0, 1)
            r *= (v + (1 - v) * g)[..., None]
        return r

    return memo(('p', n), f)


def bounds(r, th=0.10):
    d = r[..., :3].max(2) > th
    y = np.where(d.sum(1) > 2)[0]
    x = np.where(d.sum(0) > 2)[0]
    return x[0], y[0], x[-1] + 1, y[-1] + 1


def place(o, r, x, y, k, al=1.0, dim=1.0):
    "Picture r with its upper left corner at x, y (parts of pixels too), scale k"
    x0, y0 = max(0, math.floor(x)), max(0, math.floor(y))
    x1, y1 = min(480, math.ceil(x + r.shape[1] * k)), min(320, math.ceil(y + r.shape[0] * k))
    if x1 <= x0 or y1 <= y0:
        return
    w, h = x1 - x0, y1 - y0
    b = ((x0 - x) / k, (y0 - y) / k, (x1 - x) / k, (y1 - y) / k)
    q = int(2 / k) + 3
    R = np.pad(r, ((q, q), (q, q), (0, 0)))
    b = tuple(v + q for v in b)
    s = np.dstack(
        [np.asarray(Image.fromarray(R[..., i]).resize((w, h), Image.BICUBIC if k > 0.9 else Image.LANCZOS, box=b)) for i in range(4)]
    ).clip(0, 1)
    a = s[..., 3:] * al
    z = o[y0:y1, x0:x1]
    z[:] = z * (1 - a) + s[..., :3] * 255 * al * dim


def fitin(o, r, cx, yb, w, h, **k):
    "Bounds of the thing fitted into w x h, foot at yb"
    b = bounds(r)
    s = min(w / (b[2] - b[0]), h / (b[3] - b[1]))
    place(o, r, cx - (b[0] + b[2]) / 2 * s, yb - b[3] * s, s, **k)


# --- texts and keys on a PIL picture
class Pg:
    def __init__(s, arr):
        s.im = Image.fromarray(arr.clip(0, 255).astype('u1'))
        s.d = ImageDraw.Draw(s.im)

    def text(s, x, y, tx, w, size, col=WHITE, an='ls', al=1.0, sp=0):
        if al <= 0.01:
            return
        f = F(w, size)
        if al < 1 or abs(x - round(x)) > 0.01:
            b = s.im.crop((0, 0, 480, 320))
            m = Image.new('L', (480, 320), 0)
            ImageDraw.Draw(m).text((x, y), tx, font=f, fill=int(255 * al), anchor=an)
            s.im.paste(Image.new('RGB', (480, 320), col), (0, 0), m)
            s.d = ImageDraw.Draw(s.im)
        else:
            s.d.text((x, y), tx, font=f, fill=col, anchor=an)

    def w(s, tx, w, size):
        return s.d.textlength(tx, font=F(w, size))

    def mask(s, fn, col, al=1.0, box=(0, 0, 480, 320)):
        "Draws with fn(draw, k) four times larger"
        k = 4
        x0, y0, x1, y1 = box
        m = Image.new('L', ((x1 - x0) * k, (y1 - y0) * k), 0)
        fn(ImageDraw.Draw(m), k)
        m = m.resize((x1 - x0, y1 - y0), Image.LANCZOS)
        if al < 1:
            m = m.point(lambda v: int(v * al))
        s.im.paste(Image.new('RGB', m.size, col), (x0, y0), m)
        s.d = ImageDraw.Draw(s.im)

    def icon(s, n, cx, cy, sz, col, lw=2.0, al=1.0):
        R = int(sz * 0.8) + 3
        s.mask(lambda d, k: ICON[n](Ic(d, k, R, sz / 24.0, lw)), col, al, (int(cx) - R, int(cy) - R, int(cx) + R, int(cy) + R))

    def put(s, n, x, y, w=None, al=1.0, h=None):
        s.im = controls.put(s.im, 'keys/' + n, x, y, w, al, h)
        s.d = ImageDraw.Draw(s.im)

    def sym(s, n, cx, cy, al=1.0, r=42):
        s.im = controls.put(s.im, 'symbols/' + n, cx - r, cy - r, None, al)
        s.d = ImageDraw.Draw(s.im)

    def key(s, n, x, y, w, tx, al=1.0, size=22):
        "A pill with its words: side of black metal, start of copper"
        s.put(n, x, y, w, al)
        s.text(x + w / 2, y + 30, tx, 'SemiBold', size, DARK if n == 'start' else WHITE, 'mm', al)

    def small(s, ic, cx, cy, al=1.0, col=INK, sz=20, lw=2.2):
        "Small disc of the head with its symbol"
        s.put('round-small', cx - 22, cy - 22, None, al)
        s.icon(ic, cx, cy, sz, col, lw, al)

    def round(s, ic, x, y, al=1.0):
        s.put('round', x, y, None, al)
        s.icon(ic, x + 30, y + 30, 24, INK, 2.2, al)

    def bar(s, x, y, w, q, al=1.0, knob=False):
        s.im = controls.bar(s.im, x, y, w, q, al, knob)
        s.d = ImageDraw.Draw(s.im)

    def stopkey(s, x=18, y=242, tx=None):
        s.put('stop', x, y, 162)
        s.text(x + 96.5, y + 30, tx or t('stop'), 'SemiBold', 22, an='mm')

    def donekeys(s, x=18, y=242, al=1.0):
        s.key('start', x, y, 104, t('done'), al)
        s.round('plus', x + 114, y, al)

    def fit(s, x, y, tx, w, size, width, col=WHITE, an='ls', least=15):
        "As large as it fits into the width"
        while s.w(tx, w, size) > width and size > least:
            size -= 1
        s.text(x, y, tx, w, size, col, an)
        return size

    def wrap(s, tx, w, size, width):
        L = ['']
        for q in tx.split(' '):
            if L[-1] and s.w(L[-1] + ' ' + q, w, size) > width:
                L.append(q)
            else:
                L[-1] = (L[-1] + ' ' + q).strip()
        return L

    def lines(s, x, y, tx, w, size, width, col=WHITE, an='ls', step=1.28):
        "Words in lines of a width, and the line behind them"
        for q in s.wrap(tx, w, size, width):
            s.text(x, y, q, w, size, col, an)
            y += round(size * step)
        return y

    def rule(s, y, x0=20, x1=460):
        s.mask(lambda d, z: d.rectangle((0, 0, (x1 - x0) * z, z), fill=255), (58, 62, 70), 0.8, (x0, y, x1, y + 1))

    def header(s, title, back=True, y=30, x=None, right=()):
        if back:
            s.small('back', 32, y)
        for i, n in enumerate(reversed(right)):
            s.small(n, 448 - 54 * i, y)
        s.fit(
            x if x is not None else (66 if back else 20),
            y,
            title,
            'SemiBold',
            28,
            (430 if not right else 398 - 54 * len(right)) - (66 if back else 20),
            an='lm',
        )

    def out(s):
        return d565(q565(np.asarray(s.im).astype('f4'))).astype('u1')


class Ic:
    "Strokes on a grid of 24 points around the middle"

    def __init__(s, d, k, R, z, lw):
        s.d, s.k, s.R, s.z, s.lw = d, k, R, z, lw * k

    def p(s, x, y):
        return ((s.R + x * s.z) * s.k, (s.R + y * s.z) * s.k)

    def line(s, *pts):
        q = [s.p(*a) for a in pts]
        s.d.line(q, fill=255, width=round(s.lw), joint='curve')
        r = s.lw / 2
        for x, y in (q[0], q[-1]):
            s.d.ellipse((x - r, y - r, x + r, y + r), fill=255)

    def circ(s, x, y, r, fill=False):
        a, b = s.p(x - r, y - r), s.p(x + r, y + r)
        s.d.ellipse((*a, *b), outline=255, fill=255 if fill else None, width=round(s.lw))

    def arc(s, x, y, r, a0, a1):
        s.line(
            *[
                (x + r * math.cos(math.radians(a0 + (a1 - a0) * i / 40)), y + r * math.sin(math.radians(a0 + (a1 - a0) * i / 40)))
                for i in range(41)
            ]
        )

    def rr(s, x0, y0, x1, y1, r, fill=False):
        s.d.rounded_rectangle((*s.p(x0, y0), *s.p(x1, y1)), r * s.z * s.k, outline=255, fill=255 if fill else None, width=round(s.lw))


def star(i, fill):
    q = [
        ((10 if a % 2 == 0 else 4.4) * math.sin(a * math.pi / 5), 0.8 - (10 if a % 2 == 0 else 4.4) * math.cos(a * math.pi / 5))
        for a in range(10)
    ]
    if fill:
        i.d.polygon([i.p(*a) for a in q], fill=255)
    i.line(*q, q[0], q[1])


def moon(i):
    i.line(
        *[(9 * math.cos(math.radians(a)), 9 * math.sin(math.radians(a))) for a in range(20, 251, 6)],
        *[(5.2 + 7.4 * math.cos(math.radians(a)), -3.6 + 7.4 * math.sin(math.radians(a))) for a in range(214, 80, -6)],
        (9 * math.cos(math.radians(20)), 9 * math.sin(math.radians(20))),
    )


def grid(i):
    [i.rr(x, y, x + 7.5, y + 7.5, 2) for x in (-9, 1.5) for y in (-9, 1.5)]


def single(i):
    i.rr(-5, -8, 5, 8, 2.5)
    i.line((-10, -5), (-10, 5))
    i.line((10, -5), (10, 5))


def menu(i):
    [i.line((-9, y), (9, y)) for y in (-6.5, 0, 6.5)]


def bulb(i):
    i.arc(0, -2.5, 6.8, 130, 410)
    i.line((-4.3, 2.8), (-3, 6))
    i.line((4.3, 2.8), (3, 6))
    i.line((-3, 6), (3, 6))
    i.line((-2, 9.5), (2, 9.5))


def thermo(i):
    i.arc(0, 6, 4.2, -52, 232)
    i.line((-2.6, 2.7), (-2.6, -7.4))
    i.arc(0, -7.4, 2.6, 180, 360)
    i.line((2.6, -7.4), (2.6, 2.7))
    i.circ(0, 6, 1.5, True)
    i.line((0, 6), (0, -3))


def washer(i):
    i.rr(-8.5, -10, 8.5, 10, 2.5)
    i.circ(0, 2, 5)
    i.line((-5, -6.4), (-4.9, -6.4))
    i.line((1, -6.4), (5, -6.4))


def plug(i):
    i.circ(0, 0, 9.5)
    i.line((-3.4, -1), (-3.4, 1))
    i.line((3.4, -1), (3.4, 1))


def window(i):
    i.rr(-9, -9.5, 9, 9.5, 1.5)
    i.line((0, -9), (0, 9))
    i.line((-4, 0), (-3.9, 0))
    i.line((4, 0), (3.9, 0))


def power(i):
    i.arc(0, 1, 8.5, -58, 238)
    i.line((0, -10), (0, -1.5))


def warn(i):
    i.line((0, -8.5), (9.8, 8), (-9.8, 8), (0, -8.5), (0.5, -7.7))
    i.line((0, -2.2), (0, 2.6))
    i.circ(0, 5.2, 0.45, True)


def reset(i):
    i.arc(0, 0.5, 8, -150, 130)
    i.line((-8.6, -9), (-7.4, -3.2), (-1.8, -4.2))


def bean(i, fill):
    c, s_ = math.cos(0.6), math.sin(0.6)
    q = [
        (6.6 * math.cos(a) * c + 9.6 * math.sin(a) * s_, -6.6 * math.cos(a) * s_ + 9.6 * math.sin(a) * c)
        for a in np.linspace(0, 2 * math.pi, 40)
    ]
    if fill:
        i.d.polygon([i.p(*a) for a in q], fill=255)
    else:
        i.line(*q, q[0], q[1])
    w = i.lw
    r = [((1.9 * math.sin(v * 2.6)) * c + v * 9.4 * s_, -(1.9 * math.sin(v * 2.6)) * s_ + v * 9.4 * c) for v in np.linspace(-1, 1, 24)]
    i.d.line([i.p(*a) for a in r], fill=0 if fill else 255, width=round(w))


def door(i):
    i.rr(-7, -10, 7, 10, 1.5)
    i.line((3.4, 0), (3.5, 0))


def drop_(i):
    i.line(*[(x, y) for x, y in ((0, -9.5), (-3.4, -4.6), (-5.8, -0.8))])
    i.line((0, -9.5), (3.4, -4.6), (5.8, -0.8))
    i.arc(0, 2.6, 6.7, -31, 211)


def fan(i):
    i.circ(0, 0, 1.9)
    for k in range(3):
        a = k * 2 * math.pi / 3 - 0.5
        i.line(
            *[
                (r * math.cos(a + q), r * math.sin(a + q))
                for r, q in ((2.6, 0), (6, -0.42), (9.6, -0.22), (9.8, 0.28), (7.4, 0.62), (4.4, 0.66), (2.6, 0.5))
            ]
        )


def energy(i):
    i.line((2.5, -10), (-5.5, 1.5), (0.2, 1.5), (-2.5, 10), (5.5, -2), (-0.2, -2), (2.5, -10), (1.9, -9.1))


def person(i):
    i.circ(0, -4.6, 4.1)
    i.arc(0, 9.6, 8.4, 195, 345)


def motion(i):
    i.circ(1.5, -7.6, 1.7, True)
    i.line((-4.6, -1.6), (-1, -4), (2.4, -2.4), (4, 1), (7.6, 1.4))
    i.line((1.4, -2.2), (-0.8, 3), (3, 5.4), (3, 10))
    i.line((-0.8, 3), (-3, 6.6), (-7, 7.2))


def cover(i):
    i.line((-9, -9.5), (9, -9.5))
    i.rr(-7.5, -9.5, 7.5, 3.5, 0.5)
    i.line((-7.5, -5), (7.5, -5))
    i.line((-7.5, -0.8), (7.5, -0.8))
    i.line((0, 3.5), (0, 9))


def other(i):
    i.rr(-8.5, -8.5, 8.5, 8.5, 3)
    i.circ(0, 0, 2.6, True)


def pencil(i):
    i.line((-8, 8), (-6.8, 2.8), (4.6, -8.6), (8.6, -4.6), (-2.8, 6.8), (-8, 8), (-7.4, 7.8))
    i.line((1.8, -5.8), (5.8, -1.8))


def check(i):
    i.line((-8.5, 0.5), (-2.6, 6.4), (8.5, -6))


def shift(i):
    i.line((0, -9), (-8, -0.6), (-3.6, -0.6), (-3.6, 7), (3.6, 7), (3.6, -0.6), (8, -0.6), (0, -9), (-0.6, -8.4))


def erase(i):
    i.line((-10, 0), (-4, -7), (10, -7), (10, 7), (-4, 7), (-10, 0), (-9.5, -0.6))
    i.line((0, -2.6), (5.2, 2.6))
    i.line((5.2, -2.6), (0, 2.6))


def speaker(i):
    i.line((-9, -3.4), (-5, -3.4), (0, -8), (0, 8), (-5, 3.4), (-9, 3.4), (-9, -3.4), (-8.5, -3.4))
    i.arc(0, 0, 4.8, -42, 42)
    i.arc(0, 0, 9, -42, 42)


def chip(i):
    i.rr(-6, -6, 6, 6, 1.5)
    for v in (-3, 3):
        for a, b in ((6, 9.5), (-6, -9.5)):
            i.line((v, a), (v, b))
            i.line((a, v), (b, v))


def waves(i):
    [i.arc(0, 7, r, 225, 315) for r in (5, 9.5, 14)]
    i.circ(0, 7, 1, True)


def screen(i):
    i.rr(-10, -7.5, 10, 5, 2)
    [i.circ(x, 9, 0.4, True) for x in (-6, -2, 2, 6)]


def image(i):
    i.rr(-9.5, -8, 9.5, 8, 2)
    i.line((-9.5, 4.5), (-3.6, -1.4), (0.8, 3), (4, 0), (9.5, 5))
    i.circ(4.2, -3.6, 1.1)


def jug(i):
    i.rr(-8, -6, 3.5, 10, 2)
    i.rr(-5.5, -10, 1, -6, 1)
    i.line((3.5, -3.6), (7, -3.6), (8.4, -2), (8.4, 4))
    i.line((-8, 2), (-4.6, 0.6), (0, 3), (3.5, 1.6))


def cartridge(i):
    i.rr(-5.5, -7, 5.5, 4, 1.8)
    i.rr(-2.6, -10.5, 2.6, -7, 0.8)
    [i.line((x, -3.6), (x, 0.6)) for x in (-1.8, 1.8)]
    i.line((0, 6.4), (-1.9, 9.0))
    i.line((0, 6.4), (1.9, 9.0))
    i.arc(0, 9.4, 2.0, -12, 192)


def brewer(i):
    i.rr(-7.5, -9, 7.5, 9, 2.5)
    i.circ(0, -2, 4)
    i.line((-3.6, 5.6), (3.6, 5.6))
    i.line((-10.6, -3), (-10.6, 2.4))
    i.line((10.6, -3), (10.6, 2.4))


def lime(i):
    drop_(i)
    i.line(*[(3.3 * math.sin(a), 2.6 + 3.3 * math.cos(a)) for a in np.linspace(0, 2 * math.pi, 7)])


def drawer(i):
    "Grounds container with a puck above it"
    i.line((-9.4, -1.4), (9.4, -1.4))
    i.line((-7.8, -1.4), (-6.6, 6.6), (-4.8, 8.6), (4.8, 8.6), (6.6, 6.6), (7.8, -1.4))
    i.line(*[(4.0 * math.cos(a), -6.6 + 1.9 * math.sin(a)) for a in np.linspace(0, 2 * math.pi, 41)])


def globe(i):
    i.circ(0, 0, 9.5)
    i.line((-9.4, 0), (9.4, 0))
    i.line(*[(4.3 * math.cos(a), 9.4 * math.sin(a)) for a in np.linspace(0, 2 * math.pi, 41)])


def sun(i):
    i.circ(0, 0, 4.3)
    for a in np.arange(8) * math.pi / 4:
        i.line((7.4 * math.cos(a), 7.4 * math.sin(a)), (10 * math.cos(a), 10 * math.sin(a)))


def cloud(i, x=0, y=0, k=1.0):
    p = lambda a, b: (x + a * k, y + b * k)
    arc = lambda cx, cy, r, a0, a1: [
        p(cx + r * math.cos(math.radians(a)), cy + r * math.sin(math.radians(a))) for a in np.linspace(a0, a1, 24)
    ]
    i.line(*arc(-5.2, 3.2, 4.2, 90, 262), *arc(-0.6, -1.0, 5.2, 190, 338), *arc(5.6, 3.0, 4.4, 278, 450), p(-5.2, 7.4))


def partly(i):
    for a in np.radians((195, 240, 285, 330)):
        i.line((3.4 + 6.2 * math.cos(a), -2.8 + 6.2 * math.sin(a)), (3.4 + 8.0 * math.cos(a), -2.8 + 8.0 * math.sin(a)))
    i.arc(3.4, -2.8, 3.6, 175, 375)
    cloud(i, -1.2, 3.6, 0.84)


def rain(i):
    cloud(i, 0, -3.4, 0.92)
    for x in (-4.2, 0.4, 5.0):
        i.line((x, 6.6), (x - 1.5, 10.2))


def snow(i):
    cloud(i, 0, -3.4, 0.92)
    for x, y in ((-4.4, 7.2), (0.2, 10.0), (4.8, 7.2)):
        i.circ(x, y, 1.1, True)


def fog(i):
    cloud(i, 0, -3.4, 0.92)
    i.line((-7.6, 6.9), (5.4, 6.9))
    i.line((-4.4, 10.3), (8.0, 10.3))


def storm(i):
    cloud(i, 0, -3.4, 0.92)
    i.line((1.8, 1.6), (-1.6, 6.4), (2.2, 6.4), (-0.8, 11.0))


def jug_(i):
    "Milk container that is filled, readable with 20 points"
    i.rr(-8, -5, 4, 10, 2.5)
    i.rr(-5.5, -10, 1.5, -5, 1.5, True)
    i.line((4, -2.5), (8.5, -2.5), (8.5, 4))
    i.d.rectangle((*i.p(-7, 2.5), *i.p(3, 9)), fill=255)


def tap(i):
    "Water spout with a drop"
    i.line((-9.5, -7), (1, -7), (4.5, -5.5), (5.5, -2), (5.5, 1))
    i.line((-9.5, -10), (-9.5, -4))
    i.d.polygon([i.p(*q) for q in ((5.5, 3.5), (8.3, 8), (5.5, 10.6), (2.7, 8))], fill=255)


ICON = dict(
    chip=chip,
    waves=waves,
    screen=screen,
    image=image,
    jug=jug,
    cartridge=cartridge,
    drawer=drawer,
    brewer=brewer,
    lime=lime,
    globe=globe,
    sun=sun,
    jug_=jug_,
    cloud=cloud,
    partly=partly,
    rain=rain,
    snow=snow,
    fog=fog,
    storm=storm,
    tap=tap,
    door=door,
    drop=drop_,
    fan=fan,
    energy=energy,
    person=person,
    motion=motion,
    cover=cover,
    other=other,
    pencil=pencil,
    check=check,
    shift=shift,
    erase=erase,
    speaker=speaker,
    minus=lambda i: i.line((-9, 0), (9, 0)),
    back=lambda i: i.line((4, -8.5), (-4.5, 0), (4, 8.5)),
    fwd=lambda i: i.line((-3, -6.5), (3.5, 0), (-3, 6.5)),
    menu=menu,
    grid=grid,
    single=single,
    star=lambda i: star(i, 0),
    starf=lambda i: star(i, 1),
    plus=lambda i: (i.line((-9, 0), (9, 0)), i.line((0, -9), (0, 9))),
    bulb=bulb,
    thermo=thermo,
    washer=washer,
    plug=plug,
    window=window,
    moon=moon,
    power=power,
    warn=warn,
    reset=reset,
    bean=lambda i: bean(i, 0),
    beanf=lambda i: bean(i, 1),
)


def strip(on):
    "The four touch keys under the display, with the names of the language"

    def f():
        k = 4
        H = 52
        C = [SILVER, (120, 196, 245), (250, 170, 80), GOLD]
        im = Image.fromarray(fl.keystrip(on))
        d = ImageDraw.Draw(im)
        d.rectangle((0, 36, 480, 52), fill=(20, 20, 21))
        if on >= 0:
            x = 60 + 120 * on
            g = np.asarray(fl.keystrip(on))
            im.paste(Image.fromarray(g[36:, x - 60 : x + 60]).filter(ImageFilter.GaussianBlur(5)), (x - 60, 36))
            d = ImageDraw.Draw(im)
        for i, n in enumerate(('togo', 'cold', 'hot', 'fav')):
            d.text((60 + 120 * i, 44), t(n), font=F('Medium', 11), fill=C[i] if i == on else (104, 107, 112), anchor='mm')
        return np.asarray(im)

    return memo(('s', on, texts.L), f)


ease = fl.ease
# --- pages that the film uses, too
SIZES = (
    1.0,
    0.81,
    0.62,
)  # a drink is stored in three sizes; the chip only shifts them, fades between them and darkens by the table of colours


def carousel(names, pos, tint, title, acc, lit_star=('cappuccino', 'latte'), ui=1.0, extra=None, drinks=True):
    o = bg(tint, 240, 150.0)
    Q = []
    for i, n in enumerate(names):
        u = i - pos
        if abs(u) < 2.2:
            Q.append((abs(u), u, n))
    for _, u, n in sorted(Q, reverse=True):
        q = min(1, abs(u))
        x = 240 + math.copysign(1, u) * (170 * q + 150 * max(0, abs(u) - 1))
        yb = 236 - 14 * q
        r = drink(n)
        w = ease((q - 0.24) / 0.14) + ease((q - 0.62) / 0.14)
        d = 1 - 0.22 * ease(q)
        k = min(1, int(w))
        w -= k
        for s, a in ((0.5 * SIZES[k], 1.0), (0.5 * SIZES[k + 1], w)) if w < 0.5 else ((0.5 * SIZES[k + 1], 1.0), (0.5 * SIZES[k], 1 - w)):
            if a > 0.004:
                place(o, r, round(x) - 200 * s, round(yb) - 476 * s, s, dim=d, al=a)
    p = Pg(o)
    p.text(20, 30, t(title), 'SemiBold', 28, acc, an='lm', al=ui)
    p.small('grid', 394, 30, ui)
    p.small('menu', 448, 30, ui)
    for _, u, n in Q:
        a = max(0, 1 - abs(u) * 2.1)
        x = 240 + u * 130 if abs(u) > 0.002 else 240
        p.text(x, 272, t(n), 'SemiBold', 30, WHITE, 'ms', al=a * ui)
        p.text(x, 297, t('d_' + n) if 'd_' + n in texts.T else '', 'Medium', 20, GREY, 'ms', al=a * ui)
    N = len(names)
    x0 = 240 - (N - 1) * 8

    def dots(d, k):
        for i in range(N):
            w = max(0, 1 - abs(i - pos))
            c = (x0 + 16 * i + 4 * max(-1, min(1, i - pos))) * k
            d.rounded_rectangle((c - (3 + 4 * w) * k, 1 * k, c + (3 + 4 * w) * k, 7 * k), 3 * k, fill=int(135 + 120 * w))

    p.mask(dots, acc, ui, (0, 307, 480, 315))
    return p


def cup_at(slide):
    return 108 + 132 * slide, 190 + 46 * slide  # foot of the cup: on the recipe page 0, on the start page 1


def recipe(
    size=1,
    strength=2,
    coffee=65,
    milk=20.5,
    slide=0.0,
    press=0.0,
    fav=True,
    cup=True,
    name='cappuccino',
    changed=0.0,
    names=('small', 'medium', 'large'),
    rows=None,
    tint='hot',
):
    "changed 0..1: the key to save appears beside the start key"
    o = bg(tint, round(112 + 128 * slide), 150.0)
    a = 1 - slide
    x, yb = cup_at(slide)
    if cup:
        r = drink(name)
        k = next((0.5 * z for z in SIZES if (bounds(r)[3] - bounds(r)[1]) * 0.5 * z <= 150), 0.31)
        place(o, r, x - 200 * k, yb - 476 * k, k)
    p = Pg(o)
    if a <= 0.01:
        return p
    p.small('back', 32, 30, a)
    p.text(66, 30, t(name), 'SemiBold', 26, an='lm', al=a)
    p.small('reset', 394, 30, a)
    p.small('starf' if fav else 'star', 448, 30, a, sz=22)
    for i in range(5 * (strength >= -1)):
        p.icon(
            'beanf' if i <= strength else 'bean', 36 + i * 36, 225, 28, AMBER if i <= strength else (150, 156, 166), 2.0, a
        )  # row of 190 x 56: a touch at the left or right is one step
    X = 216
    W = 248
    dx = int(round(40 * slide))
    choice(p, X + dx, 58, W, [t(n) for n in names], size, a)
    for k, (l, v, u, q) in enumerate(
        rows or ((t('coffee_'), str(round(coffee)), 'ml', (coffee - 20) / 100), (t('milk_'), num(milk), 's', milk / 45))
    ):
        y = 138 + 62 * k
        p.text(X + dx, y + 9, l, 'Medium', 21, GREY, 'ls', a)
        uw = p.w(u, 'Medium', 20)
        p.text(X + dx + W, y + 9, u, 'Medium', 20, GREY, 'rs', a)
        p.text(X + dx + W - uw - 6, y + 9, v, 'SemiBold', 30, WHITE, 'rs', a)
        p.bar(X + dx, y + 29, W, q, a, True)
    g = int(round(2 * press))
    w = int(round(446 - 228 * changed))
    p.key('start', 18 + g, 250 + g, w - 2 * g, t('start'), a, 24)
    if changed > 0.02:
        x = int(round(246 + 20 * (1 - changed)))
        p.key('side', x, 250, 218, t('save'), a * changed)
    return p


def choice(p, x, y, w, L, on, al=1.0):
    "A groove with a copper slider on the chosen one, 56 points high"
    p.put('choice', x, y, w, al)
    W = [max(40, p.w(n, 'Medium', 18) + 18) for n in L]
    k = (w - 6) / sum(W)
    W = [q * k for q in W]
    for i, n in enumerate(L):
        u = x + 3 + sum(W[:i])
        if i == on:
            p.put('choice-chosen', round(u), y + 3, round(W[i]), al)
        w, s = next(
            (
                (w, s)
                for w, s in ((('SemiBold', 22),) if i == on else ()) + (('Medium', 20), ('Medium', 18), ('Medium', 15))
                if p.w(n, w, s) <= W[i] - 14
            ),
            ('Medium', 15),
        )
        p.text(round(u + W[i] / 2), y + 28, n, w, s, DARK if i == on else WHITE, 'mm', al)
