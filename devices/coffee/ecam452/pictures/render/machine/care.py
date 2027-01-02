"""Machine and its parts for the animations of care and hand movements, all shapes our own: care VIEW PART... ; each part gives care/VIEW_PART.npz with colour, alpha and depth."""

import sys, os
from render.scene import scene as S
from render.scene.scene import *
from render.scene import care_camera as geo
from mathutils.bvhtree import BVHTree

SAM = int(os.environ.get('SAM', '48'))
BODY = mat('body', (0.060, 0.061, 0.066), 0.38, Coat_Weight=0.18, Coat_Roughness=0.25)
DARKM = mat('dark', (0.012, 0.012, 0.013), 0.6)
GREYM = mat('grey', (0.16, 0.162, 0.17), 0.42)
REDM = mat('red', (0.62, 0.035, 0.02), 0.35, Coat_Weight=0.3)
PANEL = mat('panel', (0.008, 0.008, 0.010), 0.06, Coat_Weight=1.0)
BRUSH = mat('brush', (0.60, 0.58, 0.56), 0.30, Metallic=1.0, Anisotropic=0.5)
WHITEP = mat('whp', (0.84, 0.83, 0.80), 0.35, Coat_Weight=0.2)
SMOKE = glassmat('smoke', (0.62, 0.66, 0.70), 0.02, 1.2, 0.3)
CLEAR = glassmat('clear', (0.97, 0.98, 1), 0.0, 1.3, 0.2)
BLUEP = mat('blp', (0.07, 0.28, 0.62), 0.35)


def grained(n, col, rough):
    "Plastic with a fine grain and a soft sheen"
    m = mat(n, col, rough, Coat_Weight=0.12, Coat_Roughness=0.35)
    w = node(m, 'ShaderNodeTexNoise', Scale=14.0, Detail=3.0)
    b = node(m, 'ShaderNodeBump', Strength=0.10, Distance=0.03)
    c_ = node(m, 'ShaderNodeTexCoord')
    lk(m, c_.outputs['Object'], w.inputs[0])
    lk(m, w.outputs[0], b.inputs['Height'])
    lk(m, b.outputs[0], P(m).inputs['Normal'])
    return m


INNER = grained('inner', (0.050, 0.052, 0.057), 0.44)
PLATE_ = grained('plate', (0.022, 0.023, 0.025), 0.5)


def em(col, k):
    m = mat('em', col, 0.5, Emission_Strength=k)
    P(m).inputs['Emission Color'].default_value = (*col, 1)
    return m


def box(x0, x1, y0, y1, z0, z1, m, r=0.4, bev=0.15, n='b'):
    "Box with rounded upright edges and a small bevel above and below"
    K = 8
    sx, sy = (x1 - x0) / 2, (y1 - y0) / 2
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    r = min(r, sx * 0.98, sy * 0.98)
    v = []
    rings = []
    for z, o in ((z0, -bev), (z0 + bev * 0.3, -bev * 0.3), (z0 + bev, 0), (z1 - bev, 0), (z1 - bev * 0.3, -bev * 0.3), (z1, -bev)):
        R = []
        for ax, ay, a0 in ((1, 1, 0), (-1, 1, 90), (-1, -1, 180), (1, -1, 270)):
            for i in range(K + 1):
                t = math.radians(a0 + 90 * i / K)
                R.append(len(v))
                v.append((cx + ax * (sx - r) + (r + o) * math.cos(t), cy + ay * (sy - r) + (r + o) * math.sin(t), z))
        rings.append(R)
    n_ = len(rings[0])
    f = [tuple(rings[0][::-1]), tuple(rings[-1])]
    for A, B in zip(rings, rings[1:]):
        f += [(A[i], A[(i + 1) % n_], B[(i + 1) % n_], B[i]) for i in range(n_)]
    o = mesh(n, v, f, m)
    for p in o.data.polygons:
        p.use_smooth = len(p.vertices) == 4
    md = o.modifiers.new('e', 'EDGE_SPLIT')
    md.split_angle = 0.9
    return o


def cut(o, *b):
    for c_ in b:
        boolean(o, c_, 'DIFFERENCE')
        bpy.data.objects.remove(c_)
    for p in o.data.polygons:
        p.use_smooth = False
    return o


def turn(ob, ang, ax, at):
    M = Matrix.Translation(at) @ Matrix.Rotation(ang, 4, ax) @ Matrix.Translation(-Vector(at))
    for o in ob:
        o.matrix_world = M @ o.matrix_world


def cyl(a, b, r, m, seg=48, r2=None):
    a, b = Vector(a), Vector(b)
    d = b - a
    o = lathe(
        'c', [(0, 0), (r * 0.92, 0), (r, r * 0.08), (r2 or r, d.length - r * 0.08), ((r2 or r) * 0.92, d.length), (0, d.length)], m, seg
    )
    o.matrix_world = Matrix.Translation(a) @ d.to_track_quat('Z', 'Y').to_matrix().to_4x4()
    return o


