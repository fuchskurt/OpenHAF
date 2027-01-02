"""Brew unit at work, cut open, for the films while it moves: brew [PART...]. Shapes of our own, 1 unit = 1 cm.

The chamber rises by 53.4 mm against the piston above it, whose sieve then touches the floor of the empty chamber. On the way home the floor lifts the
pressed coffee to the rim, and the arm pushes it into the container in front. Each part is drawn alone, so that the firmware moves it as a whole."""

from render.machine.care import *
from render.films.parts import palette, ss
from render.common import store

FLOOR_, RIM_, HEAD = 2.4, 4.0, 7.74  # floor of the chamber at home, its rim above it, sieve of the piston above
R, WALL = 2.3, 0.32  # inside of the chamber
SX, SY = 4.15, 1.3  # spindle and guide
PITCH, TURNS = 0.56, 6
PUCK = 0.95
FALL, TIP = 6, 0.22  # pictures of the coffee that tips, and the angle between two
SILICONE = mat('silicone', (0.55, 0.13, 0.03), 0.42, Coat_Weight=0.2)
COPPER = mat('copper', (0.86, 0.42, 0.20), 0.24, Metallic=1.0)
SATIN = mat('satin', (0.60, 0.58, 0.56), 0.24, Metallic=1.0)
SHELL = grained('shell', (0.013, 0.0133, 0.0145), 0.40)
CARRIER = grained('carrier', (0.030, 0.031, 0.034), 0.34)
EDGE = mat('edge', (0.42, 0.41, 0.40), 0.35, Metallic=0.8)


def coffee(n, col=(0.030, 0.0115, 0.0046)):
    "Ground coffee: coarse grain in colour and height"
    m = mat(n, col, 0.9)
    t = node(m, 'ShaderNodeTexCoord')
    a = node(m, 'ShaderNodeTexNoise', Scale=7.5, Detail=9.0, Roughness=0.72)
    r = node(m, 'ShaderNodeValToRGB')
    r.color_ramp.elements[0].position, r.color_ramp.elements[1].position = 0.40, 0.62
    r.color_ramp.elements[0].color = (*(v * 0.35 for v in col), 1)
    r.color_ramp.elements[1].color = (*(v * 2.9 for v in col), 1)
    b = node(m, 'ShaderNodeBump', Strength=1.0, Distance=0.12)
    lk(m, t.outputs['Object'], a.inputs['Vector'])
    lk(m, a.outputs[0], r.inputs[0])
    lk(m, r.outputs[0], P(m).inputs['Base Color'])
    lk(m, a.outputs[0], b.inputs['Height'])
    lk(m, b.outputs[0], P(m).inputs['Normal'])
    return m


COFFEE = coffee('coffee')


def turned(*a, **k):
    "Solid of revolution whose edges stay sharp"
    o = lathe(*a, **k)
    o.modifiers.new('e', 'EDGE_SPLIT').split_angle = 0.5
    return o


def up(z, fn):
    "Calls fn, and moves what it makes to the height z"

    def f():
        b = set(sc.objects)
        fn()
        bpy.context.view_layer.update()
        for o in set(sc.objects) - b:
            o.matrix_world = Matrix.Translation((0, 0, z)) @ o.matrix_world

    return f


def arcwall(r0, r1, z0, z1, a0, a1, m, bev=0.05, n=72):
    "Part of a tube from the angle a0 to a1, 0 to the right and 90 to the back, with flat cut faces"
    sec = [(r0 + bev, z0), (r1 - bev, z0), (r1, z0 + bev), (r1, z1 - bev), (r1 - bev, z1), (r0 + bev, z1), (r0, z1 - bev), (r0, z0 + bev)]
    v, f, k = [], [], len(sec)
    for i in range(n + 1):
        a = math.radians(a0 + (a1 - a0) * i / n)
        v += [(r * math.cos(a), r * math.sin(a), z) for r, z in sec]
    for i in range(n):
        f += [(i * k + j, (i + 1) * k + j, (i + 1) * k + (j + 1) % k, i * k + (j + 1) % k) for j in range(k)]
    f += [tuple(range(k))[::-1], tuple(n * k + j for j in range(k))]
    o = mesh('arc', v, f, m)
    o.modifiers.new('e', 'EDGE_SPLIT').split_angle = 0.5
    return o


