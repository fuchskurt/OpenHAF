"""Films of care and hand movements, 60 pictures per second, both languages: guides NAME...   LOOK=1 draws only the chosen pictures.
A part is one picture with depth; it is moved as a whole, so a film needs no stored frames."""

import sys
from render.scene import care_camera as cg
from render.films.film import *
from render.films import film as FM
from render.films.films import ends, share, onoff, Impact, drops as dropsat
from render.common.look import glow

O = (0, 0, 0)
lerp = lambda a, b, q: tuple(x + (y - x) * q for x, y in zip(a, b))
mv = lambda t, a, b: ease((t - a) / (b - a))


depth = lambda Z: np.where(Z > 900, 255, np.floor(np.clip((Z + 38) * 3.0, 0, 254)))  # as stored: one byte


class Part:
    def __init__(s, f, v, n, z=True):
        d = np.load(f'care/{v}_{n}.npz')
        c = (d['rgb'] / 65535.0).astype('f4')
        s.Z = d['z']
        s.p = d['p'].astype('f4')
        a = np.maximum(d['a'] / 65535.0, c.max(2)).astype('f4')
        E = np.pad(s.Z, 1, constant_values=999.0)
        E = np.min([E[1 + j : E.shape[0] - 1 + j, 1 + i : E.shape[1] - 1 + i] for j in (-1, 0, 1) for i in (-1, 0, 1)], 0)
        s.Z = np.where((s.Z > 900) & (a > 0.02), E, s.Z)
        s.x, s.y = int(d['box'][0]), int(d['box'][1])
        s.dim = 1.0
        if n == 'machine':  # the back of the machine fades into the dark, also before the edge of the display
            h, w = a.shape
            far = {'m': (4, 22), 'z': (6, 20), 'r': (8, 30), 'h': (22, 44)}[v]
            X = s.x + np.arange(w)[None]
            Y = s.y + np.arange(h)[:, None]
            k = (1 - ss(*far, s.p[..., 1])) * ss(479, 436, X) * (1 if v == 'm' else ss(0, 26, Y))
            k = np.where(s.Z > 900, ss(479, 436, X), k)
            c = c * k[..., None]
            a = np.where(s.Z > 900, a * k, np.maximum(a * ss(0, 0.5, k), c.max(2)))
        if (v, n) == ('z', 'unit'):  # the machine hides a part of it in all films, so it needs no depth over the machine
            m = Part(f, v, 'machine')
            X, Y = s.x + np.arange(a.shape[1]) - m.x, s.y + np.arange(a.shape[0]) - m.y
            near = np.full(a.shape, 255.0)
            y, x = ((q >= 0) & (q < l) for q, l in zip((Y, X), m.a.shape))
            k = np.ix_(Y[y], X[x])
            near[np.ix_(y, x)] = np.where(m.a[k] > 127 / 255, depth(m.Z)[k], 255)
            own = depth(s.Z)
            a = a * ((own <= near + 2) | (own == near))
            c = c * (a > 0)[..., None]
        q = l8(f, f'{v}_{n}', np.dstack([c, a]), (s.x, s.y))
        s.c = q[..., :3] * 255
        s.a = q[..., 3]
        s.Z = np.where(s.Z > 900, s.Z, np.round((np.clip(s.Z, -38, 46) + 38) * 3.0) / 3.0 - 38)  # as stored: one byte
        if z:
            put(f, f'{v}_{n}_tiefe', 'depth', depth(s.Z).astype('u1'), (s.x, s.y))


EW = ss(479, 440, np.arange(480) + 0.5).astype('f4')  # no part reaches the edge of the display


def lay(out, Z, s, d=(0, 0, 0), al=1.0, dim=1.0, clip=None, bias=0.5):
    dx, dy, dz = int(round(d[0])), int(round(d[1])), d[2]
    h, w = s.a.shape
    x0, y0 = s.x + dx, s.y + dy
    X0, Y0, X1, Y1 = max(0, x0), max(0, y0), min(480, x0 + w), min(320, y0 + h)
    if X1 <= X0 or Y1 <= Y0 or al <= 0:
        return
    k = np.s_[Y0 - y0 : Y1 - y0, X0 - x0 : X1 - x0]
    o = np.s_[Y0:Y1, X0:X1]
    z = s.Z[k] + dz
    m = ((z < Z[o] + bias) | ((s.Z[k] > 900) & (Z[o] > 900))) * 1.0 * al
    m = m * EW[None, X0:X1]
    if clip is not None:
        m = m * (clip[k] if clip.shape == s.a.shape else clip[o])
    a = s.a[k] * m
    out[o] = out[o] * (1 - a[..., None]) + s.c[k] * m[..., None] * dim
    Z[o] = np.where((a > 0.5) & (z < Z[o]), z, Z[o])


