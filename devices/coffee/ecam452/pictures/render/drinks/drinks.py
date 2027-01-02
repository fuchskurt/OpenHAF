import sys, os
from render.scene import scene as S
from render.scene.scene import *

name, W, HH, SA, OUT = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]), sys.argv[5]
CR = (0.52, 0.26, 0.085)
CRD = (0.24, 0.085, 0.02)
ML = (0.86, 0.74, 0.58)
FM = (0.88, 0.79, 0.65)
MC = (0.56, 0.33, 0.16)
opaque = lambda col=DARK, **k: mat('o', col, 0.12, **k)


def coffee_side(z0, z1, crema=0.0):
    h = z1 - z0
    k = crema / h
    s = [(0, (0.070, 0.022, 0.0065)), (0.5, (0.045, 0.0135, 0.004))]
    s += (
        [(1 - k - 0.03, (0.05, 0.014, 0.003)), (1 - k * 0.75, CRD), (1 - k * 0.4, CR), (1, (0.60, 0.33, 0.12))]
        if crema
        else [(0.90, (0.024, 0.007, 0.002)), (0.965, (0.075, 0.022, 0.005)), (1, (0.26, 0.09, 0.02))]
    )
    return sidemat(s, z0, z1, wave=0.02 if crema else 0, rough=0.10, sss=0.0, rim=2.6)


RUBY = (0.80, 0.36, 0.05)


def shrink(k):
    "Real proportion of a small vessel"
    bpy.context.view_layer.update()
    for o in sc.objects:
        o.matrix_world = Matrix.Scale(k, 4) @ o.matrix_world


def espresso():
    saucer(5.9)
    I, z = porcelain(3.75, 5.6, 1.95, at=(0, 0, 0.45))
    fill(I, z, 4.55, PORC, topmat('crema1', 0.22, 0.05), 0.0, at=(0, 0, 0.45))
    shrink(0.80)


def espresso2():
    for x, y, t, r in ((-2.55, 1.5, 'crema2', pi - 0.55), (2.35, -1.5, 'crema1', -0.55)):
        I, z = porcelain(2.95, 5.0, 1.6, at=(x, y, 0), rot=r, hs=0.85, t=0.3)
        fill(I, z, 4.05, PORC, topmat(t, 0.22, 0.05), at=(x, y, 0))


def coffee():
    saucer(6.1)
    I, z = porcelain(4.35, 6.9, 2.2, at=(0, 0, 0.45), belly=0.72)
    fill(I, z, 6.2, PORC, topmat('black', 0.06, 0, 0, 0.5), at=(0, 0, 0.45))


def coffee_long():
    o = [(3.35, 0.0)]
    I, z = mug(3.75, 10.6, PORC, PORC)
    fill(I, z, 9.95, PORC, topmat('black', 0.06, 0, 0, 0.5))


def mug(r, h, m, inside, t=0.34, rot=-0.42, flare=0.0):
    o = spline(
        [
            (0, 0.2, 1),
            (r * 0.80, 0.18, 1),
            (r * 0.84, 0),
            (r * 0.95, 0.10),
            (r, 0.75),
            (r * (1 + flare * 0.4), h * 0.5),
            (r * (1 + flare), h),
        ],
        10,
    )
    i = spline(
        [
            (0, 0.7),
            (r * 0.70, 0.72),
            (r - t - 0.25, 0.95),
            (r - t, 1.7),
            (r * (1 + flare * 0.4) - t, h * 0.5),
            (r * (1 + flare) - t * 0.7, h),
        ],
        10,
    )
    lathe(
        'mug',
        o + [(r * (1 + flare) - t * 0.12, h + 0.11), (r * (1 + flare) - t * 0.55, h + 0.11)] + i[::-1],
        m,
        split=len(o) + 1,
        m2=inside,
        uvr=r,
    )
    sweep(
        'h',
        [(r - 0.1, h * 0.82), (r + 1.3, h * 0.86), (r + 2.35, h * 0.66), (r + 2.1, h * 0.38), (r + 0.9, h * 0.20), (r - 0.1, h * 0.20)],
        0.50,
        0.27,
        m,
        rot=rot,
    )
    return prof([p for p in i if p[0] > r * 0.7]), 0.74


def doppio():
    I, z = doublewall(3.9, 7.4)
    fill(I, z, 5.9, coffee_side(z, 5.9, 1.15), topmat('crema3', 0.22, 0.05), over=0.06)


