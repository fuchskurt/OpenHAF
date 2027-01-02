import sys, os, subprocess, math, numpy as np
from PIL import Image, ImageDraw, ImageFont
from render.films.parts import *
from render.common.look import glow_xy
from render.films import flow
from render.common import texts
from render.controls import controls

FD = '/usr/share/fonts/opentype/inter/'
SIZES_ = dict(Light=(116,), Medium=(66, 44, 26, 21, 20, 18, 15), SemiBold=(30, 27, 22))  # the fonts of the display


def F(w, s):
    "The largest font of the display up to this size; those of the strip below it are free"
    return ImageFont.truetype(f'{FD}InterDisplay-{w}.otf', s if s < 15 else next((q for q in SIZES_[w] if q <= s), SIZES_[w][-1]))


WHITE = (246, 247, 249)
GREY = (196, 201, 209)
AMBER = (246, 178, 92)
ICEB = (132, 200, 240)
DARK = (42, 22, 5)
INK = (255, 197, 118)


def text(d, xy, s, font, fill, anchor='ls'):
    d.text(xy, s, font=font, fill=fill, anchor=anchor)


def tr(x):
    "German text to the chosen language; all pairs are in `render.common.texts`"
    if texts.L == 0 or x is None:
        return x
    if x not in TR:
        print('no text:', x, flush=True)
    return TR.get(x, x)


TR = {}
for a_, b_ in texts.T.values():
    TR[a_] = b_
NUL = type('N', (), dict(stdin=type('S', (), dict(write=lambda s, b: 0, close=lambda s: 0))(), wait=lambda s: 0))


class Film:
    FPS = 60

    def __init__(s, name, title, tint, ves=None, key=2, pick=()):
        s.name = name
        s.title = title
        s.tint = tint
        s.v = ves
        s.key = key
        s.acc = ICEB if tint == 'cold' else AMBER
        s.n = 0
        s.pick = pick
        s.shots = [[], []]
        s.pipe = None

    def open(s):
        s.pipe = []
        for l in ('de', 'en'):
            d = f'{OUTM}/{l}'
            os.makedirs(d, exist_ok=True)
            s.pipe.append(
                NUL()
                if LOOK
                else subprocess.Popen(
                    [
                        'ffmpeg',
                        '-y',
                        '-loglevel',
                        'error',
                        '-f',
                        'rawvideo',
                        '-pix_fmt',
                        'rgb24',
                        '-s',
                        '480x372',
                        '-r',
                        str(s.FPS),
                        '-i',
                        '-',
                        '-vf',
                        'scale=960:-2:flags=neighbor',
                        '-c:v',
                        'libx264',
                        '-crf',
                        '18',
                        '-preset',
                        'medium',
                        '-threads',
                        '2',
                        '-pix_fmt',
                        'yuv420p',
                        '-movflags',
                        '+faststart',
                        f'{d}/{s.name}.mp4',
                    ],
                    stdin=subprocess.PIPE,
                )
            )

    def frames(s, N):
        for f in range(N):
            if LOOK and f not in s.pick:
                continue
            s.n = f
            yield f

    def add(s, img, state, num, unit, of, frac, button='Stopp', title=None, lab=None):
        "One picture of 1/60 s, in both languages"
        if s.pipe is None:
            s.open()
        p = s.n in s.pick
        s.n += 1
        if LOOK and not p:
            return
        for l in (0, 1):
            texts.lang(l)
            q = d565(q565(s.gui(img, state, num, unit, of, frac, button, title))).astype('u1')
            a = np.vstack([q, keystrip_(s.key)])
            s.pipe[l].stdin.write(a.tobytes())
            if p:
                s.shots[l].append(a)
        texts.lang(0)

    def gui(s, img, state, num, unit, of, frac, button='Stopp', title=None):
        "Texts at the left: 16..200"
        im = Image.fromarray(img.clip(0, 255).astype('u1'))
        d = ImageDraw.Draw(im)
        num = None if num is None else num if texts.L == 0 else num.replace(',', '.')
        text(d, (18, 44), tr(title or s.title), F('SemiBold', 28), WHITE)
        y = 75
        for ln in tr(state).split('\n'):
            text(d, (18, y), ln, F('Medium', 21), s.acc)
            y += 26
        if num is not None:
            f = F('Medium', 66)
            text(d, (16, 182), num, f, WHITE)
            text(d, (16 + d.textlength(num, font=f) + 8, 182), unit, F('Medium', 26), GREY)
        if button == 'Mehr':
            of = 'Guten Genuss'
        if of:
            text(
                d,
                (18, 211),
                tr('von') + of[3:]
                if of.startswith('von ') and texts.L == 0
                else 'of' + of[3:].replace(',', '.')
                if of.startswith('von ')
                else tr(of),
                F('Medium', 20),
                GREY,
            )
        if frac is not None and button not in ('Mehr', 'Fertig'):
            im = controls.bar(im, 18, 227, 162, frac)
            d = ImageDraw.Draw(im)
        if button:
            im = keys_(im, button)
            d = ImageDraw.Draw(im)
        return np.asarray(im).astype('f4')

    def save(s):
        for q in s.pipe:
            q.stdin.close()
            q.wait()
        for l, i in zip(('de', 'en'), s.shots):
            if i:
                Image.fromarray(np.hstack([np.pad(a, ((0, 0), (0, 8), (0, 0))) for a in i])).save(
                    f'{OUTM}/{l}/{s.name}.png' if not LOOK else f'look_{s.name}_{l}.png', optimize=True
                )
        if LOOK:
            return
        keep(s.name)
        print(s.name, s.n, 'pictures', flush=True)
        PARTS.clear()