class Guide(Film):
    "Title of one or two lines, one step at a time, a row of points for the steps"

    def gui(s, img, state, num, unit, of, frac, button='Stopp', title=None):
        im = Image.fromarray(img.clip(0, 255).astype('u1'))
        d = ImageDraw.Draw(im)
        y = 44
        for ln in tr(s.title).split('\n'):
            text(d, (18, y), ln, F('SemiBold', 28), WHITE)
            y += 32
        y = max(y + 12, 122) if button else 122
        for ln in tr(state).split('\n'):
            text(d, (18, y), ln, F('Medium', 22), s.acc)
            y += 28
        k, n = of
        for i in range(n):
            on = i <= k
            w = 26 if i == k else 8
            x = 18 + i * 14 + (18 if i > k else 0)
            d.rounded_rectangle((x, 212, x + w, 218), 3, fill=s.acc if i == k else (196, 201, 209) if on else (78, 83, 92))
        if button:
            im = keys_(im, button)
        return np.asarray(im).astype('f4')


def arrow(out, a, b, t, al=1.0, col=(255, 255, 255)):
    "A faint arrow from a to b that breathes along its way"
    if al <= 0:
        return
    k = 3
    L = math.hypot(b[0] - a[0], b[1] - a[1])
    u = ((b[0] - a[0]) / L, (b[1] - a[1]) / L)
    s = 4 * math.sin(t * 4.2)
    m = Image.new('L', (480 * k, 320 * k), 0)
    d = ImageDraw.Draw(m)
    P = lambda l, w: ((a[0] + u[0] * (l + s) - u[1] * w) * k, (a[1] + u[1] * (l + s) + u[0] * w) * k)
    d.line([P(0, 0), P(L - 7, 0)], fill=255, width=5 * k)
    d.ellipse((*(P(0, 0)[0] - 2.4 * k, P(0, 0)[1] - 2.4 * k), *(P(0, 0)[0] + 2.4 * k, P(0, 0)[1] + 2.4 * k)), fill=255)
    d.polygon([P(L + 5, 0), P(L - 11, 10), P(L - 11, -10)], fill=255)
    m = np.asarray(m.resize((480, 320), Image.LANCZOS)) / 255.0
    g = np.clip(((XS - a[0]) * u[0] + (YS - a[1]) * u[1]) / L * 0.75 + 0.25, 0.2, 1)
    blend(out, np.zeros(3, 'f4'), np.roll(m, (1, 1), (0, 1)) * g * 0.35 * al)
    blend(out, np.array(col, 'f4'), m * g * 0.80 * al)


def arc(out, c, rx, ry, a0, a1, t, al=1.0):
    if al <= 0:
        return
    k = 3
    m = Image.new('L', (480 * k, 320 * k), 0)
    d = ImageDraw.Draw(m)
    s = 0.10 * math.sin(t * 4.2)
    pt = lambda a, r=1.0: ((c[0] + rx * r * math.cos(a)) * k, (c[1] + ry * r * math.sin(a)) * k)
    q = [pt(a0 + s + (a1 - a0) * i / 40) for i in range(39)]
    d.line(q, fill=255, width=5 * k, joint='curve')
    e = a1 + s
    g = 0.34 if a1 > a0 else -0.34
    tip, p1, p2 = pt(e + g * 0.3), pt(e - g, 1.22), pt(e - g, 0.78)
    d.polygon([tip, p1, p2], fill=255)
    m = np.asarray(m.resize((480, 320), Image.LANCZOS)) / 255.0
    blend(out, np.zeros(3, 'f4'), np.roll(m, (1, 1), (0, 1)) * 0.35 * al)
    blend(out, np.array((255, 255, 255), 'f4'), m * 0.80 * al)