def shell():
    "Open housing with its guide"
    box(-5.7, 5.7, 3.9, 4.3, -1.6, 16.0, SHELL, 0.1, 0.05)
    for s in (-1, 1):
        box(s * 5.5 - 0.22, s * 5.5 + 0.22, -0.4, 4.2, -1.6, 16.0, SHELL, 0.08, 0.05)
        box(s * 5.5 - 0.20, s * 5.5 + 0.20, -0.47, -0.36, -1.6, 16.0, EDGE, 0.03, 0.02)
        box(s * 2.9 - 0.12, s * 2.9 + 0.12, 3.6, 3.95, -1.6, 16.0, SHELL, 0.05, 0.04)
    for z in (0.9, 3.5, 6.1, 8.7, 11.3):
        box(-5.3, 5.3, 3.72, 3.95, z - 0.07, z + 0.07, SHELL, 0.03, 0.03)
    cyl((-SX, SY, -1.4), (-SX, SY, 15.5), 0.36, CHROME, 64)
    for x in (-SX, SX):
        box(x - 0.85, x + 0.85, SY - 0.8, 3.9, -1.5, -0.5, SHELL, 0.4, 0.1)


BX, BF, BB = 4.3, -7.5, -1.2  # half of the width, front and back of the container


def container():
    "Container for the grounds without its front"
    box(-BX, BX, BF, BB, -2.6, -2.4, INNER, 0.5, 0.05)
    box(-BX, BX, BB - 0.15, BB + 0.05, -2.6, 0.5, INNER, 0.05, 0.05)
    box(-BX, BX, BB - 0.18, BB + 0.08, 0.46, 0.56, EDGE, 0.05, 0.03)
    for s in (-1, 1):
        box(s * BX - 0.1, s * BX + 0.1, BF, BB, -2.6, 0.5, INNER, 0.05, 0.05)
        box(s * BX - 0.13, s * BX + 0.13, BF, BB, 0.46, 0.56, EDGE, 0.05, 0.03)
    g = random.Random(11)
    for x, y, z in ((-2.0, -3.3, -2.3), (1.9, -3.0, -2.3), (2.0, -5.3, -2.3), (-1.9, -5.4, -2.3), (0.1, -4.4, -1.6), (-2.0, -3.9, -1.2), (2.1, -3.7, -1.3)):
        puckat((x, y, z + 0.75), g.uniform(-0.4, 0.3), g.uniform(-0.35, 0.35), 0.80)


def puckat(at, a=0.0, b=0.0, s=1.0, h=PUCK):
    "A pressed puck on its floor"
    o = lathe(
        'puck',
        spline([(0, 0, 1), (R - 0.12, 0, 1), (R - 0.03, 0.08), (R - 0.03, h - 0.08), (R - 0.14, h, 1)], 6) + [(R * 0.6, h - 0.03), (0, h - 0.03)],
        COFFEE,
        128,
    )
    o.matrix_world = Matrix.Translation(at) @ Matrix.Rotation(a, 4, 'X') @ Matrix.Rotation(b, 4, 'Y') @ Matrix.Scale(s, 4)
    return o


def front():
    "Front of the container"
    box(-BX - 0.1, BX + 0.1, BF - 0.25, BF + 0.05, -3.2, 0.55, CARRIER, 0.1, 0.1)
    box(-BX - 0.15, BX + 0.15, BF - 0.31, BF + 0.1, 0.45, 0.62, EDGE, 0.1, 0.05)