OUTM = 'films'
LOOK = bool(os.environ.get('LOOK'))
_ks = {}


def keystrip_(on):
    "The touch keys with the names of the language"
    k = (on, texts.L)
    if k not in _ks:
        C = [(214, 221, 230), (120, 196, 245), (250, 170, 80), (240, 200, 110)]
        im = Image.fromarray(keystrip(on))
        d = ImageDraw.Draw(im)
        d.rectangle((0, 36, 480, 52), fill=(20, 20, 21))
        for i, n in enumerate(('togo', 'cold', 'hot', 'fav')):
            d.text((60 + 120 * i, 44), texts.t(n), font=F('Medium', 11), fill=C[i] if i == on else (104, 107, 112), anchor='mm')
        _ks[k] = np.asarray(im)
    return _ks[k]


def keys_(im, b):
    "The keys below the texts: stop with its red light, a side key, or the copper one with the small disc for more"
    b_ = tr('Fertig' if b == 'Mehr' else b)
    f = F('SemiBold', 22)
    if b in ('Stopp', 'Abbrechen'):
        w = max(162, round(f.getlength(b_)) + 68)
        im = controls.put(im, 'keys/stop', 18, 242, w)
        text(ImageDraw.Draw(im), (18 + (w + 31) / 2, 272), b_, f, WHITE, 'mm')
    elif b in ('Später', 'Weiter'):
        im = controls.put(im, 'keys/side', 18, 242, 162)
        text(ImageDraw.Draw(im), (99, 272), b_, f, WHITE, 'mm')
    else:
        im = controls.put(im, 'keys/start', 18, 242, 104)
        text(ImageDraw.Draw(im), (70, 272), b_, f, DARK, 'mm')
        if b == 'Mehr':
            im = controls.put(im, 'keys/round', 132, 242)
            d = ImageDraw.Draw(im)
            d.line((153, 272, 171, 272), fill=INK, width=2)
            d.line((162, 263, 162, 281), fill=INK, width=2)
    return im