class Scene:
    def __init__(s, name, title, view, parts, pick, n, key=-1):
        s.f = Guide(name, title, 'care', key=key, pick=pick)
        s.cm = cg.Cam(view)
        s.bg = glow(338, TINT['care']) * 255
        s.P = {p: Part(s.f, view, p) for p in parts}
        s.n = n

    def start(s):
        s.out = s.bg.copy()
        s.Z = np.full((320, 480), 998.0, 'f4')
        return s.out

    def lay(s, n, d=O, **k):
        lay(s.out, s.Z, s.P[n], s.cm.shift(*d), **k)

    def at(s, *p):
        return s.cm.project(*p)

    def arr(s, a, b, t, al):
        arrow(s.out, s.at(*a), s.at(*b), t, al)

    def film(s):
        for f in s.f.frames(s.n):
            yield f / 60.0

    def add(s, text_, k, n, button='Weiter'):
        s.f.add(s.out.clip(0, 255), text_, None, None, (k, n), None, button)


def level(S, n, v, at, lv, R=3.55, top=9.7, al=1.0):
    "Liquid in a round vessel: below the front arc the picture 'full', above it its surface moved to the level"
    s = S.P[n]
    d = S.cm.shift(*v)
    x, y = S.at(at[0] + v[0], at[1] + v[1], lv)
    yf = S.at(at[0] + v[0], at[1] + v[1], top)[1]
    R = R - 0.012 * (top - lv) * 5
    rx = R * S.cm.px
    ry = rx * math.sin(S.cm.b)
    u = np.clip((XS + 0.5 - x) / rx, -1, 1)
    e = np.sqrt(1 - u * u) * ry
    body = np.clip(YS + 0.5 - y - e * 0.9, 0, 1) * (np.abs(XS + 0.5 - x) < rx + 2)
    surf = np.clip((1 - np.hypot((XS + 0.5 - x) / rx, (YS + 0.5 - y) / ry)) * ry + 0.5, 0, 1)
    Z0 = S.Z.copy()
    S.lay(n, v, clip=body.astype('f4'), al=al, bias=1.5)
    S.Z[:] = Z0
    lay(S.out, S.Z, s, (d[0], d[1] + y - yf, d[2]), clip=surf.astype('f4'), al=al, bias=3.5)


fade = lambda t, a, b, r=0.25: float(np.clip((t - a) / r, 0, 1) * np.clip((b - t) / r, 0, 1))


class Pour:
    "Water from above with splash and steam"

    def __init__(s, f, kind='water', seed=5):
        s.st = Stream(f, kind, seed)
        s.dr = Drops(f, 'water')

    def draw(s, out, t, t0, t1, x, y, clip=None, top=0, width=1.0, alpha=1.0, splash=True):
        e, tp, wd = ends(t, t0, t1)
        if t > t0 and tp < y:
            s.st.draw(
                out, x, y + 1, int(t * 60), top=max(tp, top), end=None if e is None else e + top, clip=clip, width=wd * width, alpha=alpha
            )
        on = onoff(t, t0, t1)
        if splash and on > 0.3:
            for j in range(3):
                w = (t * 1.8 + j / 3) % 1
                n = int(t * 1.8 + j / 3)
                s.dr.draw(
                    out,
                    x + (-1) ** (n + j) * (3 + (6 + 2 * (n % 3)) * w),
                    y - 2 - 36 * w * (1 - w) * (0.6 + 0.2 * (n % 3)),
                    0,
                    0.34,
                    alpha=0.9 * min(1, (1 - w) * 4, w * 8) * on,
                    clip=clip,
                )