# --- places: x right, y into the machine, z up; cm
TX = (6.1, 11.9)
TY = (-2.2, 26.0)
TZ = (3.9, 23.4)  # recess of the tank
PX, PZ = -8.4, 21.6  # port of milk container and water spout


def machine():
    b = box(-12, 12, -2.5, 38, 24, 37.6, BODY, 1.2, 0.35)
    nose = box(-20, 20, -8, -2.5, 20, 45, None, 0.01, 0.0)
    turn([nose], -0.24, 'X', (0, -2.5, 31.0))
    q = box(-20, 20, -8, 2, 31, 45, None, 0.01, 0.0)
    turn([q], -0.34, 'X', (0, -2.4, 31.0))
    bpy.data.objects.remove(nose)
    h2 = box(-9.1, 9.1, 13.5, 35.5, 31.5, 41, None, 1.3, 0)
    fu = box(-2.3, 2.3, 8.9, 12.9, 33, 41, None, 0.5, 0)
    cut(b, q, h2, fu)
    box(-9.05, 9.05, 13.55, 35.45, 31.3, 31.6, DARKM, 1.3, 0)
    p = box(-11.6, 11.6, -0.10, 0.10, -4.1, 4.1, PANEL, 0.05, 0.04)
    p.rotation_euler = (-0.34, 0, 0)
    p.location = (0, -1.02, 35.0 - 0.35)
    d = box(-4.3, 4.3, -0.16, 0.0, -2.3, 2.6, em((0.10, 0.17, 0.26), 0.5), 0.05, 0.01)
    d.rotation_euler = (-0.34, 0, 0)
    d.location = (0, -1.05, 34.65)
    for x, c_ in ((-9.2, (0.7, 0.75, 0.8)), (-6.6, (0.25, 0.55, 0.9)), (6.6, (1, 0.45, 0.12)), (9.2, (0.9, 0.65, 0.2))):
        k = cyl((0, -0.16, 0), (0, -0.02, 0), 0.55, em(c_, 0.9))
        k.matrix_world = Matrix.Translation((x, -1.05, 34.65)) @ Matrix.Rotation(-0.34, 4, 'X') @ k.matrix_world
    low = box(-12, 5.9, 5.2, 38, 3.6, 24.4, BODY, 0.3, 0.05)
    g = box(-7.1, 4.6, 0, 17, 3.0, 13.3, None, 0.3, 0.0)
    cut(low, g)
    box(-7.0, 4.5, 16, 16.8, 3.6, 13.2, DARKM, 0.1, 0)
    box(-12, -10.4, -2.2, 6, 3.6, 24.4, BODY, 0.5, 0.05)  # left cheek of the bay
    w = box(4.9, 6.0, -2.2, 30, 3.6, 24.4, GREYM, 0.2, 0.05)  # wall between bay and tank
    box(6.0, 12, 26.6, 38, 3.6, 24.4, BODY, 0.3, 0.05)
    box(-12, 12, -1.6, 38, 0, 3.5, BODY, 0.6, 0.2)
    o = [box(-0.2, 0.2, -4.6, 4.6, -5.6, 5.6, GREYM, 0.1, 0.08)]  # inner flap in front of the brew unit, slanted
    for q in o:
        q.matrix_world = Matrix.Translation((6.15, 13.5, 13.2)) @ Matrix.Rotation(0.0, 4, 'X')
    b2 = box(-4.6, 4.6, -5.0, -1.0, 22.6, 30.0, BRUSH, 0.5, 0.12)  # coffee outlet: one plain block
    box(-4.8, -4.58, -4.9, -1, 22.6, 30, BLACK, 0.05, 0.02)
    box(4.58, 4.8, -4.9, -1, 22.6, 30, BLACK, 0.05, 0.02)
    port = box(PX - 1.9, PX + 1.9, -2.62, -1.0, PZ - 0.4, PZ + 4.6, DARKM, 0.02, 0.05)
    cyl((PX, -2.75, PZ + 2.0), (PX, -1, PZ + 2.0), 1.1, GREYM)
    rim = box(-9.6, 9.6, 13, 36, 37.4, 39.6, SMOKE, 1.6, 0.1)
    h = box(-9.1, 9.1, 13.5, 35.5, 37, 41, None, 1.3, 0)
    cut(rim, h)
    fr = box(-2.6, 2.6, 8.6, 13.2, 37.5, 37.8, GREYM, 0.6, 0.05)
    fi = box(-2.2, 2.2, 9.0, 12.8, 37, 39, None, 0.5, 0)
    cut(fr, fi)
    for i in range(9):
        box(-9 + i * 2.25, -7.9 + i * 2.25, -0.4, 7.6, 37.55, 37.72, BRUSH, 0.2, 0.03)  # shelf for cups