def keystrip(on):
    "The four touch keys under the display: not a part of the picture"
    k = 4
    H = 52
    im = Image.new('RGB', (480 * k, H * k), (20, 20, 21))
    d = ImageDraw.Draw(im)
    d.rectangle((0, 0, 480 * k, 2 * k), fill=(0, 0, 0))
    C = [(225, 230, 236), (120, 196, 245), (250, 170, 80), (240, 196, 84)]
    L = ['To go', 'Kalt', 'Heiß', 'Favoriten']
    for i in range(4):
        cx = (60 + 120 * i) * k
        cy = 19 * k
        c = C[i] if i == on else (88, 90, 94)
        w = int(1.7 * k)
        if i == on:
            gl = Image.new('L', im.size, 0)
            ImageDraw.Draw(gl).ellipse((cx - 34 * k, cy - 20 * k, cx + 34 * k, cy + 24 * k), fill=62)
            from PIL import ImageFilter

            im.paste(Image.new('RGB', im.size, c), (0, 0), gl.filter(ImageFilter.GaussianBlur(11 * k)))
            d = ImageDraw.Draw(im)
        if i == 0:
            d.polygon(
                [(cx - 6 * k, cy - 5 * k), (cx + 6 * k, cy - 5 * k), (cx + 4.5 * k, cy + 10 * k), (cx - 4.5 * k, cy + 10 * k)],
                outline=c,
                width=w,
            )
            d.line([(cx - 8 * k, cy - 7 * k), (cx + 8 * k, cy - 7 * k)], fill=c, width=int(2.4 * k))
        if i == 1:
            for a in range(3):
                x, y = math.cos(a * math.pi / 3 + math.pi / 2) * 10 * k, math.sin(a * math.pi / 3 + math.pi / 2) * 10 * k
                d.line([(cx - x, cy + 1 * k - y), (cx + x, cy + 1 * k + y)], fill=c, width=w)
            for a in range(6):
                t = a * math.pi / 3 + math.pi / 2
                px, py = cx + math.cos(t) * 6.3 * k, cy + 1 * k + math.sin(t) * 6.3 * k
                for q in (-0.7, 0.7):
                    d.line([(px, py), (px + math.cos(t + q) * 3.6 * k, py + math.sin(t + q) * 3.6 * k)], fill=c, width=w)
        if i == 2:
            d.rounded_rectangle((cx - 8 * k, cy + 0 * k, cx + 5 * k, cy + 11 * k), 3 * k, outline=c, width=w)
            d.arc((cx + 2 * k, cy + 2 * k, cx + 10 * k, cy + 8 * k), -90, 90, fill=c, width=w)
            for q in (-4, 1):
                d.line([(cx + q * k + math.sin(t / 3) * 1.2 * k, cy - 3 * k - t * k * 0.55) for t in range(13)], fill=c, width=w)
        if i == 3:
            d.polygon(
                [
                    (
                        cx + (10 if a % 2 == 0 else 4.3) * k * math.sin(a * math.pi / 5),
                        cy + 1.5 * k - (10 if a % 2 == 0 else 4.3) * k * math.cos(a * math.pi / 5),
                    )
                    for a in range(10)
                ],
                outline=c,
                width=w,
            )
        d.text((cx, 43 * k), L[i], font=F('Medium', 11 * k), fill=c, anchor='mm')
    return np.asarray(im.resize((480, H), Image.LANCZOS))


YS, XS = np.mgrid[0:320, 0:480].astype('f4')


def blend(out, src, a):
    m = a[..., None]
    out[...] = out * (1 - m) + src * m


def bil(src, x, y):
    h, w = src.shape[:2]
    x = np.clip(x, 0, w - 1.001)
    y = np.clip(y, 0, h - 1.001)
    i = x.astype(int)
    j = y.astype(int)
    fx = x - i
    fy = y - j
    if src.ndim == 3:
        fx = fx[..., None]
        fy = fy[..., None]
    return (src[j, i] * (1 - fx) + src[j, i + 1] * fx) * (1 - fy) + (src[j + 1, i] * (1 - fx) + src[j + 1, i + 1] * fx) * fy


def full(a, box, fillv=0.0):
    o = np.full((320, 480) + a.shape[2:], fillv, 'f4')
    x0, y0, x1, y1 = box
    o[y0:y1, x0:x1] = a
    return o