def milkclean():
    S = Scene(
        '10-milch-reinigen',
        'Milchbehälter\nreinigen',
        'z',
        ['machine', 'unit', 'milknoknob', 'vessel', 'vesselfull', 'vesselwater', 'flap'] + [f'knob{k}' for k in range(12)],
        (40, 150, 230, 360, 520, 660),
        720,
    )
    pw = Pour(S.f, 'rinse', 6)
    pm = Stream(S.f, 'milk', 3)
    sm = Steam(S.f, 'cup')
    tip = S.at(-1.35, -8, 16.1)
    V = S.P['vesselfull']
    vz = V.p[..., 2]
    for t in S.film():
        o = S.start()
        S.lay('machine')
        S.lay('unit')
        v = (0, -13 * (1 - mv(t, 0.9, 1.9)), 0)
        S.lay('milknoknob')
        k = int(round(11 * mv(t, 3.0, 4.0) - 11 * mv(t, 11.3, 11.9)))
        S.lay(f'knob{k}')
        q = share(4.6, 9.2, t)
        lv = 4.4 + 5.2 * q
        S.lay('vessel', v, al=min(1, t * 3) if t < 0.5 else 1)
        cl = ease((t - 6.4) / 2.0)
        if q > 0.01:
            level(S, 'vesselwater', v, (-1.3, -8.2), lv, al=cl)
            level(S, 'vesselfull', v, (-1.3, -8.2), lv, al=0.97 - 0.80 * cl)
        xi = tip[0] + 1
        yi = S.at(-1.3, -8.2, lv)[1] - 2
        pu = 0.75 + 0.25 * math.sin(t * 9) * math.sin(t * 3.7)
        e, tp, wd = ends(t, 4.6, 9.2)
        if 4.6 < t < 9.9 and tp + tip[1] < yi:
            pm.draw(
                o, xi, yi, int(t * 60), top=tip[1] + tp, end=None if e is None else tip[1] + e, alpha=(1 - cl) * 0.9, width=0.62 * wd * pu
            )
            pw.draw(o, t, 4.6, 9.2, xi, yi, top=tip[1], width=0.95 * pu, splash=False)
        sm.draw(o, tip[0] + 6, yi + 6, t, 0.80 * ease((t - 4.8) / 0.8) * (1 - ease((t - 9.6) / 1.4)), w=1.7)
        S.arr((-1.3, -23, 8), (-1.3, -13, 8), t, fade(t, 0.1, 1.5))
        kx, ky = S.at(PX_, -6.4, 25.8)
        arc(o, (kx, ky + 1), 44, 17, 2.5, 0.55, t, fade(t, 2.3, 3.9))
        S.add(
            'Gefäß unter den\nMilchauslauf stellen'
            if t < 2.2
            else 'Knopf auf\nReinigen drehen'
            if t < 4.5
            else 'Dampf und Wasser\nlaufen durch'
            if t < 10
            else 'Fertig',
            0 if t < 2.2 else 1 if t < 4.5 else 2,
            3,
            'Stopp' if 4.5 <= t < 10 else 'Abbrechen' if t < 4.5 else 'Fertig',
        )
    S.f.save()


PX_ = -8.4