def ghandle(r, z0, z1, out=2.5, w=0.34, t=0.28, rot=-0.42):
    sweep(
        'gh',
        [(r - 0.06, z1), (r + out * 0.75, z1 + 0.15), (r + out, (z1 * 2 + z0) / 3), (r + out * 0.8, (z1 + 2 * z0) / 3), (r - 0.06, z0)],
        w,
        t,
        GLASS,
        rot=rot,
        ends=(1.5, 1.5),
    )


def americano():
    I, z = tumbler(3.45, 4.0, 9.4, t=0.26, base=0.9)
    ghandle(3.75, 2.3, 7.9)
    fill(I, z, 7.9, coffee_side(z, 7.9), topmat('black', 0.05, 0, 0, 0.5))


def carafe(cold=False):
    b = 5.0
    o = spline(
        [(0, 0.12, 1), (3.9, 0.05), (4.5, 0.25), (b, 1.5), (b * 0.985, 3.2), (4.05, 6.4), (3.05, 8.9), (2.85, 9.9), (3.15, 11.0)], 12
    )
    t = 0.2
    i = [(max(x - t, 0), z + (t if z < 0.6 else 0)) for x, z in o]
    i = [(0, 0.34)] + [p for p in i if p[0] > 0.4]
    lathe('pot', o + [(3.1, 11.1)] + i[::-1], GLASS)
    I = prof([p for p in i if p[0] > 4.0] + [p for p in i if p[1] > 1.5])
    S.CH = CHROME
    lathe('band', [(3.10, 8.75), (3.22, 8.8), (3.06, 9.7), (2.98, 10.05), (2.9, 10.05), (2.9, 8.75)], CHROME)
    return I


def pothandle():
    sweep('ph', [(2.95, 9.55), (4.9, 9.95), (6.35, 8.9), (6.25, 6.4), (5.5, 3.6)], 0.55, 0.30, BLACK, rot=-0.30, ends=(1.1, 0.9))


def pot():
    I = carafe()
    pothandle()
    fill(I, 0.42, 6.6, coffee_side(0.42, 6.6), topmat('black', 0.05, 0, 0, 0.5))
    lathe(
        'lid',
        [
            (0, 11.05),
            (3.2, 11.05),
            (3.35, 11.2),
            (3.3, 11.5),
            (2.6, 11.85),
            (1.0, 12.0),
            (0.62, 12.15),
            (0.62, 12.5),
            (0.95, 12.75),
            (0.9, 13.05),
            (0.5, 13.15),
            (0, 13.17),
        ],
        BLACK,
    )


def cappuccino():
    saucer(6.1)
    I, z = porcelain(4.95, 5.9, 2.3, at=(0, 0, 0.45), belly=0.68, hs=0.92)
    fill(I, z, 5.35, PORC, topmat('cappu', 0.5, 0.3, 0.25, 0.05), 0.55, at=(0, 0, 0.45))


def latte_stops(f=0.72):
    return [
        (0, (0.80, 0.62, 0.44)),
        (f - 0.34, (0.76, 0.55, 0.36)),
        (f - 0.24, (0.42, 0.20, 0.085)),
        (f - 0.14, (0.15, 0.05, 0.016)),
        (f - 0.05, (0.24, 0.10, 0.034)),
        (f, (0.80, 0.66, 0.48)),
        (f + 0.05, FM),
        (1, FM),
    ]


def latte():
    I, z = tumbler(3.05, 3.85, 13.2, t=0.2, base=0.8)
    fill(I, z, 12.3, sidemat(latte_stops(0.72), z, 12.3, 0.06, 0.5, bub=9.2), topmat('foam', 0.5, 0.3, 0.25, 0.05), 0.55)


def milkcoffee():
    o = spline([(0, 0.3, 1), (2.1, 0.25, 1), (2.25, 0), (2.65, 0.05), (2.75, 0.45), (4.5, 2.3), (5.4, 4.6), (5.75, 6.9)], 12)
    i = spline([(0, 0.8), (2.3, 0.95), (4.15, 2.6), (5.05, 4.7), (5.45, 6.9)], 12)
    lathe('bowl', o + [(5.68, 7.0), (5.55, 7.0)] + i[::-1], SAND, split=len(o) + 1, m2=PORC, uvr=5.5)
    fill(prof([p for p in i if p[0] > 2]), 1.0, 5.95, PORC, topmat('milkcoffee', 0.16, 0.0, 0.15, 0.4))