def flap():
    box(PX - 2.1, PX + 2.1, -2.85, -2.55, PZ - 0.6, PZ + 4.8, BODY, 0.1, 0.1)


def unit(tray=True, bin_=True):
    if tray:
        b = box(-12.6, 12.6, -12.5, 5.0, 0.5, 3.5, BLACK, 1.5, 0.25)
        h = box(-11.6, 11.6, -11.7, 4.3, 1.2, 5, None, 1.1, 0.0)
        cut(b, h)
        q = box(-4, 4, -14, -11.9, 0.4, 1.5, None, 0.4, 0.0)
        cut(b, q)
        for i in range(18):
            box(-11.3 + i * 1.27, -10.5 + i * 1.27, -11.3, 3.9, 3.05, 3.45, BRUSH, 0.15, 0.06)
        box(-11.4, 11.4, -4.2, -3.6, 2.9, 3.44, BRUSH, 0.1, 0.05)
        cyl((9.6, -9.6, 2.9), (9.6, -9.6, 3.75), 0.45, REDM)
        box(-6.8, 4.4, 4.8, 15.6, 0.6, 3.4, BLACK, 0.5, 0.1)
    if bin_:
        grounds()


def grounds():
    "Open box, higher in front, with a lip, a grip in an arched recess and ribs below its floor"
    b = box(-6.7, 4.2, 5.2, 15.6, 3.9, 12.6, INNER, 0.9, 0.15)
    cut(b, box(-6.35, 3.85, 5.55, 15.25, 4.3, 15, None, 0.6, 0.0), box(-6.2, 3.7, 5.7, 15.1, 3.0, 4.1, None, 0.5, 0.0))
    box(-6.9, 4.4, 5.0, 5.5, 3.7, 13.0, BODY, 0.2, 0.12)
    for s in ((-6.9, -6.3, 5.3, 15.8), (3.8, 4.4, 5.3, 15.8), (-6.9, 4.4, 15.2, 15.8)):
        box(*s, 12.3, 12.8, INNER, 0.25, 0.12)
    for x in (-4.2, -1.25, 1.7):
        box(x - 0.14, x + 0.14, 5.8, 15.0, 3.86, 4.2, INNER, 0.05, 0.03)
    box(-6.2, 3.7, 10.2, 10.5, 3.86, 4.2, INNER, 0.05, 0.03)
    g = cyl((-1.25, 4.9, 11.0), (-1.25, 5.15, 11.0), 2.2, DARKM)
    g.matrix_world = (
        Matrix.Translation((0, 0, 11.0)) @ Matrix.Scale(0.36, 4, (0, 0, 1)) @ Matrix.Translation((0, 0, -11.0)) @ g.matrix_world
    )


def pucks(seed=3, n=6, at=(-1.2, 10.4, 5.0), sp=3.2):
    g = random.Random(seed)
    m = mat('puck', (0.045, 0.018, 0.008), 0.95)
    no = node(m, 'ShaderNodeTexNoise', Scale=7.0, Detail=6.0)
    bu = node(m, 'ShaderNodeBump', Strength=0.9, Distance=0.15)
    lk(m, no.outputs[0], bu.inputs['Height'])
    lk(m, bu.outputs[0], P(m).inputs['Normal'])
    for i in range(n):
        o = lathe('p', [(0, 0), (1.9, 0), (2.15, 0.2), (2.15, 1.0), (1.9, 1.2), (0, 1.2)], m, 40)
        o.matrix_world = (
            Matrix.Translation((at[0] + g.uniform(-sp, sp), at[1] + g.uniform(-sp, sp), at[2] + i * 0.75))
            @ Matrix.Rotation(g.uniform(-0.7, 0.7), 4, 'X')
            @ Matrix.Rotation(g.uniform(-0.7, 0.7), 4, 'Y')
        )


def tank(water=0, lid=True, strip_=True):
    x0, x1 = TX[0] + 0.35, TX[1]
    y0, y1 = TY[0], TY[1] - 0.4
    z0, z1 = TZ[0] + 0.2, TZ[1] - 0.9
    b = box(x0, x1, y0 + 0.7, y1, z0, z1, SMOKE, 1.0, 0.2)
    h = box(x0 + 0.28, x1 - 0.28, y0 + 1.0, y1 - 0.3, z0 + 0.4, z1 + 3, None, 0.8, 0.0)
    cut(b, h)
    for p in b.data.polygons:
        p.use_smooth = True
    b.modifiers.new('e', 'EDGE_SPLIT').split_angle = 0.5
    if water:
        w = lit((0.55, 0.80, 0.95), 0.04, 0.42, (z0, z1), keep=0.5, edge=0.4, ec=(0.50, 0.80, 1), part=0.7)
        q = box(x0 + 0.30, x1 - 0.30, y0 + 1.02, y1 - 0.32, z0 + 0.42, z0 + 0.42 + water, w, 0.78, 0.02)
        a = q.data.attributes.new('wall', 'FLOAT', 'FACE')
        [setattr(a.data[i], 'value', float(abs(p.normal.z) < 0.7)) for i, p in enumerate(q.data.polygons)]
    if strip_:
        box(x0 - 0.1, x1 + 0.06, y0 - 0.1, y0 + 0.8, z0 - 0.1, z1 + 0.9, BODY, 0.35, 0.15)
        box(x1 - 0.02, x1 + 0.10, y0 + 1.2, y0 + 2.3, z0 + 8, z0 + 15, DARKM, 0.3, 0.05)
    for z in (z1 - 2.2,):
        box(x1 - 0.02, x1 + 0.05, y0 + 4, y0 + 9, z, z + 0.12, WHITEP, 0.02, 0.01)  # mark of the highest level
    if lid:
        tanklid()