def spindle(k):
    "Screw that lifts the chamber, in six places of a turn"

    def f():
        v, q = [], []
        na, nz = 48, 560
        z0, z1 = -1.0, 15.5
        for j in range(nz + 1):
            z = z0 + (z1 - z0) * j / nz
            for i in range(na):
                a = 2 * pi * i / na
                t = ((z / PITCH) - i / na - k / TURNS) % 1.0
                w = min(1.0, max(0.0, 1.7 - abs(t - 0.5) * 5.2))
                r = 0.33 + 0.13 * w
                v.append((SX + r * math.cos(a), SY + r * math.sin(a), z))
        for j in range(nz):
            for i in range(na):
                a, b = j * na + i, j * na + (i + 1) % na
                q.append((a, b, b + na, a + na))
        mesh('sp', v, q, SATIN)

    return f


OPEN = 62  # half of the angle that is cut out of the front, towards the camera
AIM = -90 + 22


def chamber():
    "Carrier with the steel chamber, whose front is cut away above its floor"
    a0, a1 = AIM + OPEN, AIM + 360 - OPEN
    arcwall(R, R + 0.10, -0.1, RIM_, a0, a1, SATIN, 0.02)
    arcwall(R + 0.10, R + WALL, -1.0, RIM_ - 0.05, a0, a1, CARRIER, 0.06)
    for a in (a0, a1):  # the cut faces are bright
        o = box(R - 0.01, R + WALL + 0.01, -0.03, 0.03, 0.5, RIM_, EDGE, 0.01, 0.01)
        o.matrix_world = Matrix.Rotation(math.radians(a), 4, 'Z') @ o.matrix_world
    for z in (1.0, 2.0, 3.0):
        arcwall(R + WALL - 0.02, R + WALL + 0.12, z, z + 0.16, a0 + 1, a1 - 1, CARRIER, 0.04)
    for s in (-1, 1):
        box(*sorted((s * 2.2, s * SX)), SY - 0.55, SY + 0.55, -1.0, 0.55, CARRIER, 0.15, 0.1)
        cyl((s * SX, SY, -1.25), (s * SX, SY, 0.85), 0.78, CARRIER, 64)
        cyl((s * SX, SY, 0.80), (s * SX, SY, 1.05), 0.60, COPPER, 64)
    skirt()


def skirt():
    "Lower front of the chamber, which hides its floor"
    arcwall(R, R + WALL, -1.0, 0.45, AIM - OPEN - 1, AIM + OPEN + 1, CARRIER, 0.06)
    arcwall(R + WALL - 0.02, R + WALL + 0.05, 0.30, 0.50, AIM - OPEN - 1, AIM + OPEN + 1, EDGE, 0.02)
    turned('base', [(0, -1.35), (1.9, -1.35), (2.2, -1.25), (2.55, -1.0), (2.55, -0.9), (0, -0.9)], CARRIER, 96)


def ground():
    "Floor of the chamber on its rod: a steel sieve with a ring of silicone"
    turned('fl', [(0, -0.5), (R - 0.1, -0.5), (R - 0.04, -0.44), (R - 0.04, -0.06), (R - 0.10, 0.0), (0, 0.0)], SATIN, 128)
    turned('or', [(R - 0.08, -0.34), (R - 0.01, -0.30), (R - 0.01, -0.18), (R - 0.08, -0.14)], SILICONE, 128)
    holes(0.0, 1)
    cyl((0, 0, -4.2), (0, 0, -0.45), 0.5, SATIN)


def holes(z, side):
    for r, n in ((0.0, 1), (0.42, 6), (0.84, 12), (1.26, 18), (1.68, 24)):
        for k in range(n):
            a = 2 * pi * k / n
            x, y = r * math.cos(a), r * math.sin(a)
            cyl((x, y, z), (x, y, z + side * 0.012), 0.075, BLACK, 12)