def flatwhite():
    I, z = porcelain(5.15, 6.0, 2.3, LBLUE, PORC, belly=0.70, hs=0.95)
    fill(I, z, 5.2, PORC, topmat('tulip', 0.34, 0.06, 0.2, 0.1), 0.1)


def macchiato():
    I, z = doublewall(3.7, 6.4)
    h = 4.9
    fill(
        I,
        z,
        h,
        sidemat(
            [(0, (0.05, 0.014, 0.003)), (0.62, DARK), (0.74, CRD), (0.84, CR), (0.91, (0.74, 0.52, 0.31)), (0.95, FM), (1, FM)],
            z,
            h,
            0.03,
            0.5,
            rim=0.8,
        ),
        topmat('macchiato', 0.45, 0.2, 0.2, 0.05),
        0.25,
        over=0.06,
    )
    shrink(0.80)


def cappudoppio():
    I, z = doublewall(4.7, 8.6)
    h = 7.9
    fill(
        I,
        z,
        h,
        sidemat(
            [
                (0, (0.05, 0.014, 0.003)),
                (0.40, (0.06, 0.018, 0.005)),
                (0.52, (0.28, 0.11, 0.035)),
                (0.60, (0.55, 0.31, 0.14)),
                (0.68, FM),
                (1, FM),
            ],
            z,
            h,
            0.04,
            0.45,
            bub=5.8,
        ),
        topmat('cappuc', 0.5, 0.3, 0.25, 0.05),
        0.75,
        over=0.06,
    )


def cappumix():
    I, z = tumbler(3.4, 4.35, 9.0, t=0.26, base=0.9, curve=0.15)
    ghandle(3.95, 2.5, 7.6)
    h = 8.1
    fill(
        I,
        z,
        h,
        sidemat(
            [
                (0, (0.42, 0.215, 0.09)),
                (0.45, (0.47, 0.255, 0.115)),
                (0.80, (0.52, 0.30, 0.145)),
                (0.87, (0.80, 0.62, 0.43)),
                (0.91, FM),
                (1, FM),
            ],
            z,
            h,
            0.03,
            0.7,
        ),
        topmat('swirl', 0.5, 0.2, 0.25, 0.05),
        0.15,
    )


def cortado():
    I, z = tumbler(2.95, 3.9, 7.6, t=0.30, base=1.1, facets=10)
    h = 6.5
    fill(
        I,
        z,
        h,
        sidemat(
            [
                (0, (0.70, 0.48, 0.30)),
                (0.25, (0.56, 0.33, 0.165)),
                (0.5, (0.33, 0.145, 0.05)),
                (0.74, (0.20, 0.072, 0.02)),
                (0.84, CR),
                (0.90, (0.78, 0.60, 0.40)),
                (1, FM),
            ],
            z,
            h,
            0.05,
            0.5,
        ),
        topmat('heart', 0.34, 0.06, 0.2, 0.1),
        0.1,
        over=-0.02,
    )


def hotmilk():
    I, z = mug(3.95, 9.2, ROSE, PORC)
    fill(I, z, 8.7, PORC, topmat('foam', 0.5, 0.4, 0.3, 0.05), 0.75)


def hotwater():
    I, z = tumbler(3.45, 4.0, 9.4, t=0.26, base=0.9)
    ghandle(3.75, 2.3, 7.9)
    fill(I, z, 7.6, lit((0.80, 0.93, 1), 0.03, 0.075, (z + 3, z), keep=0.75, edge=0.55, ec=(0.55, 0.82, 1), part=0.6))
    g = random.Random(5)
    for k in range(34):
        a = g.uniform(0, 2 * pi)
        z1 = g.uniform(1.1, 7.5)
        r = I(z1) * (0.97 if k % 3 else g.random())
        s = g.uniform(0.05, 0.13)
        lathe(
            'b', [(0, -s), (s * 0.7, -s * 0.7), (s, 0), (s * 0.7, s * 0.7), (0, s)][::-1], GLASS, 16, (r * math.cos(a), r * math.sin(a), z1)
        )