def tanklid():
    x0, x1 = TX[0] + 0.35, TX[1]
    y0, y1 = TY[0], TY[1] - 0.4
    z1 = TZ[1] - 0.9
    box(x0 - 0.05, x1 + 0.05, y0 + 0.85, y1 + 0.05, z1 + 0.02, z1 + 0.75, GREYM, 1.0, 0.15)
    h = box(x0 + 1.9, x0 + 2.5, y0 + 7, y0 + 14, z1 + 0.7, z1 + 1.6, GREYM, 0.2, 0.1)


def brewunit():
    "Flat block with rounded edges that narrows to a tongue, two ribbed red keys, a round field between them, a steel chamber with a fine sieve"
    o = [
        box(-4.4, 4.4, -5.4, 4.4, 0, 3.9, INNER, 2.0, 0.5),
        box(-4.2, 4.2, -5.2, 4.2, 3.95, 4.5, INNER, 1.9, 0.3),
        box(-2.7, 2.7, 3.6, 8.8, 0.6, 3.6, INNER, 1.6, 0.45),
    ]  # a seam between both halves
    o += [
        box(-2.6, 2.6, -4.5, 3.5, 4.45, 4.68, PLATE_, 1.1, 0.1),
        cyl((0, -0.4, 4.6), (0, -0.4, 4.95), 1.45, INNER),
        lathe('r', [(1.22, 4.94), (1.34, 4.94), (1.34, 5.02), (1.22, 5.02)], BRUSH, 64, at=(0, -0.4, 0)),
    ]
    for s in (-1, 1):
        x = s * 3.55
        o.append(box(x - 1.15, x + 1.15, -2.9, 2.1, 3.5, 4.62, DARKM, 0.5, 0.1))
        o.append(box(x - 0.95, x + 0.95, -2.6, 1.8, 3.5, 5.25, REDM, 0.45, 0.3))
        for i in range(6):
            o.append(cyl((x - 0.7, -2.0 + i * 0.64, 5.22), (x + 0.7, -2.0 + i * 0.64, 5.22), 0.13, REDM, 16))
        for i in range(4):
            o.append(
                box(
                    s * 4.36 - 0.1,
                    s * 4.36 + 0.1,
                    -3.9 + (0 if i < 2 else 6.4) + (i % 2) * 0.7,
                    -3.55 + (0 if i < 2 else 6.4) + (i % 2) * 0.7,
                    1.0,
                    3.2,
                    DARKM,
                    0.05,
                    0.03,
                )
            )
        o.append(box(s * 2.35 - 0.3, s * 2.35 + 0.3, 7.0, 9.6, 1.6, 2.5, PLATE_, 0.25, 0.12))
    o += [cyl((0, 6.5, 1.0), (0, 6.5, 4.25), 1.75, BRUSH, 64), cyl((0, 6.5, 4.2), (0, 6.5, 4.3), 1.45, DARKM, 64)]
    for r, n in ((0.35, 6), (0.75, 12), (1.15, 18)):
        for k in range(n):
            a = 2 * pi * k / n
            o.append(cyl((r * math.cos(a), 6.5 + r * math.sin(a), 4.27), (r * math.cos(a), 6.5 + r * math.sin(a), 4.36), 0.07, CHROME, 10))
    bpy.context.view_layer.update()
    M = (
        Matrix.Translation((6.9, 13.4, 13.2))
        @ Matrix.Rotation(0.78, 4, 'X')
        @ Matrix.Rotation(pi / 2, 4, 'Y')
        @ Matrix.Rotation(pi / 2, 4, 'Z')
    )
    for q in o:
        q.matrix_world = M @ q.matrix_world