class Level:
    "Surface pictures of some levels, and the edge between them at any level"

    def __init__(s, ves, names, above, below, cup=False, feather=6.0):
        s.v = ves
        s.above = above
        s.below = below
        s.cup = cup
        s.fe = feather
        s.S = []
        b = ves.box
        for k, n in enumerate(names):
            cx, cy, A, B = ves.ell(ves.lv[k])
            t = (
                max(b[0], int(cx - A - 9)),
                max(b[1], int(cy - B - above - 1)),
                min(b[2], int(cx + A + 10)),
                min(b[3], int(cy + B + below + 2)),
            )
            p, t = ves.bake(n, t)
            s.S.append((p, t, (cx, cy, A, B)))
        if cup:
            r, z = ves.j['rim']
            s.rim = ves.ell(z, r)

    def aperture(s):
        cx, cy, A, B = s.rim
        return np.clip((1 - np.hypot((XS + 0.5 - cx) / A, (YS + 0.5 - cy) / B)) * B * 1.2 + 0.5, 0, 1)

    def nearwall(s, cx, cy, A, B):  # 1 above the lower half of the rim
        u = np.clip((XS + 0.5 - cx) / A, -1, 1)
        return np.clip(cy + B * np.sqrt(1 - u * u) - YS + 0.0, 0, 1) * (np.abs((XS + 0.5 - cx) / A) < 1)

    def pick(s, z):
        k = int(np.clip(np.searchsorted(s.v.lv, z) - 1, 0, len(s.S) - 2))
        t = float(np.clip((z - s.v.lv[k]) / (s.v.lv[k + 1] - s.v.lv[k]), 0, 1))
        return k, t

    def sample(s, k, E):
        p, t, e = s.S[k]
        x = (XS + 0.5 - E[0]) / E[2] * e[2] + e[0] - t[0] - 0.5
        yy = YS + 0.5 - E[1]
        q = np.clip(yy, -E[3], E[3])
        y = q / E[3] * e[3] + (yy - q) + e[1] - t[1] - 0.5
        return bil(p, x, y)

    def draw(s, out, z, extra=None):
        "patch of the surface; outside of the ellipse it fades into the pictures below it"
        E = s.v.ell(z)
        k, t = s.pick(z)
        u = (XS + 0.5 - E[0]) / E[2]
        yy = YS + 0.5 - E[1]
        e = np.sqrt(np.clip(1 - u * u, 0, 1)) * E[3]
        side = 0 if s.cup else 6.0
        up = np.clip(1 - (-e - yy) / max(s.above, 1), 0, 1)
        up = np.where(-e - yy < 0.0, 1, up**1.3)
        dn = np.clip((e + s.below - yy) / s.fe + 0.0, 0, 1)
        a = up * dn * np.clip((1 - np.abs(u)) * E[2] + 0.5 + side, 0, 1)
        if s.cup:
            a = a * s.aperture()
        if extra is not None:
            a = a * extra
        m = a > 0.003
        src = np.zeros_like(out)
        q0 = s.sample(k, E)
        src = q0 * (1 - t) + s.sample(k + 1, E) * t if t > 0.01 else q0
        blend(out, src, a)
        return E


BOX = [0, 0, 480, 320]


def under(E, feather=0.5, dy=0.0, wave=None):
    "1 below the front arc of a level"
    u = np.clip((XS + 0.5 - E[0]) / E[2], -1, 1)
    y = E[1] + E[3] * np.sqrt(1 - u * u) + dy
    y = y if wave is None else y + wave
    return np.clip((YS + 0.5 - y) / (2 * feather) + 0.5, 0, 1) * ((XS >= BOX[0]) & (XS < BOX[2]))


def rip(out, R, E, k, clip=None, white=(255, 255, 255), gain=(0.6, 0.55)):
    hi, lo, w, h = R
    K = win(E[0] - E[2] - 3, E[1] - E[3] - 3, E[0] + E[2] + 3, E[1] + E[3] + 3)
    out, clip = out[K], cl(clip, K)
    u = (XS[K] + 0.5 - E[0]) / E[2] * (w - 3) + w
    v = (YS[K] + 0.5 - E[1]) / E[3] * (h - 3) + h
    m = (u > 0) & (u < 2 * w) & (v > 0) & (v < 2 * h)
    for arr, c, g in ((lo, (0, 0, 0), gain[1]), (hi, white, gain[0])):
        a = np.where(m, bil(arr[k % len(arr)], u, v), 0) * g
        a = a if clip is None else a * clip
        blend(out, np.array(c, 'f4'), a)


def win(x0, y0, x1, y1):
    "slice of the display around a part"
    x0, y0, x1, y1 = max(0, int(x0)), max(0, int(y0)), min(480, int(x1) + 1), min(320, int(y1) + 1)
    return None if x1 <= x0 or y1 <= y0 else np.s_[y0:y1, x0:x1]


def cl(c, k):
    return c if c is None or np.isscalar(c) else c[k]


