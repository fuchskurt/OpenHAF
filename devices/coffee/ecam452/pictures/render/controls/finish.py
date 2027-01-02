"""The finished parts that no film makes: keys, discs, signs, fonts and the table of the vessels: finish [FAMILY...]"""

import sys, struct
from render.pages.draft import *
import json
from render.common import store
from render.drinks import export
from render.films import films
from render.films.parts import Ves

SIGN = dict(
    back='back',
    menu='menu',
    overview='grid',
    row='single',
    star='star',
    undo='reset',
    plus='plus',
    minus='minus',
    warning='warn',
    bean='beanf',
    power='power',
    next='fwd',
    light='bulb',
    socket='plug',
    window='window',
    door='door',
    temperature='thermo',
    humidity='drop',
    washer='washer',
    scene='moon',
    cover='cover',
    fan='fan',
    energy='energy',
    person='person',
    motion='motion',
    other='other',
    check='check',
    pencil='pencil',
    shift='shift',
    erase='erase',
    speaker='speaker',
    module='waves',
    board='chip',
    display='screen',
    pictures='image',
    milk='jug',
    filter='cartridge',
    unit='brewer',
    descale='lime',
    language='globe',
    brightness='sun',
    grounds='drawer',
)
SIGN |= {'weather-' + n: n for n in ('partly', 'cloud', 'rain', 'snow', 'fog', 'storm')}
SIGN |= {'star-chosen': 'starf', 'bean-empty': 'bean', 'star-small': 'starf', 'jug-small': 'jug_', 'spout-small': 'tap'}
ALL = ''.join(map(chr, range(32, 127))) + 'ÄÖÜäöüßé°–…·×−'
DIGITS = ' 0123456789:,.–−'


def keys():
    for n in store.names('KEYS'):
        if n == 'ring-order':
            store.save('keys', n, 'haze', controls.order(), (268, 70))
            continue
        if n == 'gauge-order':
            store.save('keys', n, 'haze', controls.order(100, controls.DIAL))
            continue
        m = 'start' if n == 'done' else n
        r = controls.part('keys/' + m).astype('f8')
        at = (-controls.GAP,) * 2
        if n in ('ring', 'gauge-light'):
            r = r[12:-12, 12:-12]
            at = (268, 70) if n == 'ring' else (0, 0)
        if n == 'gauge':
            r = r[6:-6, 6:-6]
            at = (-6, -6)
        i, c = export.pack(r[..., :3], r[..., 3], False)
        store.save('keys', n, 'colours', i, at, c)


def symbols():
    for n in store.names('SYMBOLS'):
        r = controls.part('symbols/' + n).astype('f8')
        e = controls.GAP + (controls.LARGE if r.shape[0] > 200 else 0)
        if n in ('grounds', 'tank'):
            r = r[1:-1, 1:-1]
            e -= 1
        i, c = export.pack(r[..., :3], r[..., 3], False)
        store.save('symbols', n, 'colours', i, (-e, -e), c)


def signs():
    for n in store.names('SIGNS'):
        z = {'star-small': 16, 'jug-small': 20, 'spout-small': 20}.get(n, 28)
        k = 8
        m = Image.new('L', (z * k, z * k), 0)
        ICON[SIGN[n]](Ic(ImageDraw.Draw(m), k, z / 2, {16: 15, 20: 19, 28: 24}[z] / 24, {16: 1.6, 20: 1.9, 28: 2.3}[z]))
        store.save('signs', n, 'mask', np.asarray(m.resize((z, z), Image.LANCZOS)))


def turned(m):
    "Lines from the right column on, from the top down, two points in a byte, the first one in the low bits"
    m = m.T[::-1]
    m = np.pad(m, ((0, 0), (0, m.shape[1] % 2)))
    return (m[:, 0::2] | m[:, 1::2] << 4).astype('u1').tobytes()


def fonts():
    for n in store.names('FONTS'):
        w, s = n.split('-')
        f = F({'light': 'Light', 'medium': 'Medium', 'semibold': 'SemiBold'}[w], int(s))
        up, down = f.getmetrics()
        T = b''
        M = b''
        C = sorted(DIGITS if int(s) > 30 else ALL, key=ord)
        for ch in C:
            x0, y0, x1, y1 = f.getbbox(ch, anchor='ls')
            x0 = min(0, x0) if x0 < 0 else x0
            a = round(f.getlength(ch))
            if x1 <= x0 or y1 <= y0:
                T += struct.pack('<H6BI', ord(ch), 0, 0, 0, 0, a, 0, len(M))
                continue
            m = Image.new('L', (x1 - x0, y1 - y0), 0)
            ImageDraw.Draw(m).text((-x0, -y0), ch, font=f, fill=255, anchor='ls')
            T += struct.pack('<H6BI', ord(ch), x1 - x0, y1 - y0, max(0, x0), max(0, up + y0), a, 0, len(M))
            M += turned(np.round(np.asarray(m) / 17).astype('u1'))
        store.table('fonts', n, struct.pack('<HH', len(C), up + down) + T + M)


VESSELS = dict(
    esp=('esp', 'esp', (-1.0, 1.0), 0, -0.15),
    cap=('cap', 'cam', (-1.05, 1.05), 0, -0.3),
    tall=('tall', 'tall', (-0.72, 0.72), 0, -0.2),
    cof=('cof', 'cof', (-1.0, 1.0), 0, -0.3),
    togo=('togo', 'togo', (-1.0, 1.0), 0, -0.3),
    water=('water', 'water', (0, 0), 0, -0.3),
    fw=('fw', 'fw', (-1.0, 1.0), 0, -0.2),
    cold=('cold', 'cold', (1.15, 1.15), 1.15, -1.5),
    bowl=('bowl', 'bowl', (-1.1, 1.1), 0, -0.3),
)


def tables():
    "For each vessel: the rim, the places of impact from the middle of a level, the share of each surface, and the ellipse of 65 shares; all in 1/16 of a point"
    q = lambda *v: b''.join(struct.pack('<h', round(x * 16)) for x in v)
    O = b''
    for v, (cam, js, two, one, y0) in VESSELS.items():
        V = Ves(None, cam, 'hot')
        V.j = json.load(open(f'r/{js}.json'))
        V.lv = np.array(V.j['level'])
        V.rr = np.array(V.j['r'])
        z0 = V.j['floor']
        h = films.volume(V, V.lv[-1], z0)
        S = np.linspace(0, 1, 2001)
        H = np.array([h(s) for s in S])
        cx, cy, a, b = V.ell(V.j['rim'][1], V.j['rim'][0])
        O += q(cx, cy, a, b)
        z = V.lv[len(V.lv) // 2]
        m = V.ell(z)
        O += b''.join(q(*(p - c for p, c in zip(V.cam.project(x, y0, z), m))) for x in (*two, one))
        k = [round(1024 * float(np.interp(l, H, S))) for l in V.lv]
        O += struct.pack('<10H', len(k), *(k + [1024] * (9 - len(k))))
        O += b''.join(q(*V.ell(h(i / 64))[1:]) for i in range(65))
    store.table('tables', 'vessels', O)


if __name__ == '__main__':
    for n in sys.argv[1:] or ('keys', 'symbols', 'signs', 'fonts', 'tables'):
        globals()[n]()
        print(n, flush=True)