def tea():
    saucer(6.0, GLASS)
    at = (0, 0, 0.5)
    o = None
    I, z = tumbler(2.7, 4.7, 6.9, t=0.22, base=0.7, curve=0.75, at=at)
    sweep('h', [(4.72, 5.6), (6.1, 6.0), (6.6, 4.9), (5.9, 3.4), (4.55, 2.9)], 0.32, 0.24, GLASS, at, -0.42, ends=(1.5, 1.5))
    fill(I, z, 5.9, lit((0.96, 0.66, 0.0), 0.62, 0.62, (z, 5.9)), at=at)
    for a in (-2.05,):
        p = [
            (3.3 * math.cos(a), 3.3 * math.sin(a), 6.0),
            (4.45 * math.cos(a), 4.45 * math.sin(a), 7.25),
            (4.95 * math.cos(a), 4.95 * math.sin(a), 7.5),
            (5.15 * math.cos(a), 5.15 * math.sin(a), 6.6),
            (5.1 * math.cos(a), 5.1 * math.sin(a), 4.9),
        ]
        cu = bpy.data.curves.new('s', 'CURVE')
        cu.dimensions = '3D'
        cu.bevel_depth = 0.045
        sp = cu.splines.new('NURBS')
        sp.points.add(len(p) - 1)
        sp.use_endpoint_u = True
        for q, x in zip(sp.points, p):
            q.co = (*x, 1)
        ob = bpy.data.objects.new('s', cu)
        link(ob)
        cu.materials.append(mat('thread', (0.85, 0.82, 0.75), 0.8))
        tg = mat('tag', (0.80, 0.74, 0.62), 0.7)
        bpy.ops.mesh.primitive_cube_add(size=1, location=(5.22 * math.cos(a), 5.22 * math.sin(a), 4.05))
        t = bpy.context.object
        t.scale = (0.06, 1.45, 1.7)
        t.rotation_euler = (0, -0.05, a)
        t.data.materials.append(tg)
        lf = mat('leaf', (0.10, 0.22, 0.07), 0.6)
        v = [(0, 0, 0)]
        n = 18
        pts = [(0.48 * math.sin(pi * i / n) * 1, -0.62 + 1.24 * i / n) for i in range(n + 1)]
        vv = [(x * 0.62, z) for x, z in pts] + [(-x * 0.62, z) for x, z in pts[::-1]]
        l = mesh('leaf', [(0, x, z) for x, z in vv], [tuple(range(len(vv)))], lf, False)
        l.location = (5.27 * math.cos(a), 5.27 * math.sin(a), 4.05)
        l.rotation_euler = (0.5, -0.05, a)


def topmat_tea():
    return mat('tt', (0.46, 0.13, 0.012), 0.04, Coat_Weight=0.5)


# cold
def ice_tall(
    seed,
    stops,
    h=11.2,
    top='foam',
    wave=0.05,
    n=9,
    topn=3,
    r0=3.25,
    r1=4.0,
    H_=12.8,
    clear=None,
    dome=0,
    size=2.55,
    streak=1.0,
    scale=0.5,
    rise=0.9,
    topm=None,
    cut=True,
    milk=True,
):
    I, z = tumbler(r0, r1, H_, t=0.2, base=0.8)
    l = fill(
        I,
        z,
        h,
        clear or sidemat(stops, z, h, wave, scale, 0.2, 0.2, streak=streak, ice=0.55),
        topm or topmat(top, 0.3, 0.1, 0.2, 0.2),
        dome,
        over=0.014,
    )
    iced(l, I, cubes(seed, I, z, h, size, n, topn, rise), z, H_ - 0.3, topn if milk else False, cut)
    return I, z


def blackice(z, h, warm=1.0):
    return sidemat(
        [
            (0, (0.060, 0.019, 0.006)),
            (0.3, (0.038, 0.0115, 0.0035)),
            (0.85, (0.028, 0.008, 0.0024)),
            (0.96, (0.07, 0.021, 0.005)),
            (1, (0.24, 0.085, 0.02)),
        ],
        z,
        h,
        0.03,
        0.5,
        0.08,
        0,
        rim=2.2,
    )


def coffee_ice():
    ice_tall(3, None, 10.6, clear=blackice(0.8, 10.6), topm=topmat('black', 0.05, 0, 0, 0.4), size=2.6, milk=False)


def espresso_ice():
    I, z = tumbler(3.9, 4.35, 7.6, t=0.28, base=1.0)
    h = 5.2
    l = fill(I, z, h, coffee_side(z, h, 0.9), topmat('crema2', 0.22, 0.05), over=0.014)
    iced(l, I, cubes(8, I, z, h, 3.1, 5, 3, 1.5), z, 7.4)