def milk(level=8.6, knob=None, lid=True, body=True, spout=True):
    at = (PX, -7.4, 0)
    z0 = 6.6
    r = 3.9
    hb = 15.0
    if body:
        I, z = tumbler(3.35, r, hb, t=0.16, base=0.45, at=(at[0], at[1], z0))
        if level:
            fill(
                I,
                z,
                level,
                sidemat([(0, (0.90, 0.84, 0.74)), (1, (0.94, 0.89, 0.80))], z, level, 0.02),
                topmat('milk', 0.14, 0, 0.3, 0.4),
                at=(at[0], at[1], z0),
            )
        cyl((at[0] - 0.8, at[1] + 1, z0 + 0.8), (at[0] - 0.8, at[1] + 1, z0 + hb), 0.28, WHITEP)
    zl = z0 + hb
    if lid:
        lathe('lid', [(3.2, -0.2), (4.0, -0.1), (4.1, 0.1), (4.1, 2.3), (3.85, 2.7), (0, 2.75)], BLACK, 96, at=(at[0], at[1], zl))
        box(at[0] - 2.0, at[0] + 2.0, at[1] + 2.4, at[1] + 4.4, zl + 0.3, zl + 2.6, BLACK, 0.6, 0.2)
        cyl((at[0], at[1] + 4.3, zl + 1.9), (at[0], at[1] + 5.9, zl + 1.9), 1.0, BLACK)
        lathe('rg', [(4.08, 0.55), (4.16, 0.6), (4.16, 0.85), (4.08, 0.9)], CHROME, 96, at=(at[0], at[1], zl))
    if spout:  # leaves the lid at its right side, then points down
        cu = bpy.data.curves.new('s', 'CURVE')
        cu.dimensions = '3D'
        cu.bevel_depth = 0.62
        cu.bevel_resolution = 8
        sp = cu.splines.new('BEZIER')
        sp.bezier_points.add(2)
        for p, (c_, h) in zip(
            sp.bezier_points,
            (
                ((at[0] + 3.0, at[1] - 0.6, zl + 1.2), (0.9, 0, 0)),
                ((at[0] + 5.2, at[1] - 0.6, zl + 0.6), (0.75, 0, -1.0)),
                ((at[0] + 6.1, at[1] - 0.6, zl - 1.6), (0.3, 0, -0.9)),
            ),
        ):
            p.co = c_
            p.handle_left = Vector(c_) - Vector(h)
            p.handle_right = Vector(c_) + Vector(h)
        o = bpy.data.objects.new('s', cu)
        link(o)
        cu.materials.append(BLACK)
        cyl((at[0] + 6.0, at[1] - 0.6, zl - 1.3), (at[0] + 7.1, at[1] - 0.6, zl - 5.4), 0.52, BRUSH)
    if knob is not None:
        a = knob
        lathe('kn', [(0, 0), (2.1, 0), (2.15, 0.15), (2.1, 1.0), (1.95, 1.2), (0, 1.25)], BLACK, 64, at=(at[0], at[1] + 1.0, zl + 2.72))
        k = box(-0.52, 0.52, -3.3, -0.2, 0.25, 1.15, WHITEP, 0.45, 0.15)
        k.matrix_world = Matrix.Translation((at[0], at[1] + 1.0, zl + 2.75)) @ Matrix.Rotation(a, 4, 'Z')


def knob(a):
    milk(knob=a, lid=False, body=False, spout=False)


def waterspout():
    z = PZ + 2.0
    cyl((PX, -2.4, z), (PX, -4.2, z), 1.15, BLACK)
    box(PX - 1.5, PX + 1.5, -9.2, -4.0, z - 1.5, z + 1.4, BLACK, 0.9, 0.35)
    for i in range(5):
        box(PX - 1.58, PX + 1.58, -8.4 + i * 0.8, -8.05 + i * 0.8, z - 1.1, z + 1.0, BODY, 0.1, 0.1)
    cyl((PX, -8.2, z - 1.3), (PX, -8.2, z - 6.0), 0.55, BRUSH)
    cyl((PX, -8.2, z - 5.9), (PX, -8.2, z - 6.9), 0.66, BLACK)


def glassvessel(level=0, cloud=0, at=(-1.3, -8.2, 3.5)):
    I, z = tumbler(3.1, 3.7, 9.0, t=0.2, base=0.6, at=at)
    if level:
        fill(
            I,
            z,
            level,
            sidemat([(0, (0.74, 0.76, 0.76)), (1, (0.86, 0.86, 0.84))], z, level, 0.05, 0.5, 0.1, 0.3)
            if cloud
            else lit((0.8, 0.93, 1), 0.03, 0.09, (z + 3, z), edge=0.5, ec=(0.55, 0.82, 1), part=0.6),
            topmat('milk', 0.1, 0, 0.3, 0.4) if cloud else None,
            at=at,
        )


def cup():
    I, z = porcelain(4.2, 5.6, 2.1, at=(-0.0, -6.4, 3.5), belly=0.7, rot=-0.3)


