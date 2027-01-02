from render.scene.stage import *
from render.scene import stage as st

which = sys.argv[1]
test = len(sys.argv) > 2
at = (0, 0, 0)


def dump(LV, I, z, rim):
    json.dump(dict(level=LV, r=[I(l) for l in LV], rim=rim, floor=z), open(f'r/{which}.json', 'w'))


def refl():
    for o in [o for o in sc.objects if o not in STAGE]:
        o.matrix_world = Matrix.Scale(-1, 4, (0, 0, 1)) @ o.matrix_world
    for o in STAGE:
        if o.type == 'MESH':
            o.hide_render = True
    shot(which + '_refl', samples=40)


if which == 'tall':
    stage('tall')
    I, z = tumbler(3.05, 3.85, 13.2, t=0.2, base=0.8)
    M = 12.2
    K = 6
    LV = [1.5 + (M - 1.5) * k / (K - 1) for k in range(K)]
    dump(LV, I, z, [3.68, 13.25])
    shot('tall_empty')
    MK = (0.82, 0.66, 0.49)
    FO = (0.90, 0.82, 0.69)
    top = topmat('foam', 0.5, 0.3, 0.25, 0.05)
    n = lambda q: (q - z) / (M - z)

    # the coffee settles on the milk (up to 6.3 cm) and below the foam (from 9.2 cm)
    def mix(a):  # a: 0..1 of the coffee
        lo = 7.9 - 2.0 * a
        hi = 9.35
        B = (0.13, 0.043, 0.013)
        C = (0.40, 0.185, 0.075)
        d = 0.35 + 0.65 * a
        L = lambda p, q, t: tuple(x * (1 - t) + y * t for x, y in zip(p, q))
        return sidemat(
            [
                (0, MK),
                (n(lo - 2.2 * a - 0.2), L(MK, (0.76, 0.55, 0.36), a)),
                (n(lo - 0.9 * a), L(MK, C, a)),
                (n(lo + 0.25), L(C, B, d)),
                (n(hi - 0.5), L(C, B, d * 0.9)),
                (n(hi), (0.30, 0.125, 0.045)),
                (1, (0.34, 0.15, 0.055)),
            ],
            z,
            M,
            0.085,
            0.62,
        )

    bodies = dict(
        milk=sidemat([(0, (0.80, 0.64, 0.47)), (1, MK)], z, M, 0.05, 0.5),
        foam=sidemat([(0, FO), (1, FO)], z, M, 0, 0.5, 0.45, 0.25, bub=0),
        mix1=mix(0.3),
        mix2=mix(0.65),
        mix3=mix(1.0),
    )
    for b in ['milk', 'foam', 'mix3'] if test else bodies:
        _, o = news(lambda: fill(I, z, M + 0.55, bodies[b], top, 0))
        shot('tall_' + b)
        rm(o)
    for k in [2, 5] if test else range(K):
        _, o = news(lambda: fill(I, z, LV[k], bodies['foam'], top, 0.35))
        shot(f'tall_s{k}')
        rm(o)
    _, o = news(lambda: fill(I, z, LV[-1], bodies['foam'], topmat('foamspot', 0.5, 0.3, 0.25, 0.05), 0.35))
    shot('tall_spot')
if which == 'water':
    stage('water', expo=1.0)
    I, z = tumbler(3.45, 4.0, 9.4, t=0.26, base=0.9)
    ghandle(3.75, 2.3, 7.9) if 'ghandle' in globals() else sweep(
        'gh', [(3.69, 7.9), (5.62, 8.05), (6.25, 6.03), (5.75, 4.17), (3.69, 2.3)], 0.34, 0.28, GLASS, rot=-0.42, ends=(1.5, 1.5)
    )
    M = 8.0
    K = 9
    LV = [1.5 + (M - 1.5) * k / (K - 1) for k in range(K)]
    dump(LV, I, z, [3.74, 9.5])
    shot('water_empty')
    w = lit((0.80, 0.93, 1), 0.03, 0.075, (z + 3, z), keep=0.75, edge=0.55, ec=(0.55, 0.82, 1), part=0.6)
    _, o = news(lambda: fill(I, z, M + 0.9, w))
    shot('water_full')
    rm(o)
    for k in [2, 6, 8] if test else range(K):
        _, o = news(lambda: fill(I, z, LV[k], w))
        shot(f'water_s{k}')
        (rm(o) if k < 8 else 0)