def americano_ice():
    m = sidemat(
        [(0, (0.20, 0.062, 0.013)), (0.35, (0.145, 0.042, 0.009)), (0.75, (0.075, 0.021, 0.005)), (1, (0.050, 0.014, 0.004))],
        0.8,
        11.4,
        0.06,
        0.35,
        0.08,
        0.2,
        rim=1.3,
    )
    I, z = ice_tall(21, None, 11.4, clear=m, topm=topmat('black', 0.05, 0, 0, 0.4), size=2.5, n=10, milk=False)
    straw(STEEL)


def straw(m, x=1.3, top=17.0, r=0.33, y=1.2):
    a = Vector((-1.2, -0.2, 1.3))
    b = Vector((x + 1.1, y + 0.5, 14.15))
    d = b - a
    bpy.ops.mesh.primitive_cylinder_add(radius=r, depth=d.length, location=(a + b) / 2, vertices=48)
    o = bpy.context.object
    o.rotation_euler = d.to_track_quat('Z', 'Y').to_euler()
    o.data.materials.append(m)
    for p in o.data.polygons:
        p.use_smooth = len(p.vertices) == 4
    bpy.ops.mesh.primitive_cylinder_add(radius=r * 0.8, depth=0.02, location=b + d.normalized() * 0.01, vertices=48)
    q = bpy.context.object
    q.rotation_euler = o.rotation_euler
    q.data.materials.append(BLACK)


def foamtop(I, z0, z1, tex, dome=0.5, drip=0, seed=0):
    m = sidemat([(0, FM), (1, FM)], z0, z1, 0, 0.5, 0.45, 0.25, bub=z0 - 1)
    o = fill(I, z0, z1, m, topmat(tex, 0.5, 0.3, 0.25, 0.05), dome, over=0.012)
    if drip:
        for v in o.data.vertices:
            x, y, z = v.co
            r = math.hypot(x, y)
            if z <= z0 + 0.01 and r > I(z0) * 0.9:
                v.co.z -= drip * max(0, mnoise.noise(Vector((x * 0.8, y * 0.8, seed))) + 0.25) * 1.3
    return o


def cappu_ice():
    I, z = tumbler(3.5, 4.3, 10.4, t=0.24, base=0.9)
    h = 6.6
    l = fill(
        I,
        z,
        h,
        sidemat(
            [(0, (0.60, 0.38, 0.20)), (0.35, (0.44, 0.235, 0.105)), (0.7, (0.22, 0.085, 0.026)), (1, (0.10, 0.032, 0.009))],
            z,
            h,
            0.07,
            0.5,
            0.2,
            0.2,
            ice=0.55,
        ),
        None,
        over=0.014,
    )
    iced(l, I, cubes(5, I, z, h + 0.9, 2.7, 5, 0), z, h, True)
    foamtop(I, h, 9.6, 'cappuc', 0.6)


def cappumix_ice():
    I, z = tumbler(3.5, 4.3, 10.4, t=0.24, base=0.9)
    ghandle(3.95, 2.8, 8.3)
    h = 7.6
    l = fill(I, z, h, sidemat([(0, (0.47, 0.255, 0.115)), (1, (0.52, 0.30, 0.14))], z, h, 0.3, 0.6, 0.2, 0.2, ice=0.6), None, over=0.014)
    iced(l, I, cubes(15, I, z, h + 0.9, 2.7, 4, 0), z, h, True)
    foamtop(I, h, 8.6, 'swirl', 0.15)
    ps = cubes(19, I, z, 8.6, 2.6, 2, 2, 1.3)
    iced(None, I, ps, z, 10.2, cut=False)


def latte_ice():
    I, z = tumbler(3.05, 3.85, 13.2, t=0.2, base=0.8)
    h = 9.9
    l = fill(
        I,
        z,
        h,
        sidemat(
            [
                (0, ML),
                (0.36, (0.80, 0.62, 0.44)),
                (0.50, (0.56, 0.32, 0.15)),
                (0.66, (0.25, 0.095, 0.028)),
                (0.9, (0.12, 0.038, 0.010)),
                (1, (0.2, 0.07, 0.02)),
            ],
            z,
            h,
            0.08,
            0.45,
            0.2,
            0.2,
            ice=0.55,
        ),
        None,
        over=0.014,
    )
    iced(l, I, cubes(31, I, z, h + 0.8, 2.5, 8, 0), z, h, True)
    foamtop(I, h, 12.2, 'foam', 0.5)


def milkcoffee_ice():
    ice_tall(44, [(0, (0.52, 0.30, 0.14)), (1, (0.48, 0.265, 0.12))], 11.0, 'milkcoffee', 0.3, size=2.6, n=9)
    straw(mat('paper', (0.10, 0.045, 0.022), 0.5), x=1.5)