def filt(at=(9.0, 9.0, 30.0), s=0.62):
    n0 = len(sc.objects)
    b = set(sc.objects)
    lathe('a', spline([(0, 0.3, 1), (2.5, 0.3), (2.7, 0.6), (3.0, 7.0), (3.0, 8.2), (2.8, 8.5, 1)], 8) + [(0, 8.55)], WHITEP, 96)
    lathe('b', [(2.55, 8.5), (2.9, 8.5), (3.05, 8.7), (3.05, 9.6), (2.9, 9.8), (0, 9.85)], BLUEP, 96)
    lathe('f', [(0, -0.9), (1.9, -0.9), (2.0, -0.7), (2.0, 0.35), (0, 0.35)], BLACK, 96)
    for i in range(10):
        a = 2 * pi * i / 10
        o = box(-0.22, 0.22, -0.12, 0.12, 1.6, 6.2, GREYM, 0.1, 0.05)
        o.matrix_world = Matrix.Rotation(a, 4, 'Z') @ Matrix.Translation((0, -2.86, 0))
    for o in set(sc.objects) - b:
        o.matrix_world = Matrix.Translation(at) @ Matrix.Scale(s, 4) @ o.matrix_world


def bottle(at=(9.0, 4.0, 0.0)):
    lathe(
        'fl',
        spline([(0, 0, 1), (3.0, 0), (3.2, 0.3), (3.2, 8.6), (2.9, 9.9), (1.5, 11.2), (1.35, 11.4, 1), (1.35, 12.2, 1)], 8) + [(0, 12.2)],
        WHITEP,
        96,
        at=at,
    )
    lathe('cap', [(1.05, 12.2), (1.05, 13.0), (0, 13.0)], WHITEP, 64, at=at)
    lathe('lb', [(3.2, 2.0), (3.25, 2.05), (3.25, 7.6), (3.2, 7.65)], mat('lb', (0.75, 0.28, 0.05), 0.4), 96, at=at)
    d = lathe('dr', [(0, 0), (1.05, 1.0), (1.15, 1.5), (0.9, 2.1), (0, 2.5)], WHITEP, 32)
    d.matrix_world = Matrix.Translation((at[0] + 0.7, at[1] - 3.05, at[2] + 3.6)) @ Matrix.Scale(0.5, 4, (0, 1, 0))


def hopperlid():
    b = box(-9.5, 9.5, 13.1, 35.9, 39.65, 40.1, SMOKE, 1.6, 0.1)
    q = box(-2.6, 2.6, 12, 15.4, 39, 41, None, 0.5, 0)
    cut(b, q)
    [setattr(p, 'use_smooth', False) for p in b.data.polygons]


def funnelflap():
    box(-2.25, 2.25, 9.0, 12.8, 37.75, 38.05, BLACK, 0.5, 0.08)
    for i in range(5):
        box(-1.6 + i * 0.72, -1.3 + i * 0.72, 9.8, 12.0, 38.02, 38.09, DARKM, 0.1, 0.01)


def funnelopen():
    b = set(sc.objects)
    funnelflap()
    bpy.context.view_layer.update()
    turn([o for o in sc.objects if o not in b], 1.75, 'X', (0, 12.8, 37.9))


def beanme(seed, mm):
    nu, nv = 28, 18
    v = []
    f = []
    L, Wd, Hh = 0.74, 0.52, 0.34
    for j in range(nv + 1):
        th = pi * j / nv
        for i in range(nu):
            p = 2 * pi * i / nu
            x = L * math.cos(th)
            y = Wd * math.sin(th) * math.cos(p)
            z = Hh * math.sin(th) * math.sin(p)
            if z > 0:
                z = z * 0.6 - 0.20 * math.exp(-(((y - 0.05 * math.sin(x * 4 + seed)) / 0.07) ** 2)) * max(0, 1 - (x / L) ** 6)
            v.append((x, y, z))
    for j in range(nv):
        for i in range(nu):
            a = j * nu + i
            b = j * nu + (i + 1) % nu
            f.append((a, a + nu, b + nu, b))
    o = mesh('bean', v, f, mm)
    me = o.data
    bpy.data.objects.remove(o)
    return me


def beanset():
    ms = [
        mat('bm', c_, 0.40, Coat_Weight=0.25, Coat_Roughness=0.28)
        for c_ in ((0.062, 0.0235, 0.0095), (0.085, 0.034, 0.0135), (0.046, 0.017, 0.007), (0.105, 0.044, 0.018))
    ]
    return [beanme(i * 1.7, ms[i % 4]) for i in range(8)]


