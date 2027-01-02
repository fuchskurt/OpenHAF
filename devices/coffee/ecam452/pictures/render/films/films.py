"""The ten films of 60 pictures per second in both languages: films NAME...   LOOK=1 draws only the chosen pictures."""

from render.films.film import *
from render.films.parts import keep
from render.common.look import blur


def volume(ves, zmax, z0=None):
    "height for a share 0..1 of the volume"
    z0 = ves.j['floor'] if z0 is None else z0
    zs = np.linspace(z0, zmax, 200)
    v = np.cumsum([max(ves.R(z), 1.0) ** 2 for z in zs])
    v = (v - v[0]) / (v[-1] - v[0])
    return lambda q: float(np.interp(q, v, zs))


def ends(t, t0, t1):
    "front and tail of a stream that runs from t0 to t1, and its width"
    a = t - t0
    b = t - t1
    return (None if a > 0.6 else 0.5 * 3200 * max(a, 0) ** 2), (0.5 * 1500 * b * b if b > 0 else 0), (1 if b < 0 else max(0.5, 1 - b * 1.2))


def share(t0, t1, t):
    "Share that has landed: begins with the first impact, ends with the last of the tail, slowly at both ends"
    a, b = t0 + 0.36, t1 + 0.42
    x = np.clip((t - a) / (b - a), 0, 1)
    r = 0.06
    x = x if r < x < 1 - r else (x * x / (2 * r) + r / 2 if x <= r else 1 - ((1 - x) ** 2 / (2 * r) + r / 2))
    return float(np.clip((x - r / 2) / (1 - r), 0, 1))


def onoff(t, t0, t1):
    return ease((t - t0 - 0.36) / 0.4) * float(np.clip((t1 + 0.65 - t) / 0.5, 0, 1))


def rings(film, V, name, z, src, amp=0.7, lam=(1.25, 0.7), fade=1.1, r0=0.22):
    "One loop for light and dark: 4 bits, 0..6 dark, 7 clear, 8..14 light, so a table of 16 colours draws both"
    hi, lo, w, h = ripples(V, z, src, r0, n=24, lam=lam, fade=fade, amp=amp)
    q = a4(film, name, (7 + 7 * (np.clip(hi, 0, 1) - np.clip(lo, 0, 1))) / 15.0) * 15
    return np.clip(q - 7, 0, 7) / 7.0, np.clip(7 - q, 0, 7) / 7.0, w, h


def bub(film, name, w, h, n, r0, r1, seed, frames=24, d1=0.55, out=0.36):
    "Loop of bubbles that drift from the place of impact, A4"
    g = np.random.default_rng(seed)
    O = []
    y, x = np.mgrid[0 : h * 3, 0 : w * 3] / 3.0
    B = [
        (g.uniform(0, 2 * np.pi), g.uniform(0.10, d1), g.random(), r0 + (r1 - r0) * g.random() ** 2, g.uniform(0.8, 1.2) * out)
        for _ in range(n)
    ]
    for k in range(frames):
        o = np.zeros((h * 3, w * 3))
        for a, d, p, r, v in B:
            t = (k / frames + p) % 1
            q = d + v * t
            cx = w / 2 + math.cos(a) * q * w / 2
            cy = h / 2 + math.sin(a) * q * h / 2
            f = min(1, t * 6) * min(1, (1 - t) * 4)
            dx, dy = (x - cx) / r, (y - cy) / (r * 0.85)
            e = np.hypot(dx, dy)
            L = (
                np.exp(-(((e - 0.8) / 0.26) ** 2)) * (0.35 + 0.55 * np.clip(-(dx + dy) * 0.7, 0, 1))
                + np.exp(-((dx + 0.35) ** 2 + (dy + 0.4) ** 2) / 0.06) * 0.9
            )
            o = np.maximum(o, L * f)
        O.append(o.reshape(h, 3, w, 3).mean((1, 3)))
    return a4(film, name, np.clip(np.array(O), 0, 1))


def spr(out, A, cx, cy, col, gain, clip=None):
    h, w = A.shape
    K = win(cx - w / 2 - 1, cy - h / 2 - 1, cx + w / 2 + 1, cy + h / 2 + 1)
    if K is None:
        return
    out, clip = out[K], cl(clip, K)
    X = XS[K] - cx + w / 2
    Y = YS[K] - cy + h / 2
    m = (X >= 0) & (X < w - 1) & (Y >= 0) & (Y < h - 1)
    a = np.where(m, bil(A, X, Y), 0) * gain
    blend(out, np.array(col, 'f4'), a if clip is None else a * clip)


