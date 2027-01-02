# Heating coil: cold, warm, glowing, and with limescale.
from render.scene.stage import *

test = len(sys.argv) > 1
stage('coil', expo=0.9)
n = 520
turns = 4
R = 3.35
r = 0.46
z0 = 1.75
z1 = 7.9
P_ = []
for i in range(n + 1):
    t = i / n
    a = -pi * 0.5 - 0.55 + 2 * pi * turns * t
    P_.append((R * math.cos(a), R * math.sin(a), z0 + (z1 - z0) * t))


def leg(p, a, dz, up):  # smooth bend from the coil into a straight leg
    return p


def helix(rad, m, nz=0, seg=28, name='coil'):
    path = [Vector(p) for p in P_]
    e0 = path[0]
    d0 = (path[0] - path[1]).normalized()
    e1 = path[-1]
    d1 = (path[-1] - path[-2]).normalized()
    pre = []
    q = e0.copy()
    d = d0.copy()
    dn = Vector((0.10, 0.0, -1)).normalized()
    for i in range(60):
        d = (d * 0.90 + dn * 0.10).normalized()
        q = q + d * 0.06
        pre.append(q.copy())
    post = []
    q = e1.copy()
    d = d1.copy()
    up = Vector((0, 0.05, 1))
    for i in range(140):
        d = (d * 0.94 + up * 0.06).normalized()
        q = q + d * 0.06
        post.append(q.copy())
    pre = [p for p in pre if p.z > 0.0]
    path = pre[::-1] + path + post
    N = len(path)
    v = []
    f = []
    u = None
    for i, p in enumerate(path):
        t = (path[min(i + 1, N - 1)] - path[max(i - 1, 0)]).normalized()
        u = Vector((0, 0, 1)) if u is None else u
        u = (u - t * u.dot(t)).normalized()
        w = t.cross(u)
        for k in range(seg):
            a = 2 * pi * k / seg
            dr = u * math.cos(a) + w * math.sin(a)
            rr = rad
            if nz:
                c_ = p + dr * rad
                g = mnoise.noise(c_ * 0.75 + Vector((3, 1, 7)))
                h = mnoise.noise(c_ * 2.6)
                k3 = mnoise.noise(c_ * 7.0)
                rr = rad * 0.94 + nz * max(0, 0.62 + 0.9 * g + 0.35 * h) * (0.75 + 0.4 * abs(h) * 2 + 0.22 * k3)
            v.append(tuple(p + dr * rr))
    for i in range(N - 1):
        for k in range(seg):
            a = i * seg + k
            b = i * seg + (k + 1) % seg
            f.append((a, b, b + seg, a + seg))
    f.append(tuple(range(seg))[::-1])
    f.append(tuple((N - 1) * seg + k for k in range(seg)))
    return mesh(name, v, f, m)


_q = Vector(P_[0])
_d = (_q - Vector(P_[1])).normalized()
for i in range(60):
    _d = (_d * 0.90 + Vector((0.10, 0, -1)).normalized() * 0.10).normalized()
    _q = _q + _d * 0.06
    if _q.z <= 0:
        break
FX, FY = _q.x, _q.y