def beans():
    g = random.Random(2)
    ME = beanset()
    box(-8.9, 8.9, 13.7, 35.3, 31.7, 36.0, mat('bf', (0.02, 0.008, 0.003), 0.9), 1.2, 0)
    for l in range(2):
        for i in range(17):
            for j in range(23):
                x = -8.3 + i * 1.03 + g.uniform(-0.3, 0.3) + 0.5 * (j % 2)
                y = 14.3 + j * 0.92 + g.uniform(-0.25, 0.25)
                if abs(x) > 8.5 or y > 35:
                    continue
                o = bpy.data.objects.new('b', ME[g.randrange(8)])
                link(o)
                o.matrix_world = (
                    Matrix.Translation(
                        (x, y, 36.15 + l * 0.42 + g.uniform(-0.1, 0.12) + 0.5 * math.exp(-((x / 5) ** 2 + ((y - 24) / 6) ** 2)))
                    )
                    @ Matrix.Rotation(g.uniform(0, 6.3), 4, 'Z')
                    @ Matrix.Rotation(g.uniform(-0.8, 0.8) + (pi if g.random() < 0.45 else 0), 4, 'X')
                    @ Matrix.Rotation(g.uniform(-0.5, 0.5), 4, 'Y')
                )


def onebean(k):
    def f():
        g = random.Random(k)
        o = bpy.data.objects.new('b', beanset()[k])
        link(o)
        o.matrix_world = (
            Matrix.Translation((0, 20, 42))
            @ Matrix.Rotation(k * 1.1, 4, 'Z')
            @ Matrix.Rotation(0.9 + k * 1.7, 4, 'X')
            @ Matrix.Scale(1.15, 4)
        )

    return f


def scoop(tip=0.0):
    b = set(sc.objects)
    o = lathe('sc', [(0, 0), (1.5, 0), (1.75, 0.2), (1.85, 2.1), (1.72, 2.1), (1.62, 0.3), (0, 0.2)], BLACK, 64)
    h = box(-0.45, 0.45, 1.6, 9.5, 1.75, 2.05, BLACK, 0.4, 0.08)
    if not tip:
        lathe('pw', [(1.7, 1.9), (1.2, 2.25), (0, 2.5)], mat('pw', (0.06, 0.024, 0.010), 0.95), 48)
    bpy.context.view_layer.update()
    N = [o for o in sc.objects if o not in b]
    [setattr(o, 'matrix_world', Matrix.Rotation(-1.9, 4, 'Z') @ o.matrix_world) for o in N]
    turn(N, -tip, 'X', (0, 0, 1))
    [setattr(o, 'matrix_world', Matrix.Translation((0, 10.6, 41.5)) @ o.matrix_world) for o in N]


def bottletilt():
    b = set(sc.objects)
    bottle((0, 0, 0))
    bpy.context.view_layer.update()
    bpy.data.objects.remove(bpy.data.objects['cap'])
    N = [o for o in sc.objects if o not in b]
    turn(N, -2.05, 'Y', (0, 0, 8))
    [setattr(o, 'matrix_world', Matrix.Translation((13.0, -14.0, 26.0)) @ o.matrix_world) for o in N]


def studio_(view):
    cm = geo.Cam(view)
    k = 3.0
    E = k * k
    L = lambda loc, look, sx, sy, p, col: strip(tuple(cm.at[i] + loc[i] * k for i in range(3)), cm.at, sx * k, sy * k, p * E, col)
    L((-22, -16, 22), 0, 13, 20, 19000, (1, 0.93, 0.85))
    L((24, -10, 10), 0, 6, 26, 7000, (1, 0.84, 0.68))
    L((-20, 26, 10), 0, 5, 26, 9000, (0.85, 0.91, 1))
    L((22, 24, 12), 0, 5, 26, 9000, (1, 0.84, 0.68))
    L((2, 10, 36), 0, 26, 12, 9000, (1, 0.95, 0.88))
    L((4, -40, 8), 0, 12, 14, 2600, (1, 0.95, 0.9))
    wd = bpy.data.worlds.new('w')
    sc.world = wd
    wd.use_nodes = True
    wd.node_tree.nodes['Background'].inputs[0].default_value = (0.045, 0.045, 0.05, 1)
    cam = bpy.data.cameras.new('c')
    cam.type = 'ORTHO'
    cam.ortho_scale = geo.W / cm.px
    o = bpy.data.objects.new('c', cam)
    link(o)
    sc.camera = o
    cam.clip_end = 1000
    f = Vector(cm.f)
    at = Vector(cm.at) - f * 200
    o.matrix_world = Matrix.Translation(at) @ Matrix(
        ((*(cm.r[0], cm.u[0], -f[0]), 0), (*(cm.r[1], cm.u[1], -f[1]), 0), (*(cm.r[2], cm.u[2], -f[2]), 0), (0, 0, 0, 1))
    )
    cam.shift_x = -(cm.c[0] - geo.W / 2) / geo.W
    cam.shift_y = (cm.c[1] - geo.H / 2) / geo.W
    r = sc.render
    r.resolution_x, r.resolution_y = geo.W, geo.H
    c.samples = SAM
    c.use_adaptive_sampling = True
    c.adaptive_threshold = 0.015
    r.threads_mode = 'FIXED'
    r.threads = int(os.environ.get('TH', '2'))
    return cm