def tankfilm(name='11-wassertank', title='Wassertank\nfüllen', desc=False):
    S = Scene(
        name,
        title,
        'm',
        ['machine', 'unit', 'flap', 'tank', 'tankopen', 'tankopenfull', 'tanklid'] + (['bottletilt'] if desc else []),
        (40, 110, 230, 380, 500, 610) if not desc else (40, 110, 210, 330, 470, 640),
        660 if not desc else 760,
    )
    pw = Pour(S.f)
    pb = Stream(S.f, 'rinse', 16)
    OUT = (0, -24, 0)
    T = S.P['tankopenfull']
    hz = T.p[..., 2]
    fx, fy = S.at(9.0, -13.0, 20.0)
    sh = S.cm.shift(*OUT)
    t2 = 0.0 if not desc else 1.9
    # height of the water seen at each point of the outer wall, below the strip in front it stays hidden
    for t in S.film():
        o = S.start()
        q = mv(t, 0.7, 1.7) - mv(t, 8.3 + t2, 9.4 + t2)
        d = lerp(O, OUT, q)
        S.lay('machine')
        S.lay('unit')
        S.lay('flap')
        a = share(3.0, 7.0, t - t2) if not desc else 0.07 * share(2.6, 4.0, t) + 0.72 * share(4.7, 7.6, t)
        lv = 4.6 + 15.9 * a
        closed = mv(t, 1.8, 2.4) - mv(t, 7.6 + t2, 8.2 + t2)
        wet = a > 0.004
        S.lay('tankopen' if closed > 0.01 or wet else 'tank', d)
        if wet:
            S.lay('tankopenfull', d, clip=np.clip((lv - hz) * 3 + 0.5, 0, 1).astype('f4'), bias=0.6)
        if wet:  # bright line of the surface
            h, w = T.a.shape
            L = np.exp(-(((hz - lv) / 0.10) ** 2)) * (T.Z < 900) * (T.p[..., 1] > -1.3)
            x0, y0 = T.x + int(round(sh[0])), T.y + int(round(sh[1]))
            if q > 0.99:
                full_ = np.zeros((320, 480), 'f4')
                y1 = min(320, y0 + h)
                full_[y0:y1, x0 : x0 + w] = L[: y1 - y0, : 480 - x0]
                blend(o, np.array((226, 242, 255), 'f4'), full_ * 0.55)
        if wet or closed > 0.01:
            S.lay('tanklid', (d[0] + 0, d[1], 11 * closed), al=1 - ease((closed - 0.55) / 0.45))
        x, y = S.at(9.0, -17.0, lv)
        if desc:
            b = fade(t, 2.2, 4.6, 0.35)
            S.lay('bottletilt', (0, 0, 4 * (1 - b)), al=b, bias=99)
            bx, by = S.at(5.2, -14, 24.5)
            e, tp, wd = ends(t, 2.6, 4.0)
            if 2.6 < t < 4.8 and by + tp < y:
                pb.draw(o, bx, y, int(t * 60), top=by + tp, end=None if e is None else by + e, width=0.6 * wd)
            pw.draw(o, t, 4.7, 7.6, x, y)
        else:
            pw.draw(o, t, 3.0 + t2, 7.0 + t2, x, y)
        S.arr((15, -3, 13), (15, -15, 13), t, fade(t, 0.0, 1.3))
        S.arr((15, -31, 13), (15, -19, 13), t, fade(t, 7.9 + t2, 9.1 + t2))
        if not desc:
            S.add(
                'Tank nach vorn\nherausziehen'
                if t < 2.2
                else 'Frisches Wasser\nbis MAX einfüllen'
                if t < 7.9
                else 'Bis zum Anschlag\neinsetzen'
                if t < 9.7
                else 'Danke',
                0 if t < 2.2 else 1 if t < 7.9 else 2,
                3,
                'Später' if t < 9.7 else None,
            )
        else:
            S.add(
                'Tank nach vorn\nherausziehen'
                if t < 2.1
                else 'Entkalker bis\nMarke A'
                if t < 4.5
                else 'Wasser bis\nMarke B'
                if t < 9.6
                else 'Bis zum Anschlag\neinsetzen',
                0 if t < 2.1 else 1 if t < 4.5 else 2 if t < 9.6 else 3,
                4,
                'Abbrechen',
            )
    S.f.save()


def descaler():
    tankfilm('19-entkalker', 'Entkalker\neinfüllen', True)


def grounds():
    S = Scene(
        '12-satzbehaelter',
        'Satzbehälter\nleeren',
        'm',
        ['machine', 'tankfull', 'flap', 'tray', 'pucks'] + [f'bin{k}' for k in range(12)],
        (40, 120, 210, 280, 330, 500),
        600,
    )
    g = np.random.default_rng(2)
    P_ = S.P['pucks']
    for t in S.film():
        o = S.start()
        u = -13 * (mv(t, 0.7, 1.7) - mv(t, 7.6, 8.6))
        lf = mv(t, 2.2, 3.1) - mv(t, 6.2, 7.2)
        k = int(round(11 * (mv(t, 3.2, 4.1) - mv(t, 5.3, 6.1))))
        S.lay('machine')
        S.lay('tankfull')
        S.lay('flap')
        S.lay('tray', (0, u, 0))
        b = (-6.0 * lf, u - 6 * lf, 11.0 * lf)
        S.lay(f'bin{k}', b)
        fl = t - 3.9
        if 0 < fl < 1.3:  # the pucks fall out below
            for j in range(3):
                z = fl - j * 0.10
                z > 0 and S.lay(
                    'pucks', (b[0] - 0.5 + 1.6 * (j - 1), b[1] - 9.5, b[2] - 1 - 0.5 * 55 * z * z), al=min(1, z * 9), bias=99 if 0 else 0.5
                )
        S.arr((-4, -16, 6), (-4, -27, 6), t, fade(t, 0.0, 1.3))
        S.arr((-4, -29, 6), (-4, -17, 6), t, fade(t, 7.2, 8.3))
        S.add(
            'Schale nach vorn\nherausziehen' if t < 2.0 else 'Kaffeesatz und\nSchale leeren' if t < 7.0 else 'Zusammen wieder\neinsetzen',
            0 if t < 2.0 else 1 if t < 7 else 2,
            3,
            'Später' if t < 8.9 else None,
        )
    S.f.save()