class Impact:
    "Where a stream enters: a soft dent, a light front edge, foam bubbles that drift away"

    def __init__(s, film, name, dark, light, rx=10.0, seed=4, n=14):
        w, h = int(rx * 4.4) | 1, int(rx * 1.9) | 1
        y, x = np.mgrid[0:h, 0:w]
        x = (x - w // 2) / rx
        y = (y - h // 2) / (rx * 0.42)
        e = np.hypot(x, y)
        s.d = a4(film, 'delle_' + name, np.exp(-((e / 0.72) ** 2.4)))
        s.h = a4(film, 'saum_' + name, np.exp(-(((e - 1.02) / 0.26) ** 2)) * np.clip(0.35 + 0.65 * y, 0, 1))
        s.b = bub(film, 'schaum_' + name, w, h, n, 0.75, 1.6, seed)
        s.dark = dark
        s.light = light

    def draw(s, out, x, y, k, on, clip=None, gd=0.50, gl=0.42, gb=0.75):
        if on <= 0:
            return
        q = 1 + 0.06 * math.sin(k * 0.52)
        spr(out, s.d, x, y + 1, s.dark, gd * on * q, clip)
        spr(out, s.h, x, y + 1.2, s.light, gl * on, clip)
        spr(out, s.b[k % 24], x, y + 1, s.light, gb * on, clip)


def drops(dr, out, t, x, y, T, i=1, sc=0.8, clip=None, gloss=None):
    for t0 in T:
        d = t - t0
        if 0 < d and 0.5 * 1900 * d * d < y:
            dr.draw(out, x, 0.5 * 1900 * d * d, i, sc, clip=clip, gloss=gloss)


class CupScene:
    "A cup with a surface for some levels"

    def __init__(s, film, v, names, empty=None, js=None):
        s.f = film
        V = s.V = Ves(film, v, 'hot')
        E0, _ = V.bake((empty or v) + '_empty')
        x0, y0, x1, y1 = V.box
        s.base = V.bgq.copy()
        s.base[y0:y1, x0:x1] = E0
        if js:
            V.j = json.load(open(f'r/{js}.json'))
            V.lv = np.array(V.j['level'])
            V.rr = np.array(V.j['r'])
        s.L = Level(V, names, above=16, below=0, cup=True)
        s.ap = s.L.aperture()
        s.rim = s.L.rim
        cx, cy, A, B = s.rim
        s.below = np.maximum(s.ap, np.clip(cy - YS, 0, 1))
        s.S = Steam(film, 'cup')

    def steam(s, out, t, k):
        cx, cy, A, B = s.rim
        s.S.draw(out, s.V.cam.cx - 4, cy - B * 0.15, t, k)


def two(C, out, t, t0, t1, z, SX, y0, st, k, im=None, on=0, clip=None, gloss=None):
    "Two streams of coffee that differ in shape; each ends with its own drops"
    V = C.V if hasattr(C, 'V') else C
    for i, sx in enumerate(SX):
        x, y = V.cam.project(sx, y0, z)
        a = t0 + 0.05 * i
        e, tp, wd = ends(t, a, t1 + 0.06 * i)
        if im:
            im.draw(out, x, y, k + 9 * i, on, clip)
        if t > a and tp < y:
            st[i].draw(out, x, y + 1, k + 7 * i, top=tp, end=e, clip=clip, gloss=gloss, width=wd)


def espresso():
    film = Film('1-espresso', 'Espresso', 'hot', pick=(40, 160, 330, 560, 640, 800))
    C = CupScene(film, 'esp', [f'esp_s{k}' for k in range(8)])
    V = C.V
    SX = (-1.0, 1.0)
    Y0 = -0.15
    st = [Stream(film, 'coffee', 1), Stream(film, 'coffee', 11)]
    R = rings(film, V, 'ringe', V.lv[-1] - 0.6, [(x, Y0) for x in SX], amp=0.6)
    im = Impact(film, 'crema', (74, 36, 15), (240, 200, 145), 8.0)
    dr = Drops(film, 'coffee')
    vol = volume(V, V.lv[-1])
    T0, T1 = 0.7, 10.2
    END = T1 + 1.9
    for f in film.frames(840):
        t = f / 60
        q = share(T0, T1, t)
        z = vol(q)
        out = C.base.copy()
        on = onoff(t, T0, T1)
        if q > 0.01:
            E = C.L.draw(out, z)
            on > 0 and rip(out, R, E, int(t * 36), C.ap, gain=(0.34 * on, 0.34 * on), white=(255, 220, 170))
        two(C, out, t, T0, T1, z, SX, Y0, st, f, im if q > 0.04 else None, on, C.below)
        for i, sx in enumerate(SX):
            x, y = V.cam.project(sx, Y0, z)
            drops(dr, out, t, x, y, (T1 + 0.55 + 0.16 * i, T1 + 1.0 + 0.27 * i), clip=C.below)
        C.steam(out, t, 0.34 * ease((t - 3) / 3))
        film.add(
            out, 'Kaffee fließt' if t < END else 'Ist fertig', str(round(40 * q)), 'ml', 'von 40 ml', q, 'Stopp' if t < END else 'Mehr'
        )
    film.save()


def coffee(name='1b-kaffee', title='Kaffee', v='cof', s='s', ml=180, milk=False):
    "A large cup of black coffee, and the cup to go with coffee or with milk"
    film = Film(name, title, 'hot', key=0 if v == 'togo' else 2, pick=(40, 160, 330, 560, 640, 800))
    C = CupScene(film, v, [f'{v}_{s}{k}' for k in range(8)])
    V = C.V
    SX = (-1.0, 1.0)
    Y0 = -0.3
    st = [Stream(film, 'coffee', 1), Stream(film, 'coffee', 11)]
    mk = Stream(film, 'milk', 3)
    R = rings(film, V, 'ringe', V.lv[-1] - 0.6, [(x, Y0) for x in SX], amp=0.6)
    im = Impact(film, 'crema', (74, 36, 15), (240, 200, 145), 8.0)
    dr = Drops(film, 'milk' if milk else 'coffee')
    vol = volume(V, V.lv[-1])
    T0, T1 = 0.7, 10.2
    END = T1 + 1.9
    for f in film.frames(840):
        t = f / 60
        q = share(T0, T1, t)
        z = vol(q)
        out = C.base.copy()
        on = onoff(t, T0, T1)
        if q > 0.01:
            E = C.L.draw(out, z)
            on > 0 and rip(out, R, E, int(t * 36), C.ap, gain=(0.34 * on, 0.34 * on), white=(255, 240, 215) if milk else (255, 220, 170))
        x, y = V.cam.project(0, Y0, z)
        if milk:
            e, tp, wd = ends(t, T0, T1)
            if t > T0 and tp < y:
                mk.draw(out, x, y + 1, f, top=tp, end=e, clip=C.below, width=wd)
            drops(dr, out, t, x, y, (T1 + 0.55, T1 + 1.0), sc=1.0, clip=C.below)
        else:
            two(C, out, t, T0, T1, z, SX, Y0, st, f, im if q > 0.04 else None, on, C.below)
            for i, sx in enumerate(SX):
                x, y = V.cam.project(sx, Y0, z)
                drops(dr, out, t, x, y, (T1 + 0.55 + 0.16 * i, T1 + 1.0 + 0.27 * i), clip=C.below)
        C.steam(out, t, 0.34 * ease((t - 3) / 3))
        film.add(
            out,
            ('Milch fließt' if milk else 'Kaffee fließt') if t < END else 'Ist fertig',
            de(20 * q, 1) if milk else str(round(ml * q)),
            's' if milk else 'ml',
            'von 20,0 s' if milk else f'von {ml} ml',
            q,
            'Stopp' if t < END else 'Mehr',
        )
    film.save()


def togo():
    coffee('1c-to-go', 'Americano', 'togo', 'c', 150)
    coffee('1d-to-go-milch', 'Cappuccino', 'togo', 'm', milk=True)


def flatwhite():
    "Coffee first, then milk"
    film = Film('4-flat-white', 'Flat White', 'hot', pick=(90, 250, 420, 560, 760, 950))
    C = CupScene(film, 'fw', [f'fw_s{k}' for k in range(8)])
    V = C.V
    SX = (-1.0, 1.0)
    Y0 = -0.2
    st = [Stream(film, 'coffee', 1), Stream(film, 'coffee', 11)]
    mk = Stream(film, 'milk', 3)
    R = rings(film, V, 'ringe_kaffee', V.lv[1], [(x, Y0) for x in SX], amp=0.6)
    R2 = rings(film, V, 'ringe_milch', V.lv[4], [(0, -0.3)])
    im = Impact(film, 'crema', (74, 36, 15), (240, 200, 145), 8.0)
    im2 = Impact(film, 'milch', (150, 112, 78), (255, 246, 228), 11.0, 7)
    dr = Drops(film, 'coffee')
    dm = Drops(film, 'milk')
    zc = V.lv[0] + 0.75
    v1 = volume(V, zc)
    v2 = volume(V, V.lv[-1], zc)
    A0, A1 = 0.6, 4.6
    B0, B1 = 6.2, 12.4
    END = B1 + 1.7
    for f in film.frames(960):
        t = f / 60
        q1 = share(A0, A1, t)
        q2 = share(B0, B1, t)
        z = v2(q2) if q2 > 0 else v1(q1)
        out = C.base.copy()
        on = onoff(t, A0, A1)
        on2 = onoff(t, B0, B1)
        if q1 > 0.01:
            k, w = C.L.pick(z)
            E = C.L.draw(out, z)
            on > 0 and rip(out, R, E, int(t * 36), C.ap, gain=(0.3 * on, 0.3 * on), white=(255, 220, 170))
            on2 > 0 and rip(out, R2, E, int(t * 36), C.ap, gain=(0.34 * on2, 0.28 * on2), white=(255, 240, 215))
        two(C, out, t, A0, A1, z, SX, Y0, st, f, im if q1 > 0.06 else None, on, C.below)
        for i, sx in enumerate(SX):
            x, y = V.cam.project(sx, Y0, z)
            drops(dr, out, t, x, y, (A1 + 0.5 + 0.16 * i, A1 + 0.95 + 0.27 * i), clip=C.below)
        x, y = V.cam.project(0, -0.3, z)
        im2.draw(out, x, y, f, on2, C.ap, 0.30, 0.30, 0.6)
        e, tp, wd = ends(t, B0, B1)
        if t > B0 and tp < y:
            mk.draw(out, x, y + 1, f, top=tp, end=e, clip=C.below, width=wd)
        drops(dm, out, t, x, y, (B1 + 0.55, B1 + 1.0), sc=1.0, clip=C.below)
        C.steam(out, t, 0.32 * ease((t - 2) / 3))
        if t < B0 - 0.5:
            film.add(out, 'Kaffee fließt', str(round(60 * q1)), 'ml', 'von 60 ml', q1)
        else:
            film.add(
                out, 'Milch fließt' if t < END else 'Ist fertig', de(15 * q2, 1), 's', 'von 15,0 s', q2, 'Stopp' if t < END else 'Mehr'
            )
    film.save()


class Cappu:
    "Milk with foam first, then coffee. All levels follow the streams; the end is the cappuccino of the start page"

    def __init__(s, film, M=(0.5, 5.6), C=(6.5, 10.3)):
        s.M, s.C = M, C
        c = s.c = CupScene(film, 'cap', [f'cam_s{k}' for k in range(8)], js='cam')
        V = c.V
        s.V = V
        s.mk = Stream(film, 'milk', 3)
        s.co = [Stream(film, 'coffee', 1), Stream(film, 'coffee', 11)]
        s.dr = Drops(film, 'coffee')
        s.dm = Drops(film, 'milk')
        s.R1 = rings(film, V, 'ringe_milch', V.lv[4], [(0, -0.3)])
        s.SX = (-1.05, 1.05)
        s.R2 = rings(film, V, 'ringe_kaffee', V.lv[4], [(x, -0.3) for x in s.SX], amp=0.6)
        s.i1 = Impact(film, 'milch', (168, 134, 100), (255, 248, 232), 11.0, 7)
        s.i2 = Impact(film, 'kaffee', (120, 66, 30), (250, 226, 190), 8.5, 5)
        s.v1 = volume(V, V.lv[4], V.j['floor'])
        s.v2 = volume(V, V.lv[7], V.lv[4])
        s.END = C[1] + 1.9

    def draw(s, t):
        (M0, M1), (C0, C1) = s.M, s.C
        c = s.c
        V = s.V
        q1 = share(M0, M1, t)
        q2 = share(C0, C1, t)
        z = s.v2(q2) if q2 > 0 else s.v1(q1)
        out = c.base.copy()
        k = int(round(t * 60))
        on, on2 = onoff(t, M0, M1), onoff(t, C0, C1)
        if q1 > 0.004:
            E = c.L.draw(out, z)
            on > 0 and rip(out, s.R1, E, int(t * 36), c.ap, gain=(0.38 * on, 0.30 * on), white=(255, 244, 222))
            on2 > 0 and rip(out, s.R2, E, int(t * 36), c.ap, gain=(0.26 * on2, 0.28 * on2), white=(255, 236, 205))
        x, y = V.cam.project(0, -0.3, z)
        q1 > 0.05 and s.i1.draw(out, x, y, k, on, c.ap, 0.26, 0.30, 0.55)
        e, tp, wd = ends(t, M0, M1)
        if t > M0 and tp < y:
            s.mk.draw(out, x, y + 1, k, top=tp, end=e, clip=c.below, width=wd)
        drops(s.dm, out, t, x, y, (M1 + 0.5,), sc=1.0, clip=c.below)
        two(c, out, t, C0, C1, z, s.SX, -0.3, s.co, k, s.i2, on2, c.below)
        for i, sx in enumerate(s.SX):
            x, y = V.cam.project(sx, -0.3, z)
            drops(s.dr, out, t, x, y, (C1 + 0.55 + 0.16 * i, C1 + 1.0 + 0.27 * i), clip=c.below)
        c.steam(out, t + 1, 0.34 * ease((t - 1.5) / 3))
        return out, q1, q2


def cappu():
    film = Film('4b-cappuccino', 'Cappuccino', 'hot', pick=(90, 300, 440, 560, 660, 820))
    S = Cappu(film, (0.6, 7.2), (8.2, 12.4))
    for f in film.frames(930):
        t = f / 60
        out, q1, q2 = S.draw(t)
        if t < S.C[0] - 0.1:
            film.add(out, 'Milch fließt', de(12.5 * q1, 1), 's', 'von 12,5 s', q1)
        else:
            film.add(
                out,
                'Kaffee fließt' if t < S.END else 'Ist fertig',
                str(round(40 * q2)),
                'ml',
                'von 40 ml',
                q2,
                'Stopp' if t < S.END else 'Mehr',
            )
    film.save()


def glassbase(name, title, tint, v, key, pick):
    film = Film(name, title, tint, key=key, pick=pick)
    V = Ves(film, v, tint)
    E0, _ = V.bake(v + '_empty')
    x0, y0, x1, y1 = V.box
    BOX[:] = V.box
    base = V.bgq.copy()
    base[y0:y1, x0:x1] = E0
    gloss = np.maximum(0, base - V.bg * 255) * 0.55
    return film, V, base, gloss


def latte():
    film, V, base, gloss = glassbase('2-latte-macchiato', 'Latte Macchiato', 'hot', 'tall', 2, (90, 300, 470, 600, 720, 960))
    box = V.box
    B = {}
    for b in ('milk', 'foam', 'mix1', 'mix2', 'mix3'):
        p, t = V.bake('tall_' + b, (box[0], 40, box[2], box[3]))
        B[b] = full(p, t)
    L = Level(V, [f'tall_s{k}' for k in range(6)], above=34, below=3, feather=3.0)
    EE = V.ell(V.lv[-1])
    t = (int(EE[0] - EE[2] - 4), int(EE[1] - EE[3] - 4), int(EE[0] + EE[2] + 5), int(EE[1] + EE[3] + 5))
    sp, _ = V.bake('tall_spot', t, name='tall_s_fleck')
    spot = full(sp, t)
    mk = Stream(film, 'milk', 3)
    co = [Stream(film, 'coffee', 1), Stream(film, 'coffee', 11)]
    R = rings(film, V, 'ringe', V.lv[-2], [(0, -0.2)], 0.7, (1.2, 0.66), 1.2)
    dr = Drops(film, 'coffee')
    dm = Drops(film, 'milk')
    S = Steam(film, 'cup')
    i1 = Impact(film, 'milch', (168, 134, 100), (255, 248, 232), 10.0, 7)
    i2 = Impact(film, 'kaffee', (120, 66, 30), (250, 226, 190), 7.5, 5)
    g = np.random.default_rng(3)
    wv = np.interp(np.arange(480), np.arange(0, 481, 14), g.normal(size=35)) * 1.5
    wv = np.convolve(np.pad(wv, 15, 'edge'), np.hanning(31) / 15.0, 'valid')
    wave = np.tile(wv, (320, 1)).astype('f4')
    z0 = V.j['floor']
    v1 = volume(V, 9.9, z0)
    SX = (-0.72, 0.72)
    A0, A1 = 0.6, 7.6
    B0, B1 = 8.6, 13.0
    END = B1 + 1.9
    M = ['milk', 'mix1', 'mix2', 'mix3']
    for f in film.frames(990):
        t = f / 60
        q1 = share(A0, A1, t)
        q2 = share(B0, B1, t)
        zl = v1(q1) + 2.3 * q2
        d = min(2.85 * ease(0.15 + q1 * 0.95), (zl - z0) * 0.55)
        zf = zl - d
        a = 3 * (q2**0.8)
        k = min(2, int(a))
        w = a - k
        out = base.copy()
        on, on2 = onoff(t, A0, A1), onoff(t, B0, B1)
        if q1 > 0.002:
            El = V.ell(zl)
            ma = under(El)
            blend(out, B['foam'], ma)
            body = B[M[k]] * (1 - w) + B[M[k + 1]] * w if w > 0.01 else B[M[k]]
            mb = np.minimum(under(V.ell(max(zf, z0 + 0.05)), 2.2, wave=wave * min(1, zf / 3)), ma)
            blend(out, body, mb)
            E = L.draw(out, zl)
            if q2 > 0:
                u = np.hypot((XS + 0.5 - E[0]) / E[2], (YS + 0.5 - E[1]) / E[3])
                src = bil(spot, np.clip((XS + 0.5 - E[0]) / E[2] * EE[2] + EE[0] - 0.5, 0, 479), YS - E[1] + EE[1])
                blend(out, src, np.clip((0.97 - u) * 12, 0, 1) * ease(q2 * 1.6))
            rip(out, R, E, int(t * 36), gain=(0.42 * (on + 0.6 * on2), 0.32 * (on + 0.6 * on2)), white=(255, 244, 222))
        x, y = V.cam.project(0, -0.2, max(zl, z0))
        q1 > 0.04 and i1.draw(out, x, y, f, on, None, 0.26, 0.30, 0.55)
        e, tp, wd = ends(t, A0, A1)
        if t > A0 and tp < y:
            mk.draw(out, x, y + 1, f, top=tp, end=e, gloss=gloss, width=wd)
        drops(dm, out, t, x, y, (A1 + 0.5,), sc=1.0)
        two(V, out, t, B0, B1, zl, SX, -0.2, co, f, i2, on2, None, gloss)
        for i, sx in enumerate(SX):
            x, y = V.cam.project(sx, -0.2, zl)
            drops(dr, out, t, x, y, (B1 + 0.55 + 0.16 * i, B1 + 1.0 + 0.27 * i))
        S.draw(out, V.cam.cx, V.ell(13.2)[1] - 4, t, 0.30 * ease((t - 2) / 3))
        if t < B0 - 0.2:
            film.add(out, 'Milch fließt', de(15 * q1, 1), 's', 'von 15,0 s', q1)
        else:
            film.add(
                out,
                'Kaffee fließt' if t < END else 'Ist fertig',
                str(round(30 * q2)),
                'ml',
                'von 30 ml',
                q2,
                'Stopp' if t < END else 'Mehr',
            )
    film.save()


def pearls(film):
    "Three sizes of a bubble in water: thin edge, lit above left, a point of light; A4"
    P = []
    for r in (1.3, 2.0, 2.9):
        n = int(r * 2 + 4) | 1
        k = 6
        y, x = np.mgrid[0 : n * k, 0 : n * k] / k + 1 / 12
        x = (x - n / 2) / r
        y = (y - n / 2) / r
        e = np.hypot(x, y)
        m = (
            np.exp(-(((e - 0.88) / 0.16) ** 2))
            * (0.28 + 0.62 * np.clip(-(x * 0.6 + y * 0.8), 0, 1) + 0.25 * np.clip(x * 0.6 + y * 0.8, 0, 1))
            + np.exp(-((x + 0.38) ** 2 + (y + 0.42) ** 2) / 0.045)
            + 0.06 * (e < 0.9)
        )
        P.append(a4(film, f'perle{len(P)}', np.clip(m.reshape(n, k, n, k).mean((1, 3)), 0, 1)))
    return P


def water(rinse=False):
    film, V, base, gloss = glassbase(
        *(
            ('8-spuelen', 'Spülen', 'care', 'bowl', -1, (70, 160, 330, 560, 660, 780))
            if rinse
            else ('3-heisswasser', 'Heißwasser', 'hot', 'water', 2, (70, 160, 330, 560, 660, 840))
        )
    )
    v = V.v
    box = V.box
    yt = int(V.ell(V.lv[-1])[1])
    p, t = V.bake(v + '_full', (box[0], yt, box[2], box[3]))
    B = full(p, t)
    if rinse:  # little water leaves the wall beside it as it is
        yl = int(V.ell(V.lv[4])[1])
        p, t = V.bake('bowl_low', (box[0], yl, box[2], box[3]))
        B0 = full(p, t)
    K = len(V.lv)
    L = Level(V, [f'{v}_s{k}' for k in range(K)], above=(14 if rinse else 24), below=(22 if rinse else 30), feather=14.0)
    SX = (-1.1, 1.1) if rinse else (0,)
    Y0 = -0.3
    st = [Stream(film, 'rinse', 6), Stream(film, 'rinse', 16)] if rinse else [Stream(film, 'water', 5)]
    R = rings(film, V, 'ringe', V.lv[-2], [(s, Y0) for s in SX], 1.3 if rinse else 1.1, (1.3, 0.7), 2.2 if rinse else 1.9, 0.25)
    bb = bub(film, 'schaum', 58, 24, 22, 0.8, 1.9, 4, out=0.5)
    S = Steam(film, 'water')
    dr = Drops(film, 'water')
    z0 = V.j['floor']
    vol = volume(V, V.lv[-1], z0)
    g = np.random.default_rng(8)
    PE = pearls(film)
    BU = [
        (g.uniform(-0.82, 0.82), g.random(), int(g.choice([0, 0, 0, 1, 1, 2])), g.uniform(0.85, 1.15), g.uniform(4, 9), g.uniform(0.2, 1.0))
        for _ in range(22)
    ]
    T0, T1 = 0.6, 10.0
    END = T1 + 2.0
    for f in film.frames(870):
        t = f / 60
        q = share(T0, T1, t)
        z = max(vol(q), z0 + 0.12)
        out = base.copy()
        on = onoff(t, T0, T1)
        y = V.cam.project(0, Y0, z)[1]
        if q > 0:
            fa = ease((t - T0 - 0.36) / 0.4) * (ease((z - z0 - 0.1) / 0.85) if rinse else 1)
            if rinse:
                more = ease((z - V.lv[2]) / (V.lv[4] - V.lv[2]))
                blend(out, B0, under(V.ell(z), 8.0, dy=16) * fa)
                blend(out, B, under(V.ell(z), 8.0, dy=16) * fa * more)
            else:
                blend(out, B, under(V.ell(z), 8.0, dy=16) * fa)
            E = L.draw(out, z, np.full((320, 480), fa, 'f4'))
            calm = on + 0.5 * max(0, 1 - abs(t - T1 - 0.9) / 1.0) * (t > T1 + 0.3) * 0
            for u, ph, sz, sp, wob, dp in BU:  # bubbles rise, the larger ones faster, and burst at the surface
                w_ = (ph + t * sp * (0.34, 0.48, 0.62)[sz] / max(1.2, (z - z0) * 0.45)) % 1
                zz = z0 + 0.25 + w_ * (z - z0 - 0.25)
                xb, yb = V.cam.project(u * V.R(zz) * 0.92, -V.R(zz) * 0.55 * dp, zz)
                al = fa * min(1, w_ * 9) * (0.15 + 0.85 * on if t < T1 + 0.6 else max(0, 0.15 - (t - T1 - 0.6) * 0.1))
                spr(out, PE[sz], xb + math.sin(t * wob + ph * 9) * 1.3, yb, (224, 240, 255), 0.85 * al * min(1, (1 - w_) * 16))
            fo = 0.14 + 0.86 * on if t < T1 + 0.6 else 0.14 * max(0, 1 - (t - T1 - 0.6))
            rip(out, R, E, int(t * 36), gain=(0.60 * fo, 0.44 * fo), white=(232, 244, 255))
            for sx in SX:
                xb, yb = V.cam.project(sx, Y0, z)
                spr(out, bb[f * 2 // 3 % 24], xb, yb, (240, 248, 255), 0.95 * on)
        for i, sx in enumerate(SX):
            x, y = V.cam.project(sx, Y0, z)
            e, tp, wd = ends(t, T0 + 0.05 * i, T1 + 0.05 * i)
            if t > T0 + 0.05 * i and tp < y:
                st[i].draw(out, x, y + 2, f + 7 * i, top=tp, end=e, gloss=gloss * 0.5, width=wd)
            if on > 0.5:  # small drops that spring up
                for j in range(3):
                    w = (t * 1.7 + j / 3 + i * 0.2) % 1
                    n = int(t * 1.7 + j / 3 + i * 0.2)
                    dx = (-1) ** (j + i + n) * (4 + (7 + 3 * ((n * 7 + j) % 3)) * w)
                    dr.draw(
                        out,
                        x + dx,
                        y - 3 - 44 * w * (1 - w) * (0.55 + 0.2 * ((n + j) % 3)),
                        0,
                        0.36,
                        alpha=0.9 * min(1, (1 - w) * 4) * min(1, w * 8),
                    )
            drops(dr, out, t, x, y, (T1 + 0.6 + 0.15 * i, T1 + 1.05 + 0.25 * i), sc=1.0)
        S.draw(
            out, V.cam.cx - 2, V.ell(max(z, V.lv[3 if rinse else 1]))[1] + 4, t, (0.34 if rinse else 0.62) * ease((t - 1.3) / 2.5), w=2.0 if rinse else 2.1
        )
        V_ = 250 if rinse else 200
        film.add(
            out,
            'Wasser fließt' if t < END else 'Fertig' if rinse else 'Ist fertig',
            str(round(V_ * q)),
            'ml',
            f'von {V_} ml',
            q,
            'Stopp' if t < END else ('Fertig' if rinse else 'Mehr'),
        )
    film.save()


def rinse():
    water(True)


def cold():
    "A thin thread that breaks into drops falls through a shaft in the ice; the level is the landed volume"
    film, V, base, gloss = glassbase('5-cold-brew', 'Cold Brew', 'cold', 'cold', 1, (60, 120, 300, 520, 700, 860))
    box = V.box
    yt = int(V.ell(V.lv[-1])[1] - 4)
    p, t = V.bake('cold_full', (box[0], yt, box[2], box[3]))
    B = full(p, t)
    L = Level(V, [f'cold_s{k}' for k in range(9)], above=10, below=2, feather=2.0)
    Z = np.load('r/cold_z.npy')
    put(film, 'eis_hoehe', 'haze', np.clip((Z + 1) * 20, 0, 255).astype('u1'), box)
    Z = full(Z, box, -1.0)
    SXY = (1.15, -1.5)
    st = Stream(film, 'brew', 21)
    dr = Drops(film, 'brew', 0.62)
    R = rings(film, V, 'ringe', V.lv[-2], [SXY], 1.1, (1.4, 0.75), 2.0, 0.2)
    im = Impact(film, 'brew', (60, 18, 8), (250, 170, 120), 7.0, 9, 8)
    z0 = V.j['floor']
    vol = volume(V, V.lv[-1], z0)
    T0, T1 = 0.6, 11.4
    END = T1 + 1.8
    for f in film.frames(870):
        t = f / 60
        q = share(T0, T1, t)
        z = max(vol(q), z0 + 0.1)
        out = base.copy()
        on = onoff(t, T0, T1)
        x, y = V.cam.project(*SXY, z)
        dry = np.clip((Z - z) / 0.08 + 0.5, 0, 1)
        if q > 0:
            E = V.ell(z)
            fa = ease(q * 40)
            blend(out, B, under(E) * fa)
            L.draw(out, z, (1 - dry) * fa)
            rip(out, R, E, int(t * 30), clip=(1 - dry), gain=(0.55 * on * fa, 0.40 * on * fa), white=(255, 196, 158))
            im.draw(out, x, y, f * 2 // 3, on * fa, None, 0.35, 0.5, 0.8)
        e, tp, wd = ends(t, T0, T1)
        if t > T0 and tp < y:
            st.draw(out, x, y + 1, f, top=tp, end=e, gloss=gloss * 0.35, width=wd)
        if on > 0.3:
            for j in range(3):
                w = (t * 2.6 + j / 3) % 1
                n = int(t * 2.6 + j / 3)
                dx = (-1) ** (n + j) * (3 + (6 + 2 * (n % 3)) * w)
                dr.draw(
                    out, x + dx, y - 2 - 34 * w * (1 - w) * (0.6 + 0.2 * (n % 3)), 0, 0.34, alpha=min(1, (1 - w) * 4) * min(1, w * 8) * on
                )
        drops(dr, out, t, x, y, (T1 + 0.5, T1 + 0.85, T1 + 1.3), sc=0.9)
        film.add(
            out, 'Kaffee fließt' if t < END else 'Ist fertig', str(round(120 * q)), 'ml', 'von 120 ml', q, 'Stopp' if t < END else 'Mehr'
        )
    film.save()


def grind():
    import glob

    film = Film('6-mahlen', 'Espresso', 'hot', pick=(20, 60, 140, 260, 400, 500))
    n = len(glob.glob('r/grind_[0-9]*.npz'))
    cam = geo.Cam('grind')
    box = (210, 40, 470, 292)
    bg = glow(cam.cx, TINT['hot'])
    x0, y0, x1, y1 = cam.box
    F_ = []
    for k in range(n):
        c, a = rd(f'grind_{k}')
        c = c[box[1] - y0 : box[3] - y0] * 1.12
        F_.append(np.dstack([c, np.maximum(a[box[1] - y0 : box[3] - y0], c.max(2))]).clip(0, 1))
    P = l8(film, 'mahlwerk', np.array(F_), box)
    P = [(p[..., :3] + bg[box[1] : box[3], box[0] : box[2]] * (1 - p[..., 3:])) * 255 for p in P]
    for f in film.frames(510):
        t = f / 60
        q = float(np.clip((t - 0.6) / 6.8, 0, 1))
        u = max(0, min(t, 7.4) - 0.6)
        u = u * u / 0.6 if u < 0.3 else u - 0.15
        x = (u * 13.333) % n
        k = int(x)
        w = ease((x - k) * 1.0)
        out = bg * 255
        out[box[1] : box[3], box[0] : box[2]] = P[k] * (1 - w) + P[(k + 1) % n] * w
        film.add(
            out,
            'Bohnen werden\ngemahlen' if q < 1 else 'Kaffee wird\ngebrüht',
            de(9 * q, 1) if q < 1 else None,
            's',
            'von 9,0 s' if q < 1 else None,
            q if q < 1 else None,
        )
    film.save()


def heat():
    "The cup of the espresso on a ground that gets warm evenly with the measured temperature; steam only near the end"
    film = Film('7-aufheizen', 'Einschalten', 'hot', key=-1, pick=(10, 120, 250, 400, 560, 680))
    V = Ves(film, 'esp', 'hot')
    p, _ = V.bake('esp_empty')
    d = rd('esp_empty')
    x0, y0, x1, y1 = V.box
    gx, gy = glow_xy(V.cam.cx, 246.0, 150.0, 70.0)
    pool = (gy[:, None] * gx[None]).astype('f4')
    pool /= pool.max()
    S = Steam(film, 'cup')
    cold_ = glow(V.cam.cx, TINT['night']) * 255
    warm_ = V.bg * 255
    a = np.zeros((320, 480, 1), 'f4')
    a[y0:y1, x0:x1, 0] = d[1]
    C = np.zeros((320, 480, 3), 'f4')
    C[y0:y1, x0:x1] = p - (1 - d[1][..., None]) * V.bg[y0:y1, x0:x1] * 255
    cx, cy, A_, B_ = V.ell(V.j['rim'][1], V.j['rim'][0])
    under_ = np.clip((YS - 150) / 110, 0, 1)[..., None]
    for f in film.frames(720):
        t = f / 60
        T = 22 + 73 * (1 - math.exp(-max(0, t - 0.5) / 5.0)) / (1 - math.exp(-10.0 / 5.0))
        T = min(95.0, T)
        q = (T - 22) / 73
        pu = 0.5 + 0.5 * math.sin(t * 2.0)
        g = q * (0.94 + 0.06 * pu)
        b = cold_ * (1 - q) + warm_ * q + pool[..., None] * np.array((96, 44, 15), 'f4') * g * 0.85
        shade = 0.70 + 0.30 * q
        cup = (
            C * np.array((1, 0.985 - 0.0 * q, 0.97 - 0.02 * q)) * (shade + 0.06 * q * under_)
            + a * pool[..., None] * np.array((70, 38, 18), 'f4') * g * 0.14
        )
        out = cup + b * (1 - a)
        S.draw(out, cx - 4, cy - B_ * 0.1, t, 0.30 * ease((q - 0.55) / 0.45))
        film.add(out, 'Maschine heizt auf' if T < 95 else 'Bereit', str(round(T)), '°C', None, q if T < 95 else None, None)
    film.save()


def glowing():
    "The heating coil in both colours of its heat, which the display puts over the cold one"
    V = Ves(Film('7-heizspule', 'Einschalten', 'hot', key=-1, pick=()), 'coil', 'care')
    for p in ('warm', 'hot'):
        V.bake('coil_' + p)
    keep('7-heizspule')


def scale():
    film = Film('9-entkalken', 'Entkalken', 'care', key=-1, pick=(20, 150, 330, 480, 600, 710))
    V = Ves(film, 'coil', 'care')
    I = []
    for p in ('cold', 'lime'):
        a, b = V.bake('coil_' + p)
        o = V.bgq.copy()
        o[b[1] : b[3], b[0] : b[2]] = a
        I.append(o)
    c, l = I
    x0, y0, x1, y1 = V.box
    g = np.random.default_rng(12)
    ns = lambda s: np.asarray(Image.fromarray(g.random((320 // s + 3, 480 // s + 3)).astype('f4')).resize((480, 320), Image.BICUBIC))
    m = 0.50 * ns(46) + 0.30 * ns(18) + 0.20 * ns(7)
    reg = m[y0:y1, x0:x1]
    m = (np.argsort(np.argsort(reg.ravel())) / reg.size).reshape(reg.shape)
    m = 0.75 * m + 0.25 * np.linspace(1, 0, y1 - y0)[:, None]
    m = (m - m.min()) / (m.max() - m.min())
    M = put(film, 'loesung', 'haze', (m * 255).astype('u1'), V.box)
    M = full(M / 255.0, V.box, 9.0)
    PE = pearls(film)
    body = np.clip(np.abs(l - c).max(2) / 50 - 0.7, 0, 1)
    BU = [(g.uniform(-88, 88), g.random(), int(g.choice([0, 0, 0, 0, 1, 1, 2])), g.uniform(0.8, 1.2), g.uniform(3, 7)) for _ in range(60)]
    for f in film.frames(720):
        t = f / 60
        q = float(np.clip((t - 0.8) / 10.2, 0, 1))
        out = c.copy()
        rem = np.clip((M - q * 1.08 + 0.04) / 0.055, 0, 1) * (M < 5)
        blend(out, l, rem)
        edge = np.exp(-(((M - q * 1.08) / 0.045) ** 2)) * (M < 5) * body * (q > 0) * (q < 1)
        blend(out, np.array((255, 250, 240), 'f4'), edge * 0.34)
        act = ease((t - 0.6) / 0.8) * (1 - 0.9 * ease((q - 0.8) / 0.2))
        for u, ph, sz, sp, wob in BU:
            w = (ph + t * sp * (0.16, 0.23, 0.31)[sz]) % 1
            yb = 282 - w * 246
            al = act * min(1, w * 8) * min(1, (1 - w) * 5)
            al > 0 and spr(out, PE[sz], V.cam.cx + u + math.sin(t * wob + ph * 9) * 2, yb, (226, 238, 250), 0.85 * al)
        film.add(
            out,
            'Entkalker wirkt ein' if q < 0.8 else 'Spülen' if q < 1 else 'Fertig',
            str(round(100 * q)),
            '%',
            None,
            q,
            'Abbrechen' if q < 1 else 'Fertig',
        )
    film.save()


ALL = dict(
    espresso=espresso,
    coffee=coffee,
    togo=togo,
    latte=latte,
    water=water,
    flatwhite=flatwhite,
    cappu=cappu,
    cold=cold,
    grind=grind,
    heat=heat,
    glowing=glowing,
    rinse=rinse,
    scale=scale,
)
if __name__ == '__main__':
    for n in sys.argv[1:]:
        ALL[n]()
        PARTS.clear()