def rays(cm, ob, box_):
    "Depth and place of the first point that each ray hits"
    T = []
    dg = bpy.context.evaluated_depsgraph_get()
    for o in ob:
        if o.type not in ('MESH', 'CURVE'):
            continue
        e = o.evaluated_get(dg)
        me = e.to_mesh()
        mw = o.matrix_world
        if len(me.polygons):
            T.append(BVHTree.FromPolygons([mw @ v.co for v in me.vertices], [p.vertices[:] for p in me.polygons]))
    x0, y0, x1, y1 = box_
    Z = np.full((y1 - y0, x1 - x0), 999.0, 'f4')
    Q = np.zeros((y1 - y0, x1 - x0, 3), 'f4')
    f = Vector(cm.f)
    r = Vector(cm.r)
    u = Vector(cm.u)
    at = Vector(cm.at)
    for y in range(y0, y1):
        for x in range(x0, x1):
            p = at + r * ((x + 0.5 - cm.c[0]) / cm.px) + u * (-(y + 0.5 - cm.c[1]) / cm.px) - f * 200
            for t in T:
                h = t.ray_cast(p, f)
                if h[0] is not None and h[3] - 200 < Z[y - y0, x - x0]:
                    Z[y - y0, x - x0] = h[3] - 200
                    Q[y - y0, x - x0] = h[0]
    return Z, Q


def shotpart(view, name, fn, cm):
    "Renders a part alone, cut to its bounds"
    b = set(sc.objects)
    fn()
    bpy.context.view_layer.update()
    ob = [o for o in sc.objects if o not in b]
    bpy.context.view_layer.update()
    dg = bpy.context.evaluated_depsgraph_get()
    P_ = []
    for o in ob:
        e = o.evaluated_get(dg)
        if o.type in ('MESH', 'CURVE'):
            P_ += [cm.project(*(o.matrix_world @ v.co)) for v in e.to_mesh().vertices]
    P_ = np.array(P_)
    x0, y0 = np.maximum(0, np.floor(P_.min(0)) - 4).astype(int)
    x1, y1 = np.ceil(P_.max(0)).astype(int) + 5
    x1, y1 = min(480, x1), min(320, y1)
    r = sc.render
    r.use_border = True
    r.use_crop_to_border = True
    r.border_min_x = (x0 + 0.25) / geo.W
    r.border_max_x = (x1 + 0.25) / geo.W
    r.border_min_y = (geo.H - y1 + 0.25) / geo.H
    r.border_max_y = (geo.H - y0 + 0.25) / geo.H
    S.EXPO = 0.45
    q, al = S.shot(f'care/_{view}_{name}')
    Z, Q = rays(cm, ob, (int(x0), int(y0), int(x1), int(y1)))
    np.savez_compressed(
        f'care/{view}_{name}.npz', rgb=(q * 65535).astype('u2'), a=(al * 65535).astype('u2'), z=Z, p=Q.astype('f2'), box=(x0, y0, x1, y1)
    )
    print('SHOT', view, name, (int(x0), int(y0), int(x1), int(y1)), flush=True)
    for o in ob:
        bpy.data.objects.remove(o)


def bin_turned(a):
    def f():
        b = set(sc.objects)
        grounds()
        bpy.context.view_layer.update()
        turn([o for o in sc.objects if o not in b], a, 'X', (-1.2, 10.4, 8.4))

    return f


PARTS = dict(
    hopperlid=hopperlid,
    funnelflap=funnelflap,
    funnelopen=funnelopen,
    beans=beans,
    bean0=onebean(0),
    bean1=onebean(3),
    bean2=onebean(6),
    scoop=scoop,
    scooptip=lambda: scoop(1.9),
    bottletilt=bottletilt,
    machine=machine,
    flap=flap,
    unit=unit,
    tray=lambda: unit(True, False),
    tank=lambda: tank(0),
    tankfull=lambda: tank(16.2),
    tankopen=lambda: tank(0, False),
    tankopenfull=lambda: tank(16.2, False),
    tanklid=tanklid,
    brewunit=brewunit,
    milk=lambda: milk(knob=-0.5),
    spout=waterspout,
    cup=cup,
    filter=filt,
    pucks=pucks,
    vessel=lambda: glassvessel(),
    vesselfull=lambda: glassvessel(6.2, 1),
    vesselwater=lambda: glassvessel(6.2, 0),
    milknoknob=lambda: milk(),
)
for k_ in range(12):
    PARTS[f'bin{k_}'] = bin_turned(-(k_ / 11) * 2.5)
for k_ in range(12):
    PARTS[f'knob{k_}'] = (lambda a: lambda: knob(a))(-0.65 + 1.95 * k_ / 11)
if __name__ == '__main__':
    view = sys.argv[1]
    cm = studio_(view)
    for n in sys.argv[2:]:
        shotpart(view, n, PARTS[n], cm)
    print('DONE')