def head():
    "Fixed piston with its sieve, and the copper pipe of the water"
    turned(
        'hd',
        [(0, 0.06), (R - 0.28, 0.06), (R - 0.10, 0.10), (R - 0.05, 0.16), (R - 0.05, 0.62), (R - 0.16, 0.72), (R - 0.16, 0.90)]
        + [(R - 0.05, 1.0), (R - 0.05, 1.35), (R - 0.35, 1.5), (1.5, 1.6), (1.5, 4.6), (0, 4.6)],
        SATIN,
        160,
    )
    turned('or', [(R - 0.18, 0.70), (R - 0.01, 0.74), (R + 0.0, 0.80), (R - 0.01, 0.88), (R - 0.18, 0.92)], SILICONE, 160)
    turned('sv', [(0, 0.0), (R - 0.34, 0.0), (R - 0.28, 0.07)], SATIN, 160)
    holes(0.0, -1)
    turned('cl', [(1.48, 1.9), (1.62, 1.95), (1.62, 2.25), (1.48, 2.3)], COPPER, 96)
    box(-5.5, 5.5, -1.7, 3.9, 4.45, 9.0, SHELL, 0.4, 0.12)
    box(-5.45, 5.45, -1.76, -1.66, 4.50, 4.62, EDGE, 0.05, 0.02)
    cu = bpy.data.curves.new('p', 'CURVE')
    cu.dimensions = '3D'
    cu.bevel_depth = 0.24
    cu.bevel_resolution = 8
    sp = cu.splines.new('BEZIER')
    sp.bezier_points.add(2)
    for p, (c_, h) in zip(
        sp.bezier_points, (((1.2, -0.6, 2.9), (0.9, -0.5, 0)), ((2.9, -1.3, 3.6), (0.2, 0, 0.5)), ((3.0, -1.3, 4.9), (0, 0, 0.5)))
    ):
        p.co = c_
        p.handle_left, p.handle_right = Vector(c_) - Vector(h), Vector(c_) + Vector(h)
    o = bpy.data.objects.new('p', cu)
    link(o)
    cu.materials.append(COPPER)
    cyl((1.1, -0.55, 2.9), (1.75, -0.88, 2.9), 0.36, COPPER)


def arm():
    "Arm that pushes the coffee off the rim; here behind the chamber"
    arcwall(R + 0.05, R + 0.30, 0.12, 1.0, 25, 155, CARRIER, 0.06, 40)
    arcwall(R + 0.02, R + 0.10, 0.14, 0.36, 25, 155, SILICONE, 0.02, 40)
    box(-0.55, 0.55, R + 0.2, 9.0, 0.35, 0.85, CARRIER, 0.1, 0.06)


def bed(k):
    "Coffee in the chamber: loose with an uneven top, and pressed. Its lower part is behind the front of the chamber"

    def f():
        if k == 1:
            lathe('bd', [(0, -0.4), (R - 0.01, -0.4), (R - 0.01, BED - 0.05), (R - 0.06, BED), (0, BED)], COFFEE, 160)
            return
        g = np.random.default_rng(5)
        wave = [(g.uniform(0.5, 3.4), g.uniform(0, 2 * pi), g.uniform(0, 2 * pi)) for _ in range(40)]
        v, q = [], []
        n, rows = 160, 46
        for j in range(rows + 1):
            r = (R - 0.01) * j / rows
            for i in range(n):
                x, y = r * math.cos(2 * pi * i / n), r * math.sin(2 * pi * i / n)
                z = sum(math.sin(m * (x * math.cos(a) + y * math.sin(a)) * 1.6 + b) / (0.7 + m) for m, a, b in wave) * 0.045
                v.append((x, y, BED - 0.20 * (r / R) ** 2 - 0.06 + z))
        v += [(x, y, -0.4) for x, y, _ in v[-n:]]
        for j in range(rows + 1):
            q += [(j * n + i, (j + 1) * n + i, (j + 1) * n + (i + 1) % n, j * n + (i + 1) % n) for i in range(n)]
        mesh('bd', v, q, COFFEE)

    return f


def fall(k):
    "Pressed coffee, which tips to the front"
    return lambda: puckat((0, 0, 0), k * TIP)


BED = 2.0  # height of the loose coffee
NAMES = {
    'b_shell': (shell, 1, 0),
    'b_bin': (container, 1, 0),
    'b_front': (front, 1, 0),
    'b_head': (head, 1, HEAD),
    'b_chamber': (chamber, 1, FLOOR_),
    'b_skirt': (skirt, 1, FLOOR_),
    'b_floor': (ground, 1, FLOOR_),
    'b_arm': (arm, 1, FLOOR_ + RIM_),
    'b_bed': (bed, 2, FLOOR_),
    'b_spindle': (spindle, TURNS, 0),
    'b_puck': (fall, FALL, FLOOR_),
}
# what throws its shadow on a part without being in its picture
SHADE = {'b_shell': [(head, HEAD)], 'b_floor': [(chamber, FLOOR_)], 'b_skirt': [], 'b_front': [], 'b_bin': [(front, 0)]}
# what covers a part without being in its picture
COVER = {'b_bed': [(chamber, FLOOR_)]}


