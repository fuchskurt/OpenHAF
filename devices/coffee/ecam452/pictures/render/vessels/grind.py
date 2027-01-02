# Beans drawn in by a turning burr. The loop is exact: each bean moves to the place of the next one, the burr turns by one flute.
from render.scene.stage import *

N = int(os.environ.get('N', '12'))
ks = [int(a) for a in sys.argv[1:]] or range(N)
stage('grind', samples=60, expo=0.95)
for o in STAGE:
    if o.type == 'MESH':
        o.hide_render = True
g = random.Random(4)
# bowl: a steel funnel with a soft rim
RO = 5.75
prof_ = spline([(1.35, -1.6), (1.75, -0.9), (2.6, 0.0), (4.3, 1.0), (5.2, 1.9), (RO, 3.1)], 10)
lathe(
    'bowl',
    prof_ + [(RO + 0.08, 3.25), (RO + 0.30, 3.28), (RO + 0.38, 3.1), (RO + 0.15, 2.0), (RO - 0.5, 1.2)],
    mat('bs', (0.42, 0.41, 0.40), 0.28, Metallic=1.0),
)
lathe('dark', [(0, -1.7), (2.0, -1.7)], BLACK)
zf = prof(prof_)
zs = lambda r: float(np.interp(r, [p[0] for p in prof_], [p[1] for p in prof_]))
# burr: cone with seven curved flutes
F = 7
v = []
f = []
nz, na = 60, 7 * 28


def br(z):
    t = (z + 1.6) / 4.0
    return 1.75 * (1 - t) ** 0.72 + 0.20


for j in range(nz + 1):
    z = -1.6 + 3.7 * j / nz
    t = j / nz
    for i in range(na):
        a = 2 * pi * i / na
        q = (a * F / (2 * pi) + t * 1.15) % 1.0
        saw = (q if q < 0.82 else (1 - q) / 0.18 * 0.82) / 0.82
        rr = br(z) * (1 - 0.30 * saw * (1 - t * 0.6))
        v.append((rr * math.cos(a), rr * math.sin(a), z))
for j in range(nz):
    for i in range(na):
        a = j * na + i
        b = j * na + (i + 1) % na
        f.append((a, b, b + na, a + na))
burr = mesh('burr', v, f, mat('bu', (0.80, 0.78, 0.75), 0.24, Metallic=1.0))
lathe('cap', [(0.52, 2.0), (0.52, 2.3), (0.42, 2.42), (0, 2.46)], CHROME, 48)


# one bean: an ellipsoid, flat below, with the furrow
def beanmesh(seed, mm):
    nu, nv = 56, 36
    v = []
    f = []
    L, Wd, Hh = 0.60, 0.42, 0.27
    for j in range(nv + 1):
        th = pi * j / nv
        for i in range(nu):
            p = 2 * pi * i / nu
            x = L * math.cos(th)
            y = Wd * math.sin(th) * math.cos(p)
            z = Hh * math.sin(th) * math.sin(p)
            if z > 0:
                z *= 0.55
                w = 0.042 + 0.018 * math.sin(x * 3 + seed)
                z -= (
                    0.20 * math.exp(-(((y - 0.05 * math.sin(x * 4.5 + seed)) / w) ** 2)) * max(0, 1 - (x / L) ** 6) * (1 - 0.3 * abs(x / L))
                )
                z += 0.035 * math.exp(-(((abs(y) - 0.11) / 0.07) ** 2))
            else:
                z *= 1.18
            k = 1 + 0.05 * mnoise.noise(Vector((x * 3 + seed * 5, y * 3, z * 3)))
            v.append((x * k, y * k, z * k))
    for j in range(nv):
        for i in range(nu):
            a = j * nu + i
            b = j * nu + (i + 1) % nu
            f.append((a, a + nu, b + nu, b))
    o = mesh('bean', v, f, mm)
    me = o.data
    bpy.data.objects.remove(o)
    return me


ms = []
for col in ((0.062, 0.0235, 0.0095), (0.085, 0.034, 0.0135), (0.046, 0.017, 0.007), (0.105, 0.044, 0.018)):
    m = mat('bm', col, 0.42, Coat_Weight=0.22, Coat_Roughness=0.28)
    no = node(m, 'ShaderNodeTexNoise', Scale=9.0, Detail=4.0)
    tc = node(m, 'ShaderNodeTexCoord')
    b = node(m, 'ShaderNodeBump', Strength=0.35, Distance=0.05)
    lk(m, tc.outputs['Object'], no.inputs['Vector'])
    lk(m, no.outputs[0], b.inputs['Height'])
    lk(m, b.outputs[0], P(m).inputs['Normal'])
    ms.append(m)