def flatwhite_ice():
    I, z = tumbler(3.9, 4.35, 7.9, t=0.28, base=1.0)
    h = 6.4
    l = fill(
        I,
        z,
        h,
        sidemat(
            [(0, ML), (0.30, (0.82, 0.66, 0.48)), (0.48, (0.62, 0.38, 0.19)), (0.66, (0.33, 0.14, 0.045)), (1, (0.22, 0.08, 0.02))],
            z,
            h,
            0.16,
            0.45,
            0.2,
            0.2,
            streak=0.45,
            ice=0.5,
        ),
        topmat('bleed', 0.2, 0, 0.2, 0.3),
        over=0.014,
    )
    iced(l, I, cubes(8, I, z, h, 2.9, 6, 3, 1.2), z, 7.7, 3)


def coldmilk():
    I, z = tumbler(3.1, 3.75, 11.6, t=0.22, base=0.9)
    fill(
        I,
        z,
        10.3,
        sidemat([(0, (0.86, 0.79, 0.68)), (1, (0.90, 0.84, 0.74))], z, 10.3, 0.03, 0.4, 0.25, 0.4),
        topmat('milk', 0.14, 0, 0.3, 0.4),
        0.0,
    )


def brew():
    I, z = tumbler(3.75, 3.75, 10.6, t=0.32, base=1.5)
    h = 8.2
    l = fill(I, z, h, lit(RUBY, 0.80, 0.32, (z, h)), over=0.014)
    R = Matrix.Rotation(0.55, 4, 'Z') @ Matrix.Rotation(0.16, 4, 'X')
    iced(l, I, [(Matrix.Translation((0, -0.05, h - 0.55)) @ R, 4.7)], z, 10.4)


def brew_espresso():
    b = 4.9
    lathe(
        'stem',
        [(0, 0.05), (2.4, 0), (2.75, 0.1), (2.5, 0.28), (0.9, 0.55), (0.42, 1.1), (0.36, 2.4), (0.48, 3.9), (1.1, 4.5)]
        + [(x + 0.0, z) for x, z in spline([(1.6, 4.75), (2.9, 5.7), (3.55, 7.4), (3.45, 9.4), (3.2, 10.9)], 10)]
        + [(3.13, 10.98)]
        + [(x - 0.17, z + 0.12) for x, z in spline([(1.6, 4.75), (2.9, 5.7), (3.55, 7.4), (3.45, 9.4), (3.2, 10.8)], 10)][::-1]
        + [(0.9, 4.72), (0, 4.66)],
        GLASS,
    )
    I = prof([(x - 0.17, z + 0.12) for x, z in spline([(1.6, 4.75), (2.9, 5.7), (3.55, 7.4), (3.45, 9.4), (3.2, 10.8)], 10)])
    z = 4.9
    h = 7.9
    fill(I, z, h, lit(RUBY, 0.80, 0.32, (z, h)), over=0.014)
    fill(
        I,
        h - 0.05,
        9.1,
        sidemat(
            [(0, (0.20, 0.062, 0.014)), (0.22, (0.42, 0.19, 0.06)), (0.5, (0.70, 0.46, 0.23)), (1, (0.80, 0.60, 0.37))],
            h,
            9.1,
            0.05,
            0.8,
            0.3,
            0.15,
        ),
        topmat('crema2', 0.35, 0.1),
        0.1,
        over=0.014,
    )


def brew_pot():
    I = carafe()
    pothandle()
    h = 7.4
    l = fill(I, 0.42, h, lit(RUBY, 0.62, 0.34, (0.42, h)), over=0.014)
    g = []
    iced(l, I, cubes(12, lambda z: I(min(z, h)), 0.42, h, 2.5, 8, 2, 0.5), 0.42, 8.6)


def brew_latte():
    ice_tall(
        52,
        [
            (0, ML),
            (0.42, (0.84, 0.70, 0.52)),
            (0.50, (0.62, 0.32, 0.15)),
            (0.57, (0.27, 0.065, 0.018)),
            (0.7, (0.125, 0.022, 0.006)),
            (1, (0.085, 0.014, 0.004)),
        ],
        11.2,
        wave=0.10,
        topm=topmat('black', 0.05, 0, 0, 0.4),
        size=2.5,
        streak=0.6,
    )