def main(names):
    cm = studio_('b')
    sc.camera.data.clip_start = 0.1
    for n in names:
        fn, count, z = NAMES[n]
        others = []
        for f, h in SHADE.get(n, []) + COVER.get(n, []):
            b = set(sc.objects)
            up(h, f)()
            for o in set(sc.objects) - b:
                o.visible_camera = n in COVER
                o.is_holdout = n in COVER
                others.append(o)
        for k in range(count):
            shotpart('b', n[2:] + (str(k) if count > 1 else ''), up(z, fn if count == 1 else fn(k)), cm)
        for o in others:
            bpy.data.objects.remove(o)


def hidden(by):
    "What this part leaves of the picture of another one: nothing shows through where it fades"
    d = np.load(f'care/{by}.npz')
    m = np.ones((320, 480), 'f4')
    x0, y0, x1, y1 = (int(i) for i in d['box'])
    m[y0:y1, x0:x1] -= d['a'] / 65535.0
    return m


BEHIND = {'b_shell': 'b_head', 'b_spindle': 'b_head', 'b_bin': 'b_front'}


def finish():
    "Writes the parts: the pictures of a loop get one size, and the housing fades into the dark"
    for n, (_, count, _) in NAMES.items():
        D = [np.load(f'care/{n}{k if count > 1 else ""}.npz') for k in range(count)]
        x0, y0 = (min(int(d['box'][i]) for d in D) for i in (0, 1))
        x1, y1 = (max(int(d['box'][i]) for d in D) for i in (2, 3))
        A = np.zeros((count, y1 - y0, x1 - x0, 4), 'f4')
        for k, d in enumerate(D):
            u, v, p, q = (int(i) for i in d['box'])
            a = d['a'] / 65535.0
            A[k, v - y0 : q - y0, u - x0 : p - x0] = np.dstack([d['rgb'] / 65535.0, np.maximum(a, (d['rgb'] / 65535.0).max(2))])
        if n in BEHIND:
            A *= hidden(BEHIND[n])[y0:y1, x0:x1][None, ..., None]
        if n in ('b_shell', 'b_head', 'b_spindle'):
            X, Y = np.arange(x0, x1), np.arange(y0, y1)[:, None]
            A *= (ss(478, 452, X) * ss(226, 246, X) * ss(0, 34, Y) * ss(320, 290, Y))[None, ..., None]
        if n in ('b_bin', 'b_front'):
            A *= ss(320, 303, np.arange(y0, y1)[:, None])[None, ..., None]
        m = A[..., 3].max(0) > 0.01
        r, c_ = np.where(m.any(1))[0], np.where(m.any(0))[0]
        A = A[:, r[0] : r[-1] + 1, c_[0] : c_[-1] + 1]
        C, ix = palette(A.reshape(-1, 4))
        al = np.round(C[:, 3:] * 255) / 255.0
        C = np.round(np.clip(C[:, :3] / np.maximum(al, 1 / 255.0), 0, 1) * 255) * (al > 0)
        store.save(
            'films',
            n,
            'colours',
            ix.reshape(A.shape[:3]).astype('u1').squeeze(0) if count == 1 else ix.reshape(A.shape[:3]).astype('u1'),
            (x0 + c_[0], y0 + r[0]),
            np.hstack([C, al * 255]).round().astype('u1'),
        )
        print(n, A.shape, (x0 + c_[0], y0 + r[0]), flush=True)


if __name__ == '__main__':
    import sys

    own = sys.argv[1:] or [*NAMES]
    if own != ['finish']:
        main(own)
    if own == ['finish'] or not sys.argv[1:]:
        finish()