if which == 'bowl':
    stage('bowl', expo=1.0)
    R = 5.6
    h = 6.4
    t = 0.3
    o = spline([(0, 0.1, 1), (2.3, 0.05, 1), (2.6, 0.0), (2.95, 0.22), (4.6, 1.7), (5.45, 3.9), (R, h)], 12)
    i = spline([(0, 0.55), (2.4, 0.62), (4.2, 1.95), (5.12, 4.0), (R - t, h)], 12)
    lathe('bowl', o + [(R - t * 0.25, h + 0.12), (R - t * 0.75, h + 0.12)] + i[::-1], GLASS)
    I = prof([p for p in i if p[0] > 2])
    z = 0.62
    M = 4.9
    LV = [0.85, 1.2] + [1.6 + (M - 1.6) * k / 5 for k in range(6)]  # the floor is steep, so the first ones are closer
    K = len(LV)
    dump(LV, I, z, [R - t, h])
    shot('bowl_empty')
    w = lit((0.80, 0.93, 1), 0.03, 0.075, (z + 3, z), keep=0.75, edge=0.55, ec=(0.55, 0.82, 1), part=0.6)
    _, ob = news(lambda: fill(I, z, M + 0.8, w))
    shot('bowl_full')
    rm(ob)
    _, ob = news(lambda: fill(I, z, LV[2], w))
    shot('bowl_low')
    rm(ob)
    for k in [2, 7] if test else range(K):
        _, ob = news(lambda: fill(I, z, LV[k], w))
        shot(f'bowl_s{k}')
        (rm(ob) if k < 7 else 0)
if which == 'cold':
    from mathutils.bvhtree import BVHTree

    stage('cold', expo=0.95)
    I, z = tumbler(3.75, 3.75, 10.6, t=0.32, base=1.3)
    M = 8.4
    K = 9
    LV = [2.2 + (M - 2.2) * k / (K - 1) for k in range(K)]
    dump(LV, I, z, [3.45, 10.7])
    ps = []
    SXY = (1.15, -1.5)  # a free shaft in the ice, in which the coffee reaches the surface
    for sd in range(400):
        q = [
            (m, s)
            for m, s in cubes(sd, I, z, M + 0.3, 2.35, 12, 3, 0.9)
            if math.hypot(m.translation.x - SXY[0], m.translation.y - SXY[1]) > s * 0.66 + 0.15
        ]
        n = len(q) + 0.5 * sum(m.translation.z > 7 for m, _ in q) - 0.8 * abs(sum(m.translation.x for m, _ in q) / max(1, len(q)) + 0.5)
        if not ps or n > best:
            ps, best = q, n
    print('SHOT cubes', len(ps), best)
    dry, ice = news(lambda: iced(None, I, ps, z, 10.3, cut=False))
    shot('cold_empty')
    T = []
    for o in ice:
        if o.name.startswith('ice') and o.data.materials and o.data.materials[0] == ICE:
            T.append(BVHTree.FromPolygons([o.matrix_world @ v.co for v in o.data.vertices], [p.vertices[:] for p in o.data.polygons]))
    cm = st.CAM
    x0, y0, x1, y1 = cm.box
    C = sc.camera.matrix_world
    cc = C.translation
    f = cm.px * geo.D
    Z = np.zeros((y1 - y0, x1 - x0), 'f4') - 1
    for y in range(y0, y1):
        for x in range(x0, x1):
            d = (
                (C.to_3x3() @ Vector(((x + 0.5 - cm.cx) / f, (160 - y - 0.5) / f, -1 / 1.0))).normalized()
                if 0
                else (C.to_3x3() @ Vector(((x + 0.5 - cm.cx) / cm.px, (160 - y - 0.5) / cm.px, -geo.D))).normalized()
            )
            b = None
            for t in T:
                h = t.ray_cast(cc, d)
                if h[0] is not None and (b is None or h[3] < b[0]):
                    b = (h[3], h[0].z)
            if b:
                Z[y - y0, x - x0] = b[1]
    np.save('r/cold_z.npy', Z)
    LQ = lit((0.80, 0.36, 0.05), 0.80, 0.32, (z, M))  # the liquid of the cold brew on the start page
    l, o = news(lambda: fill(I, z, M + 0.6, LQ, over=0.014))
    for i, (mx, s) in enumerate(ps):
        h = cube(mx, s, LQ, 0.04, i)
        boolean(l, h, 'DIFFERENCE')
        bpy.data.objects.remove(h)
    shot('cold_full')
    rm(o)
    for k in [4, 8] if test else range(K):
        l, o = news(lambda: fill(I, z, LV[k], LQ, over=0.014))
        for q in ice:
            q.hide_render = True
        shot(f'cold_s{k}')
        for q in ice:
            q.hide_render = False
        if k < K - 1:
            rm(o)
refl()
print('DONE')