def brew_cappu():
    I, z = tumbler(3.25, 4.0, 12.8, t=0.2, base=0.8)
    h = 8.2
    l = fill(
        I,
        z,
        h,
        sidemat(
            [(0, (0.15, 0.027, 0.007)), (0.55, (0.10, 0.017, 0.005)), (0.80, (0.22, 0.055, 0.015)), (1, (0.50, 0.24, 0.10))],
            z,
            h,
            0.16,
            0.6,
            0.1,
            0.08,
            streak=0.3,
            ice=0.45,
            rim=0.5,
        ),
        None,
        over=0.014,
    )
    iced(l, I, cubes(64, I, z, h + 0.9, 2.5, 6, 0), z, h, True)
    foamtop(I, h, 11.6, 'foam', 0.7, 0, 3)


def togo_hot():
    lathe('body', spline([(0, 0.1, 1), (2.75, 0.05), (2.95, 0.3), (3.2, 3), (3.62, 8.3), (3.78, 11.1, 1), (3.6, 11.15)], 12), PORC)
    b = lambda z: 3.2 + (z - 3) * 0.0785
    lathe(
        'sleeve',
        [(b(3.7) - 0.05, 3.7), (b(3.7) + 0.14, 3.78), (b(5) + 0.17, 5), (b(7) + 0.17, 7), (b(8.5) + 0.14, 8.52), (b(8.5) - 0.05, 8.6)],
        SAND,
    )
    lid()


def lid(m=BLACK):
    lathe(
        'lid',
        [
            (3.6, 11.1),
            (3.92, 11.12),
            (3.98, 11.25),
            (3.98, 11.75),
            (3.9, 11.9),
            (3.75, 12.0),
            (3.62, 13.0),
            (3.5, 13.15),
            (3.36, 13.15),
            (3.25, 12.9),
            (3.2, 12.65),
            (0, 12.6),
        ],
        m,
    )
    lathe('ring', [(3.66, 12.16), (3.76, 12.2), (3.74, 12.32), (3.62, 12.36)], CHROME)
    bpy.ops.mesh.primitive_cube_add(size=1, location=(0, -1.6, 12.72))
    q = bpy.context.object
    q.scale = (1.5, 2.0, 0.28)
    md = q.modifiers.new('b', 'BEVEL')
    md.width = 0.13
    md.segments = 4
    q.data.materials.append(m)


GRAPH = stone('graph', (0.11, 0.085, 0.07), 0.35)
WHT = stone('wht', (0.84, 0.82, 0.78), 0.3)
TERRA = stone('terra', (0.56, 0.20, 0.09), 0.4)


def togo(stops=None, top=10.9, wave=0.05, bub=None, side=None, c=None):
    "Travel mug of glass: lid and foot of black silicone, the drink between them in sight."
    I, z = tumbler(3.02, 3.78, 11.1, t=0.2, base=0.8)
    fill(I, z, top, side or sidemat(stops, z, top, wave, 0.5, bub=bub))
    b = lambda q: 3.02 + (3.78 - 3.02) * q / 11.1
    lathe(
        'foot',
        [
            (0, -0.02),
            (b(0) - 0.1, -0.02),
            (b(0) + 0.06, 0.06),
            (b(0) + 0.12, 0.25),
            (b(2.0) + 0.12, 1.95),
            (b(2.0) + 0.06, 2.08),
            (b(2.0) - 0.04, 2.1),
        ],
        c or GRAPH,
    )
    lid(c or GRAPH)


def togo_americano():
    togo(top=10.2, side=coffee_side(0.8, 10.2, 0.0), c=GRAPH)


def togo_cappuccino():
    togo(
        [
            (0, (0.06, 0.018, 0.005)),
            (0.28, (0.09, 0.028, 0.008)),
            (0.38, (0.30, 0.12, 0.04)),
            (0.45, (0.58, 0.34, 0.16)),
            (0.50, FM),
            (1, FM),
        ],
        bub=5.6,
        c=WHT,
    )


def togo_cappumix():
    togo(
        [
            (0, (0.42, 0.215, 0.09)),
            (0.45, (0.47, 0.255, 0.115)),
            (0.82, (0.50, 0.28, 0.13)),
            (0.87, (0.80, 0.62, 0.43)),
            (0.90, FM),
            (1, FM),
        ],
        wave=0.02,
        c=TERRA,
    )


def togo_latte():
    togo(
        [
            (0, (0.84, 0.68, 0.50)),
            (0.36, (0.80, 0.62, 0.44)),
            (0.46, (0.42, 0.20, 0.085)),
            (0.53, (0.13, 0.042, 0.013)),
            (0.64, (0.18, 0.065, 0.02)),
            (0.69, (0.80, 0.66, 0.48)),
            (0.73, FM),
            (1, FM),
        ],
        bub=8.2,
        c=STEEL,
    )