ME = [beanmesh(i * 1.7, ms[i % 4]) for i in range(8)]
# lanes: beans follow each other on a spiral towards the burr
LN = 18
SL = 10
sm = lambda x: x * x * (3 - 2 * x)


def rad(s):  # s in slots, 0 outside .. SL at the burr
    return 1.55 + 3.6 * (1 - s / SL) ** 0.88 if s < SL else 1.55


B = []
for l in range(LN):
    for layer in (0, 1):
        B.append((l, layer, g.random(), ((l * 7 + layer * 5) % 18) / 18, g.random(), [g.uniform(-1, 1) for _ in range(6)]))


def place(ph):
    out = []
    P0 = []
    SZ = []
    R0 = []
    KM = []
    for l, layer, a0, b0, c0, w in B:
        for s0 in range(SL):
            s = s0 + ph + (0.5 if layer else 0) + a0 * 0.0
            jit = mnoise.noise(Vector((l * 3.1, layer * 7.7, (s) * 0.9)))  # a function of the place alone keeps the loop exact
            jit2 = mnoise.noise(Vector((l * 5.3 + 9, layer * 3.3, (s) * 0.8 + 4)))
            r = rad(min(s, SL - 0.01)) + 0.22 * jit
            a = 2 * pi * (l + 0.5 * layer) / LN + 0.16 * s + 0.9 * (s / SL) ** 3 + 0.16 * jit2
            k = max(0, (s - 0.5 * layer - SL + 1.6) / 1.6)
            en = sm(min(1, (s0 + ph) / 1.3))
            if layer and r < 1.9:
                pass
            sz = max(0.02, (1 - 0.97 * min(1, k) ** 2.2) * en)
            z = zs(r) + 0.26 + (0.46 if layer else 0) * min(1, max(0, (r - 1.0) / 1.2)) - 0.9 * min(1, k) ** 2 - 0.7 * (1 - en)
            P0.append((r * math.cos(a), r * math.sin(a), z))
            SZ.append(sz)
            R0.append(
                (
                    a + 2 * pi * c0 + 1.1 * jit2 + 0.5 * s * w[0],
                    0.45 * w[1] + 0.8 * jit + (pi if b0 > 0.55 else 0),
                    0.3 * w[2] + 0.5 * jit2,
                    a,
                )
            )
            KM.append((l * 3 + layer * 5 + (l // 3)) % 8)
    # beans push each other apart, all at the same time, so that the order has no effect
    q = np.array(P0)
    sz = np.array(SZ)
    rs = np.array([math.hypot(*p[:2]) for p in prof_])
    zz = np.array([p[1] for p in prof_])
    for it in range(40):
        d = q[:, None] - q[None]
        d[..., 2] *= 1.45
        n_ = np.sqrt((d**2).sum(-1)) + 1e-9
        need = 0.90 * (sz[:, None] + sz[None]) / 2
        ov = np.clip(need - n_, 0, 0.4)
        np.fill_diagonal(ov, 0)
        d /= n_[..., None]
        mv = (d * ov[..., None]).sum(1) * 0.22
        q = q + mv
        rr = np.hypot(q[:, 0], q[:, 1])
        lim = np.minimum(rr, 5.15)
        q[:, 0] *= lim / rr
        q[:, 1] *= lim / rr
        fl = np.interp(lim, rs, zz) + 0.27 * sz
        low = sz > 0.95
        q[:, 2] = np.where(low, np.maximum(q[:, 2] - 0.012, fl), q[:, 2])
    for p, z_, (ra, rb, rc, a), km in zip(q, SZ, R0, KM):
        a = math.atan2(p[1], p[0])
        rot = Matrix.Rotation(ra, 4, 'Z') @ Matrix.Rotation(rb, 4, 'X') @ Matrix.Rotation(rc, 4, 'Y')
        slope = Matrix.Rotation(-0.5, 4, Vector((-math.sin(a), math.cos(a), 0)))
        out.append((Matrix.Translation(Vector(p)) @ slope @ rot @ Matrix.Scale(z_ * 0.97, 4), ME[km]))
    return out


# tumbling terms with s*w[0] and the choice of mesh do not depend on the slot, so phase 1 is phase 0 moved by one slot
pool = []
for k in ks:
    ph = k / N
    burr.rotation_euler = (0, 0, -2 * pi / F * ph * 1)
    L = place(ph)
    while len(pool) < len(L):
        o = bpy.data.objects.new('b', ME[0])
        link(o)
        pool.append(o)
    for o, (mx, me) in zip(pool, L):
        o.data = me
        o.matrix_world = mx
    shot(f'grind_{k}')
print('DONE')