class Stream:
    "24 pictures of 1/60 s, L8 with alpha; the last row is the place of impact"

    def __init__(s, film, what, seed):
        o, cx = flow.make(what, seed)
        o = l8(film, f'strahl_{what}{seed}', o)
        s.foot = [cx - 0.5, o.shape[1] - 1]
        a = o[..., 3]
        s.P = list(np.where(a[..., None] > 0.004, o[..., :3] / np.maximum(a, 0.004)[..., None], 0) * 255)
        s.A = list(a)

    def draw(s, out, x, y, k, top=0.0, end=None, clip=None, gloss=None, alpha=1.0, width=1.0):
        "x, y: place of impact; top: the tail of a stream that ends; end: the front of one that begins"
        p, a = s.P[k % len(s.P)], s.A[k % len(s.P)]
        K = win(x - p.shape[1] * width / 2 - 2, 0, x + p.shape[1] * width / 2 + 2, y + 3)
        if K is None:
            return
        out, clip, gloss = out[K], cl(clip, K), cl(gloss, K)
        X = (XS[K] - x) / width + s.foot[0]
        Y = YS[K] - y + s.foot[1]
        m = (X >= -0.5) & (X < p.shape[1] - 0.5) & (Y < p.shape[0] - 1)
        Y = np.maximum(Y, 0)
        al = np.where(m, bil(a, X, Y), 0) * alpha
        if end is not None:
            al *= np.clip((end - YS[K]) / 5, 0, 1)
        if top > 0:
            al *= np.clip((YS[K] - top) / 5, 0, 1)
        if clip is not None:
            al *= clip
        src = bil(p, X, Y)
        if gloss is not None:
            src = np.minimum(255, src * 0.93 + gloss)
        blend(out, src, al)


class Drops:
    def __init__(s, film, what, dark=1.0):
        c, a = rd('drop_' + what)
        c = (
            c * np.array((dark, dark * 0.8, dark * 0.8), 'f4')
            if dark < 1
            else c * np.array((0.95, 0.62, 0.36), 'f4')
            if what == 'coffee'
            else c
        )
        w = c.shape[1] // 3
        cc = np.clip(c / np.maximum(a, 0.02)[..., None], 0, 1) * (a > 0.01)[..., None]
        q = l8(film, 'tropfen_' + what, np.stack([np.dstack([np.minimum(c, a[..., None]), a])[:, i * w : (i + 1) * w] for i in range(3)]))
        s.P = [(np.clip(p[..., :3] / np.maximum(p[..., 3:], 0.004), 0, 1) * 255, p[..., 3]) for p in q]

    def draw(s, out, x, y, i=1, sc=1.0, alpha=1.0, clip=None, gloss=None):
        p, a = s.P[i]
        K = win(x - p.shape[1] * sc / 2 - 2, y - p.shape[0] * sc / 2 - 2, x + p.shape[1] * sc / 2 + 2, y + p.shape[0] * sc / 2 + 2)
        if K is None:
            return
        out, clip, gloss = out[K], cl(clip, K), cl(gloss, K)
        X = (XS[K] - x) / sc + p.shape[1] / 2 - 0.5
        Y = (YS[K] - y) / sc + p.shape[0] / 2 - 0.5
        m = (X >= 0) & (X < p.shape[1] - 1) & (Y >= 0) & (Y < p.shape[0] - 1)
        al = np.where(m, bil(a, X, Y), 0) * alpha
        al = al if clip is None else al * clip
        src = bil(p, X, Y)
        blend(out, src if gloss is None else np.minimum(255, src + gloss), al)


class Steam:
    def __init__(s, film, what):
        L = np.load(f'r/steam_{what}.npy')
        put(film, 'dampf_' + what, 'haze', (L * 255 + 0.5).astype('u1'))
        s.L = L

    def draw(s, out, cx, yb, t, strength, col=(232, 236, 242), w=2.0):
        L = s.L
        n = len(L)
        f = (t * 10) % n
        k = int(f)
        q = f - k
        im = L[k] * (1 - q) + L[(k + 1) % n] * q
        K = win(cx - im.shape[1] * w / 2 - 2, yb - im.shape[0] * w - 2, cx + im.shape[1] * w / 2 + 2, yb + 2)
        if K is None or strength <= 0:
            return
        out = out[K]
        X = (XS[K] - cx) / w + im.shape[1] / 2
        Y = (YS[K] - yb) / w + im.shape[0]
        m = (X >= 0) & (X < im.shape[1] - 1) & (Y >= 0) & (Y < im.shape[0] - 1)
        blend(out, np.array(col, 'f4'), np.where(m, bil(im, X, Y), 0) * strength)


ease = lambda x: float(np.clip(x, 0, 1) ** 2 * (3 - 2 * np.clip(x, 0, 1)))


def de(x, n=0):
    return f'{x:.{n}f}'.replace('.', ',')