def dock(name, title, part, steps, out=False, view='z'):
    S = Scene(name, title, view, ['machine', 'unit', 'flap', part], (20, 80, 140, 200, 260, 330), 400)
    az = 12 if part == 'milk' else 18
    for t in S.film():
        o = S.start()
        u = mv(t, 2.0, 3.2) if not out else 1 - mv(t, 1.2, 2.4)
        fl = mv(t, 0.7, 1.3) if not out else 1 - mv(t, 2.9, 3.5)
        S.lay('machine')
        S.lay('unit')
        S.lay('flap', (0, 0, 5.0 * fl), dim=1)
        a = min(1, t * 2.5) if not out else 1 - ease((t - 5.9) / 0.5)
        S.lay(part, (0, -13 * (1 - u), 0), al=a * (1 if out else ease((t - 1.3) / 0.5)))
        if not out:
            S.arr((PX_ - 3.4, -3, 20), (PX_ - 3.4, -3, 26.5), t, fade(t, 0.0, 1.2))
            S.arr((-3.2, -24, az), (-3.2, -13, az), t, fade(t, 1.7, 3.0))
        else:
            S.arr((-3.2, -9, az), (-3.2, -20, az), t, fade(t, 0.1, 2.2))
        k = (0 if t < 1.5 else 1) if not out else (0 if t < 2.7 else 1)
        S.add(steps[k], k, 2, 'Abbrechen')
    S.f.save()


def milkin():
    dock('13-milch-einsetzen', 'Milchbehälter\neinsetzen', 'milk', ('Klappe nach oben\nschieben', 'Behälter gerade\nhineinschieben'))


def milkout():
    dock('14-milch-abnehmen', 'Milchbehälter\nabnehmen', 'milk', ('Behälter gerade\nnach vorn ziehen', 'In den Kühlschrank\nstellen'), True)


def spoutin():
    dock('15-auslauf-einsetzen', 'Wasserauslauf\neinsetzen', 'spout', ('Klappe nach oben\nschieben', 'Auslauf gerade\nhineinschieben'))


def spoutout():
    dock('16-auslauf-abnehmen', 'Wasserauslauf\nabnehmen', 'spout', ('Auslauf gerade\nnach vorn ziehen', 'Fertig'), True)


def cupin():
    S = Scene('17-tasse', 'Tasse\nunterstellen', 'm', ['machine', 'unit', 'tankfull', 'flap', 'cup'], (10, 60, 100, 150, 200, 230), 260)
    for t in S.film():
        S.start()
        [S.lay(n) for n in ('machine', 'unit', 'tankfull', 'flap')]
        S.lay('cup', (0, -12 * (1 - mv(t, 0.9, 1.9)), 0), al=ease(t / 0.5))
        S.arr((-9.0, -17, 5), (-9.0, -6, 5), t, fade(t, 0.2, 1.7))
        S.add('Tasse unter den\nAuslauf stellen', 0, 1, 'Abbrechen')
    S.f.save()


def filterin():
    S = Scene(
        '18-wasserfilter',
        'Wasserfilter\neinsetzen',
        'm',
        ['machine', 'unit', 'flap', 'tankopenfull', 'filter', 'tanklid'],
        (20, 110, 190, 260, 330, 420),
        480,
    )
    OUT = (0, -24, 0)
    for t in S.film():
        S.start()
        [S.lay(n) for n in ('machine', 'unit', 'flap')]
        q = mv(t, 1.9, 3.2)
        d = lerp(OUT, O, mv(t, 5.2, 6.4))
        S.lay('filter', (0, 9 + d[1], -3.4 - 20.7 * q + 2 * (1 - ease(t / 0.6))), al=ease(t / 0.5))
        dz = S.Z.copy()
        S.lay('tankopenfull', d, bias=0.6, clip=None)
        c = 1 - mv(t, 3.9, 4.6)
        S.lay('tanklid', (0, d[1], 10 * c), al=1 - ease((c - 0.5) / 0.5))
        S.arr((15.5, -15, 27), (15.5, -15, 17), t, fade(t, 0.5, 2.8))
        S.arr((15, -31, 13), (15, -19, 13), t, fade(t, 4.8, 6.1))
        S.add('Filter senkrecht in\nden Tank drücken' if t < 3.8 else 'Deckel auf,\nTank einsetzen', 0 if t < 3.8 else 1, 2, 'Abbrechen')
    S.f.save()