def steel(e=None, s=0):
    m = mat('st', (0.66, 0.63, 0.60), 0.20, Metallic=1.0)
    no = node(m, 'ShaderNodeTexNoise', Scale=3.0, Detail=5.0)
    tc = node(m, 'ShaderNodeTexCoord')
    mr = node(m, 'ShaderNodeMapRange')
    mr.inputs['To Min'].default_value = 0.14
    mr.inputs['To Max'].default_value = 0.34
    lk(m, tc.outputs['Object'], no.inputs['Vector'])
    lk(m, no.outputs[0], mr.inputs[0])
    lk(m, mr.outputs[0], P(m).inputs['Roughness'])
    if s:  # glow: strongest in the middle of the coil
        sp = node(m, 'ShaderNodeSeparateXYZ')
        lk(m, tc.outputs['Object'], sp.inputs[0])
        cr = node(m, 'ShaderNodeValToRGB')
        el = cr.color_ramp.elements
        el[0].position = 0.0
        el[0].color = (0, 0, 0, 1)
        el[1].position = 1
        el[1].color = (0, 0, 0, 1)
        for p, q in ((0.10, 0.10), (0.34, 1), (0.60, 1), (0.95, 0.03)):
            x = el.new(p)
            x.color = (q, q, q, 1)
        mz = node(m, 'ShaderNodeMapRange')
        mz.inputs['From Min'].default_value = 0
        mz.inputs['From Max'].default_value = 10.5
        lk(m, sp.outputs['Z'], mz.inputs[0])
        lk(m, mz.outputs[0], cr.inputs[0])
        lw = node(m, 'ShaderNodeLayerWeight', Blend=0.35)
        mu = node(m, 'ShaderNodeMath', operation='MULTIPLY')
        f = node(m, 'ShaderNodeMapRange')
        f.inputs['To Min'].default_value = s
        f.inputs['To Max'].default_value = s * 0.35
        lk(m, lw.outputs['Facing'], f.inputs[0])
        lk(m, cr.outputs[0], mu.inputs[0])
        lk(m, f.outputs[0], mu.inputs[1])
        P(m).inputs['Emission Color'].default_value = (*e, 1)
        lk(m, mu.outputs[0], P(m).inputs['Emission Strength'])
    return m


T = [('cold', None, 0), ('warm', (1, 0.020, 0.0), 0.55), ('hot', (1, 0.075, 0.001), 1.9)]
LI = [o for o in STAGE if o.type == 'LIGHT']
EN = [o.data.energy for o in LI]
lathe('flansch', [(0, 0.30), (0.85, 0.30), (0.95, 0.22), (1.0, 0.05), (1.0, 0)][::-1], STEEL, 48, at=(FX, FY, 0))
for nme, e, s in T:
    for o, en in zip(LI, EN):
        o.data.energy = en * dict(cold=1, warm=0.72, hot=0.42)[nme]
    _, o = news(lambda: helix(r, steel(e, s)))
    shot('coil_' + nme)
    if nme == 'cold' and not test:
        pass
    rm(o)
for o, en in zip(LI, EN):
    o.data.energy = en
_, o = news(lambda: helix(r, steel()))
lime = mat('lime', (0.80, 0.75, 0.66), 0.85, Subsurface_Weight=0.1)
no = node(lime, 'ShaderNodeTexNoise', Scale=2.2, Detail=6.0)
cr = node(lime, 'ShaderNodeValToRGB')
tc = node(lime, 'ShaderNodeTexCoord')
cr.color_ramp.elements[0].color = (0.48, 0.36, 0.24, 1)
cr.color_ramp.elements[0].position = 0.36
cr.color_ramp.elements[1].color = (0.86, 0.82, 0.74, 1)
cr.color_ramp.elements[1].position = 0.56
bu = node(lime, 'ShaderNodeBump', Strength=0.7, Distance=0.12)
n2 = node(lime, 'ShaderNodeTexNoise', Scale=5.0, Detail=8.0)
lk(lime, tc.outputs['Object'], no.inputs['Vector'])
lk(lime, tc.outputs['Object'], n2.inputs['Vector'])
lk(lime, no.outputs[0], cr.inputs[0])
lk(lime, cr.outputs[0], P(lime).inputs['Base Color'])
lk(lime, n2.outputs[0], bu.inputs['Height'])
lk(lime, bu.outputs[0], P(lime).inputs['Normal'])
_, q = news(lambda: helix(r, lime, 0.22, name='lime', seg=40))
shot('coil_lime')
rm(q)
for o in [o for o in sc.objects if o not in STAGE]:
    o.matrix_world = Matrix.Scale(-1, 4, (0, 0, 1)) @ o.matrix_world
for o in STAGE:
    if o.type == 'MESH':
        o.hide_render = True
shot('coil_refl', samples=40)
print('DONE')