def togo_milkcoffee():
    togo([(0, (0.54, 0.31, 0.15)), (0.93, (0.56, 0.33, 0.16)), (0.97, (0.78, 0.58, 0.38)), (1, (0.84, 0.70, 0.52))], wave=0.01, c=SAND)


def togo_flatwhite():
    togo(
        [(0, (0.30, 0.12, 0.04)), (0.25, (0.36, 0.15, 0.055)), (0.55, (0.60, 0.36, 0.18)), (0.80, (0.80, 0.62, 0.44)), (0.90, FM), (1, FM)],
        wave=0.05,
        c=LBLUE,
    )


def togo_hotmilk():
    togo(
        [(0, (0.86, 0.77, 0.64)), (0.84, (0.88, 0.79, 0.66)), (0.87, (0.80, 0.70, 0.56)), (0.89, FM), (1, (0.92, 0.85, 0.73))],
        wave=0.01,
        bub=9.7,
        c=ROSE,
    )


def togo_cold():
    R0, R1, H_ = 2.95, 3.95, 10.6
    I, z = tumbler(R0, R1, H_, t=0.16, base=0.5)
    h = 9.2
    l = fill(
        I,
        z,
        h,
        sidemat(
            [(0, ML), (0.30, (0.80, 0.62, 0.44)), (0.48, (0.56, 0.32, 0.15)), (0.68, (0.26, 0.10, 0.03)), (1, (0.13, 0.042, 0.011))],
            z,
            h,
            0.13,
            0.45,
            0.2,
            0.2,
            streak=0.5,
            ice=0.55,
        ),
        topmat('bleed', 0.2, 0, 0.2, 0.3),
        over=0.014,
    )
    iced(l, I, cubes(72, I, z, h, 2.5, 9, 3, 0.5), z, H_ - 0.3, 3)
    lid = glassmat('lid', rough=0.02)
    lathe(
        'lid',
        [(3.72, 11.7), (4.12, 11.7), (4.18, 11.85), (4.18, 12.3), (4.08, 12.42)]
        + [(4.0 * math.cos(a), 12.42 + 1.9 * math.sin(a)) for a in np.linspace(0.05, 1.35, 16)]
        + [(3.9 * math.cos(a), 12.34 + 1.86 * math.sin(a)) for a in np.linspace(1.35, 0.05, 16)]
        + [(3.72, 12.2), (3.72, 11.7)],
        lid,
        at=(0, 0, -1.3),
    )
    a = Vector((-0.7, -0.3, 1.0))
    b = Vector((0.55, 0.35, 14.25))
    d = b - a
    bpy.ops.mesh.primitive_cylinder_add(radius=0.36, depth=d.length, location=(a + b) / 2, vertices=48)
    o = bpy.context.object
    o.rotation_euler = d.to_track_quat('Z', 'Y').to_euler()
    o.data.materials.append(mat('st', (0.60, 0.22, 0.06), 0.35))
    for p in o.data.polygons:
        p.use_smooth = len(p.vertices) == 4


ALL = 'espresso espresso2 coffee coffee_long doppio americano pot cappuccino latte milkcoffee flatwhite macchiato cappudoppio cappumix cortado hotmilk hotwater tea coffee_ice espresso_ice americano_ice cappu_ice cappumix_ice latte_ice milkcoffee_ice flatwhite_ice coldmilk brew brew_espresso brew_pot brew_latte brew_cappu togo_hot togo_cold togo_americano togo_cappuccino togo_cappumix togo_latte togo_milkcoffee togo_flatwhite togo_hotmilk'.split()


def frame():
    "Moves the camera sideways to the middle of the vessel, and widens the view for a wide one."
    bpy.context.view_layer.update()
    x = [(o.matrix_world @ v.co).x for o in sc.objects if o.type == 'MESH' for v in o.data.vertices]
    S.SHIFT = (min(x) + max(x)) / 2
    S.WIDTH = max(S.WIDTH, (max(x) - min(x)) * 1.045)
    print('DONE width', round(max(x) - min(x), 1))


import time

t = time.time()
globals()[name]()
frame()
b = time.time() - t
studio(W, HH, SA)
render(OUT)
print('DONE', name, f'build {b:.1f} total {time.time() - t:.1f}')