def brewunit():
    S = Scene('20-bruehgruppe', 'Brühgruppe\nreinigen', 'r', ['machine', 'unit', 'tank', 'brewunit'], (40, 130, 210, 330, 420, 560), 660)
    pw = Pour(S.f)
    for t in S.film():
        S.start()
        S.lay('machine')
        S.lay('unit')
        tk = mv(t, 0.6, 1.6) - mv(t, 9.4, 10.4)
        ou = mv(t, 2.6, 3.7) - mv(t, 7.6, 8.7)
        S.lay('brewunit', (14 * ou + 0.02, -9.0 * ease((ou - 0.4) / 0.6), -2 * ou), dim=0.45 + 0.55 * max(ou, 0))
        S.lay('tank', (0, -34 * tk, 0), al=1 - ease((tk - 0.75) / 0.25))
        b = S.P['brewunit']
        sh = S.cm.shift(14, -9, -2)
        x = b.x + sh[0] + b.a.shape[1] * 0.52
        y = b.y + sh[1] + b.a.shape[0] * 0.33
        pw.draw(S.out, t, 4.2, 6.9, x, y)
        S.arr((13.5, -8, 18), (13.5, -20, 18), t, fade(t, 0.0, 1.3))
        S.arr((14, 17, 20), (25, 17, 20), t, fade(t, 2.2, 3.5))
        S.arr((27, 12, 20), (16, 12, 20), t, fade(t, 7.2, 8.4))
        k = 0 if t < 2.0 else 1 if t < 4.0 else 2 if t < 7.3 else 3
        S.add(
            ('Wassertank\nherausziehen', 'Rote Tasten drücken\nund herausziehen', 'Nur mit Wasser\nabspülen', 'Einsetzen, bis\nes klickt')[
                k
            ],
            k,
            4,
            'Abbrechen',
        )
    S.f.save()


def beansin():
    S = Scene(
        '21-bohnen',
        'Bohnen\neinfüllen',
        'h',
        ['machine', 'beans', 'hopperlid', 'funnelflap', 'bean0', 'bean1', 'bean2'],
        (20, 80, 170, 260, 330, 430),
        500,
    )
    g = np.random.default_rng(5)
    B = S.P['beans']
    yy, xx = np.mgrid[0 : B.a.shape[0], 0 : B.a.shape[1]]
    r = np.random.default_rng(1)
    ord_ = np.hypot((xx - B.a.shape[1] * 0.5) / B.a.shape[1], (yy - B.a.shape[0] * 0.5) / B.a.shape[0]) * 1.35
    n = Image.fromarray(r.random((30, 40)).astype('f4')).resize(ord_.shape[::-1], Image.BICUBIC)
    ord_ = ord_ + 0.22 * (np.asarray(n) - 0.5)
    FB = [(g.uniform(2.0, 5.2), g.uniform(-5, 5), g.uniform(17, 31), int(g.integers(3)), g.uniform(0, 1)) for _ in range(170)]
    for t in S.film():
        S.start()
        S.lay('machine')
        q = ease((t - 2.1) / 3.4)
        q > 0 and S.lay('beans', O, clip=np.clip((q * 1.15 - ord_) * 26, 0, 1).astype('f4'))
        S.lay('funnelflap')
        l = mv(t, 0.7, 1.6) - mv(t, 6.1, 7.1)
        for t0, x, y, k, _ in FB:
            z = t - t0
            if 0 < z < 0.42:
                S.lay(f'bean{k}', (x * (0.5 + z * 1.2), y - 20, 18 - 0.5 * 230 * z * z * 1.1 + 0), bias=99)
        S.lay('hopperlid', (0, 0, 13 * l), al=1 - ease((l - 0.5) / 0.5))
        S.arr((13, 20, 40), (13, 20, 51), t, fade(t, 0.1, 1.3))
        S.arr((13, 20, 52), (13, 20, 42), t, fade(t, 5.8, 6.9))
        k = 0 if t < 1.9 else 1 if t < 5.8 else 2
        S.add(('Deckel abheben', 'Bohnen einfüllen,\nhöchstens 300 g', 'Deckel aufsetzen')[k], k, 3, 'Später')
    S.f.save()


def powder():
    S = Scene(
        '22-kaffeepulver',
        'Kaffeepulver\neinfüllen',
        'h',
        ['machine', 'beans', 'hopperlid', 'funnelflap', 'funnelopen', 'scoop', 'scooptip'],
        (20, 80, 150, 200, 260, 330),
        400,
    )
    g = np.random.default_rng(5)
    G = [(g.uniform(2.9, 3.9), g.uniform(-1, 1), g.uniform(-0.7, 0.7), g.uniform(0.6, 1.5)) for _ in range(240)]
    for t in S.film():
        S.start()
        S.lay('machine')
        S.lay('beans')
        S.lay('hopperlid')
        op = 0.9 < t < 4.9
        S.lay('funnelopen' if op else 'funnelflap')
        a = fade(t, 1.4, 4.6, 0.4)
        tip = ease((t - 2.6) / 0.35) - ease((t - 4.1) / 0.3)
        d = (0, 1.0 - 3 * (1 - a), 2 - 2 * a)
        a > 0 and (S.lay('scoop', d, al=a * (1 - tip), bias=99), S.lay('scooptip', (0, 1.2, 0), al=a * tip, bias=99))
        for t0, x, y, r in G:
            z = t - t0
            if 0 < z < 0.16:
                px, py = S.at(x * 0.9, 10.6 + y, 41.0 - z * 26)
                e = np.clip(r + 0.5 - np.hypot(XS - px, YS - py), 0, 1)
                blend(S.out, np.array((74, 40, 20), 'f4'), e)
        S.arr((-5.5, 10.5, 38.5), (-5.5, 13.5, 44), t, fade(t, 0.0, 1.1))
        k = 0 if t < 1.2 else 1 if t < 4.8 else 2
        S.add(('Klappe öffnen', 'Genau einen\nMesslöffel einfüllen', 'Klappe schließen')[k], k, 3, 'Abbrechen')
    S.f.save()


def circuit():
    "The tank stands in the machine without water, the rest runs out of the water spout"
    S = Scene(
        '23-wasser-entleeren',
        'Wasserkreis\nentleeren',
        'z',
        ['machine', 'unit', 'spout', 'vessel', 'vesselwater'],
        (20, 90, 200, 300, 400, 470),
        520,
    )
    pw = Pour(S.f, 'rinse', 6)
    sm = Steam(S.f, 'cup')
    V = S.P['vesselwater']
    M = (-7.1, 0, 0)
    tip = S.at(PX_, -8.2, 16.5)
    for t in S.film():
        o = S.start()
        S.lay('machine')
        S.lay('unit')
        S.lay('spout')
        v = (M[0], -13 * (1 - mv(t, 0.6, 1.6)), 0)
        q = share(2.2, 6.6, t)
        lv = 4.4 + 5.2 * q
        S.lay('vessel', v, al=ease(t / 0.4))
        if q > 0.01:
            level(S, 'vesselwater', v, (-1.3, -8.2), lv)
        x, y = tip[0] + 1, S.at(-8.4, -8.2, lv)[1] - 1
        pw.draw(o, t, 2.2, 6.6, x, y, top=tip[1], width=(0.9 + 0.25 * math.sin(t * 11) * ease((t - 4) / 2)), splash=q > 0.1)
        sm.draw(o, x, y + 4, t, 0.5 * ease((t - 2.6) / 1) * (1 - ease((t - 7) / 1.2)), w=1.7)
        S.arr((PX_, -24, 7), (PX_, -14, 7), t, fade(t, 0.1, 1.3))
        S.add(
            'Gefäß mit 0,2 l\nunterstellen' if t < 1.9 else 'Wasser läuft aus,\nes wird lauter' if t < 7.6 else 'Fertig',
            0 if t < 1.9 else 1,
            2,
            'Stopp' if t < 7.6 else 'Fertig',
        )
    S.f.save()


ALL = dict(
    milkclean=milkclean,
    tank=tankfilm,
    grounds=grounds,
    milkin=milkin,
    milkout=milkout,
    spoutin=spoutin,
    spoutout=spoutout,
    cupin=cupin,
    filterin=filterin,
    descaler=descaler,
    brewunit=brewunit,
    beansin=beansin,
    powder=powder,
    circuit=circuit,
)
if __name__ == '__main__':
    for n in sys.argv[1:]:
        ALL[n]()
        PARTS.clear()
