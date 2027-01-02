# Studio, camera, vessels, liquids. Unit 1 = 1 cm.
import bpy, bmesh, math, random, os
import numpy as np
from mathutils import Vector, Matrix, noise as mnoise
from render.common import folders

pi = math.pi
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.render.engine = 'CYCLES'
c = sc.cycles
c.use_denoising = True
c.max_bounces = 18
c.transmission_bounces = 16
c.transparent_max_bounces = 16
c.glossy_bounces = 6
c.diffuse_bounces = 4
c.caustics_refractive = False
c.caustics_reflective = False
c.sample_clamp_indirect = 6
c.film_transparent_glass = True
c.film_transparent_roughness = 0.05
sc.render.film_transparent = True
link = sc.collection.objects.link


def P(m):
    return m.node_tree.nodes['Principled BSDF']


def mat(n, col, rough=0.5, **k):
    m = bpy.data.materials.new(n)
    m.use_nodes = True
    b = P(m)
    b.inputs['Base Color'].default_value = (*col, 1)
    b.inputs['Roughness'].default_value = rough
    for a, v in k.items():
        b.inputs[a.replace('_', ' ')].default_value = v
    return m


def node(m, t, **k):
    n = m.node_tree.nodes.new(t)
    for a, v in k.items():
        if hasattr(n, a):
            setattr(n, a, v)
        else:
            n.inputs[a].default_value = v
    return n


def lk(m, a, b):
    m.node_tree.links.new(a, b)


def shadowless(m, keep=0.0):
    lp = node(m, 'ShaderNodeLightPath')
    tr = node(m, 'ShaderNodeBsdfTransparent')
    mx = node(m, 'ShaderNodeMixShader')
    ma = node(m, 'ShaderNodeMath', operation='MAXIMUM')
    sh = node(m, 'ShaderNodeMath', operation='MULTIPLY')
    sh.inputs[1].default_value = 1 - keep
    lk(m, lp.outputs['Is Shadow Ray'], ma.inputs[0])
    lk(m, lp.outputs['Is Diffuse Ray'], ma.inputs[1])
    lk(m, ma.outputs[0], sh.inputs[0])
    lk(m, sh.outputs[0], mx.inputs[0])
    lk(m, P(m).outputs[0], mx.inputs[1])
    lk(m, tr.outputs[0], mx.inputs[2])
    lk(m, mx.outputs[0], m.node_tree.nodes['Material Output'].inputs[0])
    return m


def glassmat(n='glass', col=(1, 1, 1), rough=0, ior=1.45, keep=0.12):
    return shadowless(mat(n, col, rough, Transmission_Weight=1.0, IOR=ior), keep)


GLASS = glassmat()
PORC = mat('porcelain', (0.90, 0.885, 0.86), 0.16, Coat_Weight=0.5, Coat_Roughness=0.03, Subsurface_Weight=0.08, Subsurface_Scale=0.3)


def stone(n, col, rough=0.38):
    m = mat(n, col, rough, Coat_Weight=0.25, Coat_Roughness=0.15)
    no = node(m, 'ShaderNodeTexNoise', Scale=9.0, Detail=5.0)
    bu = node(m, 'ShaderNodeBump', Strength=0.05, Distance=0.1)
    tc = node(m, 'ShaderNodeTexCoord')
    lk(m, tc.outputs['Object'], no.inputs['Vector'])
    lk(m, no.outputs[0], bu.inputs['Height'])
    lk(m, bu.outputs[0], P(m).inputs['Normal'])
    return m


LBLUE = stone('blue', (0.36, 0.52, 0.60))
SAND = stone('sand', (0.74, 0.55, 0.38))
ROSE = stone('rose', (0.80, 0.50, 0.42))
STEEL = mat('steel', (0.62, 0.60, 0.58), 0.26, Metallic=1.0, Anisotropic=0.6)
CHROME = mat('chrome', (0.8, 0.78, 0.76), 0.08, Metallic=1.0)
BLACK = mat('black', (0.022, 0.021, 0.021), 0.33)
WOOD = mat('wood', (0.30, 0.15, 0.07), 0.5)


def mesh(n, v, f, m, smooth=True):
    me = bpy.data.meshes.new(n)
    me.from_pydata(v, [], f)
    me.update()
    o = bpy.data.objects.new(n, me)
    link(o)
    if m:
        me.materials.append(m)
    if smooth:
        for p in me.polygons:
            p.use_smooth = True
    return o


def lathe(n, pts, m, seg=128, at=(0, 0, 0), split=None, m2=None, uvr=None):
    "Solid of revolution; faces from ring `split` on take m2 with a planar UV of radius uvr."
    v = []
    f = []
    cl = lambda r: r < 1e-3
    ring = []
    for r, z in pts:
        if cl(r):
            ring.append([len(v)])
            v.append((0, 0, z))
        else:
            ring.append(list(range(len(v), len(v) + seg)))
            for i in range(seg):
                a = 2 * pi * i / seg
                v.append((r * math.cos(a), r * math.sin(a), z))
    idx = []
    for j in range(len(pts) - 1):
        A, B = ring[j], ring[j + 1]
        for i in range(seg):
            k = (i + 1) % seg
            if len(A) == 1 and len(B) == 1:
                continue
            f.append((A[0], B[k], B[i]) if len(A) == 1 else (A[i], A[k], B[0]) if len(B) == 1 else (A[i], A[k], B[k], B[i]))
            idx.append(j)
    o = mesh(n, v, f, m)
    o.location = at
    if m2:
        o.data.materials.append(m2)
        for p, j in zip(o.data.polygons, idx):
            p.material_index = int(j >= split)
        uv = o.data.uv_layers.new(name='uv')
        for l in o.data.loops:
            x, y, _ = o.data.vertices[l.vertex_index].co
            uv.data[l.index].uv = (0.5 + 0.5 * x / uvr, 0.5 + 0.5 * y / uvr)
    return o


def spline(p, n=10):
    "Catmull-Rom through points; a point (r,z,1) is a corner."
    o = []
    q = [tuple(x[:2]) for x in p]
    co = [len(x) > 2 for x in p]
    for i in range(len(q) - 1):
        p1, p2 = q[i], q[i + 1]
        p0 = q[i - 1] if i > 0 and not co[i] else p1
        p3 = q[i + 2] if i + 2 < len(q) and not co[i + 1] else p2
        for k in range(n):
            t = k / n
            o.append(
                tuple(
                    0.5 * (2 * b + (c_ - a) * t + (2 * a - 5 * b + 4 * c_ - d) * t * t + (-a + 3 * b - 3 * c_ + d) * t**3)
                    for a, b, c_, d in zip(p0, p1, p2, p3)
                )
            )
    o.append(q[-1])
    return o


def prof(p):
    "Radius at a height of a profile [(r,z)..] rising in z."
    p = sorted(p, key=lambda a: a[1])
    zs = [a[1] for a in p]
    rs = [a[0] for a in p]
    return lambda z: float(np.interp(z, zs, rs))


def sweep(n, path, w, t, m, at=(0, 0, 0), rot=0, seg=20, ends=(1.25, 1.25)):
    "Handle: an ellipse of half width w and half thickness t along a path in the x-z plane."
    pa = spline(path, 12)
    N = len(pa)
    v = []
    f = []
    for i, (x, z) in enumerate(pa):
        a = pa[max(i - 1, 0)]
        b = pa[min(i + 1, N - 1)]
        d = math.hypot(b[0] - a[0], b[1] - a[1]) or 1
        nx, nz = (b[1] - a[1]) / d, -(b[0] - a[0]) / d
        u = i / (N - 1)
        s = 1 + (ends[0] - 1) * max(0, 1 - u * 5) ** 2 + (ends[1] - 1) * max(0, 1 - (1 - u) * 5) ** 2
        for k in range(seg):
            q = 2 * pi * k / seg
            c_, s_ = math.cos(q), math.sin(q)
            c_ = math.copysign(abs(c_) ** 0.8, c_)
            s_ = math.copysign(abs(s_) ** 0.8, s_)
            v.append((x + nx * t * s * c_, w * s * s_, z + nz * t * s * c_))
    for i in range(N - 1):
        for k in range(seg):
            f.append((i * seg + k, i * seg + (k + 1) % seg, (i + 1) * seg + (k + 1) % seg, (i + 1) * seg + k))
    f.append(tuple(range(seg))[::-1])
    f.append(tuple((N - 1) * seg + k for k in range(seg)))
    o = mesh(n, v, f, m)
    o.location = at
    o.rotation_euler = (0, 0, rot)
    bm = bmesh.new()
    bm.from_mesh(o.data)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(o.data)
    bm.free()
    return o


def boolean(o, b, op):
    md = o.modifiers.new('b', 'BOOLEAN')
    md.operation = op
    md.object = b
    md.solver = 'EXACT'
    bpy.context.view_layer.update()
    dg = bpy.context.evaluated_depsgraph_get()
    me = bpy.data.meshes.new_from_object(o.evaluated_get(dg))
    o.modifiers.clear()
    o.data = me
    return o


# --- liquids
def image(n):
    i = bpy.data.images.load(f'{folders.WORK}/tex/{n}.png')
    return i


def topmat(tex, rough=0.28, bump=0.12, sss=0.12, coat=0.25, scale=22.0):
    m = mat('top_' + tex, (1, 1, 1), rough, Subsurface_Weight=sss, Subsurface_Scale=0.25, Coat_Weight=coat, Coat_Roughness=0.12)
    P(m).inputs['Subsurface Radius'].default_value = (1, 0.6, 0.35)
    if tex.startswith('crema'):
        P(m).inputs['Specular IOR Level'].default_value = 0.28
        P(m).inputs['Coat Weight'].default_value = 0.06
        P(m).inputs['Subsurface Weight'].default_value = 0.04
    if tex == 'black':
        P(m).inputs['Specular IOR Level'].default_value = 0.13
        P(m).inputs['Coat Weight'].default_value = 0  # a dark drink, not a mirror of the cup
    t = node(m, 'ShaderNodeTexImage')
    t.image = image(tex)
    u = node(m, 'ShaderNodeUVMap')
    u.uv_map = 'uv'
    lk(m, u.outputs[0], t.inputs[0])
    lk(m, t.outputs[0], P(m).inputs['Base Color'])
    if bump:
        v = node(m, 'ShaderNodeTexVoronoi', Scale=scale)
        g = node(m, 'ShaderNodeTexCoord')
        b = node(m, 'ShaderNodeBump', Strength=bump, Distance=0.05)
        lk(m, g.outputs['Object'], v.inputs['Vector'])
        lk(m, v.outputs[0], b.inputs['Height'])
        lk(m, b.outputs[0], P(m).inputs['Normal'])
    return m


DARK = (0.016, 0.0048, 0.0014)


def sidemat(stops, z0, z1, wave=0.05, scale=0.55, rough=0.30, sss=0.2, glow=0, bub=None, streak=1.0, rim=0.0, ice=0.0):
    "Colours over the height seen through the glass: stops [(0..1,colour)], wavy by noise."
    m = mat('side', (1, 1, 1), rough, Subsurface_Weight=sss, Subsurface_Scale=0.35)
    P(m).inputs['Subsurface Radius'].default_value = (1, 0.55, 0.3)
    g = node(m, 'ShaderNodeTexCoord')
    s = node(m, 'ShaderNodeSeparateXYZ')
    mp = node(m, 'ShaderNodeMapping')
    mp.inputs['Scale'].default_value = (1, 1, streak)
    no = node(m, 'ShaderNodeTexNoise', Scale=scale, Detail=4.0, Distortion=0.6)
    a = node(m, 'ShaderNodeMath', operation='MULTIPLY_ADD')
    a.inputs[1].default_value = wave * 2
    r = node(m, 'ShaderNodeMapRange')
    r.inputs['From Min'].default_value = z0
    r.inputs['From Max'].default_value = z1
    ce = node(m, 'ShaderNodeMath', operation='SUBTRACT')
    ce.inputs[1].default_value = 0.5
    cr = node(m, 'ShaderNodeValToRGB')
    e = cr.color_ramp.elements
    lk(m, g.outputs['Object'], s.inputs[0])
    lk(m, g.outputs['Object'], mp.inputs[0])
    lk(m, mp.outputs[0], no.inputs['Vector'])
    lk(m, no.outputs[0], ce.inputs[0])
    lk(m, ce.outputs[0], a.inputs[0])
    lk(m, s.outputs['Z'], r.inputs[0])
    lk(m, r.outputs[0], a.inputs[2])
    lk(m, a.outputs[0], cr.inputs[0])
    e[0].position, e[0].color = stops[0][0], (*stops[0][1], 1)
    e[1].position, e[1].color = stops[-1][0], (*stops[-1][1], 1)
    for p, col in stops[1:-1]:
        x = e.new(p)
        x.color = (*col, 1)
    out = cr.outputs[0]
    if bub:  # fine bubbles of the foam at the glass, from the height bub on
        v = node(m, 'ShaderNodeTexVoronoi', Scale=7.0)
        q = node(m, 'ShaderNodeMapRange')
        q.inputs['From Min'].default_value = 0.10
        q.inputs['From Max'].default_value = 0.30
        q.inputs['To Min'].default_value = 0.80
        q.inputs['To Max'].default_value = 1
        mu = node(m, 'ShaderNodeMix')
        mu.data_type = 'RGBA'
        mu.blend_type = 'MULTIPLY'
        st = node(m, 'ShaderNodeMapRange')
        st.inputs['From Min'].default_value = bub
        st.inputs['From Max'].default_value = bub + 0.3
        lk(m, g.outputs['Object'], v.inputs['Vector'])
        lk(m, v.outputs[0], q.inputs[0])
        lk(m, s.outputs['Z'], st.inputs[0])
        lk(m, st.outputs[0], mu.inputs['Factor'])
        lk(m, out, mu.inputs['A'])
        lk(m, q.outputs[0], mu.inputs['B'])
        out = mu.outputs['Result']
    if ice:  # cubes that come near to the glass: soft, lighter and a little cooler
        at = node(m, 'ShaderNodeAttribute')
        at.attribute_name = 'ice'
        mu = node(m, 'ShaderNodeMath', operation='MULTIPLY')
        mu.inputs[1].default_value = ice
        mx = node(m, 'ShaderNodeMix')
        mx.data_type = 'RGBA'
        hi = node(m, 'ShaderNodeMix')
        hi.data_type = 'RGBA'
        hi.inputs['Factor'].default_value = 0.55
        hi.inputs['B'].default_value = (0.92, 0.80, 0.64, 1)
        lk(m, at.outputs['Fac'], mu.inputs[0])
        lk(m, mu.outputs[0], mx.inputs['Factor'])
        lk(m, out, hi.inputs['A'])
        lk(m, out, mx.inputs['A'])
        lk(m, hi.outputs['Result'], mx.inputs['B'])
        out = mx.outputs['Result']
    lk(m, out, P(m).inputs['Base Color'])
    if rim:  # thin at the side, so the light from behind comes through red-brown
        lw = node(m, 'ShaderNodeLayerWeight', Blend=0.5)
        pw = node(m, 'ShaderNodeMath', operation='POWER')
        pw.inputs[1].default_value = 3.2
        ml = node(m, 'ShaderNodeMath', operation='MULTIPLY')
        ml.inputs[1].default_value = rim
        lk(m, lw.outputs['Facing'], pw.inputs[0])
        lk(m, pw.outputs[0], ml.inputs[0])
        lk(m, ml.outputs[0], P(m).inputs['Emission Strength'])
        P(m).inputs['Emission Color'].default_value = (0.75, 0.20, 0.035, 1)
    if glow:
        lk(m, out, P(m).inputs['Emission Color'])
        P(m).inputs['Emission Strength'].default_value = glow
    return m


def clearliq(col, dens, ior=1.33):
    m = glassmat('liquid', ior=ior, keep=0.75)
    v = node(m, 'ShaderNodeVolumeAbsorption', Density=dens)
    v.inputs['Color'].default_value = (*col, 1)
    lk(m, v.outputs[0], m.node_tree.nodes['Material Output'].inputs['Volume'])
    return m


def lit(col, dens, glow, gz=(0, 1), ior=1.33, keep=0.6, edge=0.35, ec=(1, 0.93, 0.82), part=1.0):
    "Clear liquid that glows from behind: its far wall shines for rays that passed the liquid."
    m = clearliq(col, dens, ior)
    nt = m.node_tree
    out = nt.nodes['Material Output']
    old = out.inputs['Surface'].links[0].from_socket
    g = node(m, 'ShaderNodeNewGeometry')
    at = node(m, 'ShaderNodeAttribute')
    at.attribute_name = 'wall'
    lp = node(m, 'ShaderNodeLightPath')
    sx = node(m, 'ShaderNodeSeparateXYZ')
    tc = node(m, 'ShaderNodeTexCoord')
    sz = node(m, 'ShaderNodeSeparateXYZ')
    lk(m, g.outputs['True Normal'], sx.inputs[0])
    lk(m, tc.outputs['Object'], sz.inputs[0])

    def M(op, a, b=None):
        n = node(m, 'ShaderNodeMath', operation=op)
        for i, v in enumerate((a, b)):
            if v is None:
                continue
            if isinstance(v, (int, float)):
                n.inputs[i].default_value = v
            else:
                lk(m, v, n.inputs[i])
        return n.outputs[0]

    ray = M('MAXIMUM', lp.outputs['Is Transmission Ray'], lp.outputs['Is Camera Ray'])
    f = M('MULTIPLY', M('MULTIPLY', g.outputs['Backfacing'], ray), M('MULTIPLY', M('GREATER_THAN', at.outputs['Fac'], 0.5), part))
    mr = node(m, 'ShaderNodeMapRange')
    mr.interpolation_type = 'SMOOTHSTEP'
    mr.inputs['From Min'].default_value = gz[0]
    mr.inputs['From Max'].default_value = gz[1]
    mr.inputs['To Min'].default_value = 1.25
    mr.inputs['To Max'].default_value = 0.7
    lk(m, sz.outputs['Z'], mr.inputs[0])
    ny = M('ABSOLUTE', sx.outputs['Y'])
    e = node(m, 'ShaderNodeEmission')
    e.inputs[0].default_value = (*ec, 1)
    lk(m, M('MULTIPLY', M('MULTIPLY', mr.outputs[0], glow), M('ADD', edge, M('MULTIPLY', ny, 1 - edge))), e.inputs[1])
    mx = node(m, 'ShaderNodeMixShader')
    lk(m, f, mx.inputs[0])
    lk(m, old, mx.inputs[1])
    lk(m, e.outputs[0], mx.inputs[2])
    lk(m, mx.outputs[0], out.inputs['Surface'])
    return m


def fill(inner, z0, z1, side, top=None, dome=0.0, over=0.02, at=(0, 0, 0), n=80, flat=0.72, meniscus=0.06):
    "Liquid in a vessel whose inner radius is inner(z), from z0 to z1, its top domed."
    R = lambda z: inner(z) + over
    pts = [(0, z0 - over), (R(z0) * 0.5, z0 - over), (R(z0) * 0.97, z0 - over)] + [
        (R(z0 + (z1 - z0) * i / n), z0 + (z1 - z0) * i / n) for i in range(n)
    ]
    s = len(pts)
    r = R(z1)
    pts += [(r, z1 + meniscus), (r * 0.965, z1 + meniscus * 0.25)]
    s = len(pts) - 2
    for i in range(1, 15):
        q = 0.965 * (1 - i / 15)
        pts.append((r * q, z1 + dome * max(0, 1 - (q / 0.965) ** 2.6)))
    pts.append((0, z1 + dome))
    o = lathe('liquid', pts, side, at=at, split=s, m2=top or side, uvr=r)
    w = o.data.attributes.new('wall', 'FLOAT', 'FACE')
    for p in o.data.polygons:
        w.data[p.index].value = float(p.material_index == 0)
    return o


def cubes(seed, R, z0, z1, size=2.5, n=8, topn=2, rise=0.9, zt=None):
    "Places of ice cubes: [(matrix,size)], the last topn rise above the liquid."
    g = random.Random(seed)
    out = []
    tries = 0
    while len(out) < n and tries < 6000:
        tries += 1
        top = len(out) < topn
        s = size * g.uniform(0.88, 1.08)
        rmax = max(0, R(z1) - s * 0.52)
        a = g.uniform(0, 2 * pi)
        r = rmax * math.sqrt(g.random())
        if not top:
            r = rmax * g.uniform(0.85, 1.12)
            a = -pi / 2 + g.uniform(-1.9, 1.9)
        else:
            a = -pi / 2 + (len(out) - (topn - 1) / 2) * 2 * pi / max(topn, 1) * g.uniform(0.9, 1.1) + 0.5
            r = rmax * 0.92
        z = z1 + rise * s * g.uniform(0.05, 0.22) if top else g.uniform(z0 + s * 0.55, z1 - s * 0.85)
        p = Vector((r * math.cos(a), r * math.sin(a), z))
        if all((p - q.translation).length > (s + t) * 0.5 * 1.06 for q, t in out):
            k = 0.42 if top else 0.30
            e = (
                Matrix.Rotation(g.uniform(0, pi) if top else a + g.uniform(-0.25, 0.25), 4, 'Z')
                @ Matrix.Rotation(g.uniform(-k * 1.6, k * 1.6), 4, 'X')
                @ Matrix.Rotation(g.uniform(-k, k), 4, 'Y')
            )
            out.append((Matrix.Translation(p) @ e, s))
    return out


ICE = glassmat('ice', (0.97, 0.985, 1), 0.03, 1.31, 0.2)
_n = node(ICE, 'ShaderNodeTexNoise', Scale=1.1, Detail=3.0)
_b = node(ICE, 'ShaderNodeBump', Strength=0.35, Distance=0.25)
_t = node(ICE, 'ShaderNodeTexCoord')
lk(ICE, _t.outputs['Object'], _n.inputs['Vector'])
lk(ICE, _n.outputs[0], _b.inputs['Height'])
lk(ICE, _b.outputs[0], P(ICE).inputs['Normal'])
CORE = mat('core', (0.95, 0.97, 1), 0.6, Alpha=0.30, Emission_Strength=0.22)
P(CORE).inputs['Emission Color'].default_value = (0.9, 0.93, 1, 1)
ICEM = glassmat('icem', (0.97, 0.985, 1), 0.05, 1.31, 0.1)  # frosted, for drinks with milk
_o = ICEM.node_tree.nodes['Material Output']
_s = _o.inputs['Surface'].links[0].from_socket
_d = mat('x', (1, 1, 1))
_e = node(ICEM, 'ShaderNodeBsdfDiffuse')
_e.inputs[0].default_value = (0.80, 0.70, 0.58, 1)
_g = node(ICEM, 'ShaderNodeEmission')
_g.inputs[0].default_value = (0.80, 0.68, 0.55, 1)
_g.inputs[1].default_value = 0.15
_a = node(ICEM, 'ShaderNodeAddShader')
_x = node(ICEM, 'ShaderNodeMixShader')
_x.inputs[0].default_value = 0.20
lk(ICEM, _e.outputs[0], _a.inputs[0])
lk(ICEM, _g.outputs[0], _a.inputs[1])
lk(ICEM, _s, _x.inputs[1])
lk(ICEM, _a.outputs[0], _x.inputs[2])
lk(ICEM, _x.outputs[0], _o.inputs['Surface'])


def cube(mx, s, m, grow=0, seed=0, bevel=0.16):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=s + grow)
    bmesh.ops.bevel(bm, geom=bm.edges[:] + bm.verts[:], offset=s * bevel, segments=4, profile=0.6, affect='EDGES')
    me = bpy.data.meshes.new('ice')
    bm.to_mesh(me)
    bm.free()
    o = bpy.data.objects.new('ice', me)
    me.materials.append(m)
    link(o)
    md = o.modifiers.new('s', 'SUBSURF')
    md.levels = md.render_levels = 1
    bpy.context.view_layer.update()
    dg = bpy.context.evaluated_depsgraph_get()
    me = bpy.data.meshes.new_from_object(o.evaluated_get(dg))
    o.modifiers.clear()
    o.data = me
    for v in me.vertices:
        v.co += (v.co.normalized()) * (s * 0.05 * mnoise.noise(v.co * (1.3 / s * 2) + Vector((seed * 7.1, seed, 0))))
    for p in me.polygons:
        p.use_smooth = True
    o.matrix_world = mx
    return o


def softice(o, inner, ps, z0, soft=0.55):
    "Attribute 0..1 of the liquid where a cube is near to the glass: a blurred, rounded square on the wall."
    at = o.data.attributes.new('ice', 'FLOAT', 'POINT')
    V = np.array([v.co[:] for v in o.data.vertices])
    a = np.arctan2(V[:, 1], V[:, 0])
    r = np.hypot(V[:, 0], V[:, 1])
    F = np.zeros(len(V))
    g = random.Random(len(ps) * 7 + 3)
    for mx, s in ps:
        p = mx.translation
        b = math.atan2(p.y, p.x)
        d = (a - b + pi) % (2 * pi) - pi
        u = d * r
        w = V[:, 2] - p.z
        t = g.uniform(-0.5, 0.5)
        U = u * math.cos(t) + w * math.sin(t)
        W = -u * math.sin(t) + w * math.cos(t)
        h = s * 0.36
        q = (np.abs(U / h) ** 3.2 + np.abs(W / h) ** 3.2) ** (1 / 3.2)
        f = np.clip((1 + soft - q) / (2 * soft), 0, 1)
        F = np.maximum(F, f * f * (3 - 2 * f) * g.uniform(0.55, 1.0) * (r > inner(p.z) * 0.9))
    at.data.foreach_set('value', F.astype('f4'))


def iced(liquid, inner, ps, z0, ztop, milk=False, cut=True):
    "Puts ice into a liquid: holes in the liquid, cubes cut by the inside of the glass."
    if milk:  # opaque: only what stands out of the surface is clear ice
        top = milk if isinstance(milk, int) and milk is not True else 0
        softice(liquid, inner, ps[top:], z0)
        ps = ps[:top]
        cut = False
    for i, (mx, s) in enumerate(ps):
        o = cube(mx, s, ICE, 0, i)
        cy = lathe(
            'cut',
            [(0, z0)] + [(inner(z0 + (ztop - z0) * k / 20) - 0.015, z0 + (ztop - z0) * k / 20) for k in range(21)] + [(0, ztop)],
            None,
            64,
        )
        o.data.transform(o.matrix_world)
        o.matrix_world = Matrix()
        boolean(o, cy, 'INTERSECT')
        bpy.data.objects.remove(cy)
        for p in o.data.polygons:
            p.use_smooth = True
        if cut:
            h = cube(mx, s, liquid.data.materials[0], 0.04, i)
            boolean(liquid, h, 'DIFFERENCE')
            bpy.data.objects.remove(h)
        cube(mx @ Matrix.Scale(0.42, 4), s, CORE, 0, i + 50, 0.3)


# --- vessels: each returns (inner radius function, floor height)
def tumbler(r0, r1, h, t=0.22, base=0.7, m=None, curve=0, at=(0, 0, 0), facets=0):
    R = lambda z: r0 + (r1 - r0) * (z / h) + curve * math.sin(pi * min(1, z / h))
    out = [(R(h * i / 30), h * i / 30) for i in range(1, 31)]
    inn = [(R(z) - t, z) for z in [h - (h - base - 0.35) * i / 30 for i in range(31)]]
    b = 0.22
    pts = (
        [(0, 0.10), (R(0) * 0.72, 0.08), (R(0) - b, 0)]
        + [(R(0) - b + b * math.sin(a), b - b * math.cos(a)) for a in (0.5, 1.0, 1.4)]
        + [p for p in out if p[1] > b * 1.1]
        + [(R(h) - t * 0.25, h + t * 0.42), (R(h) - t * 0.75, h + t * 0.42)]
        + inn
        + [(R(base) - t - 0.18, base + 0.10), (R(base) - t - 0.55, base), (0, base - 0.05)]
    )
    o = lathe('glass', pts, m or GLASS, at=at)
    if facets:
        for v in o.data.vertices:
            x, y, z = v.co
            r = math.hypot(x, y)
            if r > R(0) * 0.6 and r > R(min(max(z, 0), h)) - t * 0.5 and z < h * 0.72:
                a = math.atan2(y, x)
                k = pi / facets
                q = ((a + k) % (2 * k)) - k
                w = min(1, max(0, (h * 0.72 - z) / 0.5))
                rr = r * (1 - w * (1 - math.cos(k) / math.cos(q)))
                v.co.x *= rr / r
                v.co.y *= rr / r
        o.data.update()
    return (lambda z: R(z) - t), base


def doublewall(r, h, at=(0, 0, 0), t=0.16, gap=0.62):
    "Two walls of glass with air between."
    o = spline(
        [
            (0, 0.16, 1),
            (r * 0.55, 0.10),
            (r * 0.66, 0),
            (r * 0.80, 0.16),
            (r * 0.98, h * 0.33),
            (r * 0.97, h * 0.62),
            (r * 0.93, h * 0.9),
            (r * 0.935, h),
        ],
        10,
    )
    iz = 0.95
    i = spline(
        [
            (0, iz),
            (r * 0.42, iz + 0.06),
            (r * 0.74, iz + 0.9),
            (r * 0.83, h * 0.48),
            (r * 0.84, h * 0.72),
            (r * 0.885, h * 0.93),
            (r * 0.895, h),
        ],
        10,
    )
    lathe('outer', o + [(r * 0.917, h + 0.07)] + i[::-1], GLASS, at=at)
    a = [(x - t * 1.0, z) if k > 12 else (x * 0.96, z + t) for k, (x, z) in enumerate(o) if z < h * 0.9]
    a = [(0, 0.16 + t)] + [p for p in a if p[0] > 0.2]
    b = [(x + t, max(z - t * 0.9, 0)) for x, z in i if z < h * 0.88 and x > 0.2]
    cav = a + [(r * 0.90, h * 0.91)] + b[::-1] + [(0, iz - t)]
    lathe('cavity', cav[::-1], GLASS, at=at)
    return prof([p for p in i if p[0] > 0.2]), iz


def porcelain(r, h, foot, m=PORC, inside=None, t=0.34, belly=0.62, at=(0, 0, 0), hd=True, rot=-0.45, hs=1.0, low=0.25):
    "Cup with a foot ring; the radius at half height is r*belly."
    o = spline(
        [
            (0, 0.25, 1),
            (foot * 0.8, 0.22, 1),
            (foot * 0.88, 0),
            (foot * 1.02, 0.02),
            (foot * 1.06, 0.32),
            (r * belly + foot * 0.25, h * 0.24),
            (r * 0.93, h * 0.60),
            (r, h),
        ],
        10,
    )
    i = spline(
        [
            (0, 0.62),
            (foot * 0.9, 0.70),
            (r * belly + foot * 0.25 - t * 1.3, h * 0.24 + t * 0.9),
            (r * 0.93 - t, h * 0.60),
            (r - t * 0.62, h),
        ],
        10,
    )
    s = len(o) + 1
    lathe('cup', o + [(r - t * 0.12, h + 0.10), (r - t * 0.48, h + 0.10)] + i[::-1], m, at=at, split=s, m2=inside or m, uvr=r)
    Ro = prof([p for p in o if p[1] > 0.3])
    if hd:
        za, zb = h * 0.84, h * low
        w = h * 0.36 * hs
        sweep(
            'handle',
            [
                (Ro(za) - 0.12, za),
                (Ro(za) + w * 0.55, za + 0.18 * hs),
                (Ro(za) + w * 1.02, za - h * 0.16),
                (Ro(za) + w * 0.72, (za + zb) / 2 - h * 0.06),
                (Ro(zb) - 0.10, zb),
            ],
            0.42 * hs,
            0.20 * hs,
            m,
            at,
            rot,
        )
    return prof([p for p in i if p[0] > foot * 0.8]), 0.66


def saucer(r, m=PORC, at=(0, 0, 0), foot=3.0):
    o = spline([(0, 0.25, 1), (r * 0.50, 0.2, 1), (r * 0.53, 0), (r * 0.58, 0.05), (r * 0.80, 0.42), (r, 1.02)], 10)
    i = spline([(0, 0.48), (r * 0.42, 0.48), (r * 0.47, 0.60), (r * 0.52, 0.56), (r * 0.80, 0.72), (r - 0.03, 1.20)], 10)
    lathe('saucer', o + [(r + 0.03, 1.12)] + i[::-1], m, at=at)
    return 0.5


def strip(loc, look, sx, sy, power, col, glossy=True):
    d = bpy.data.lights.new('a', 'AREA')
    d.shape = 'RECTANGLE'
    d.size = sx
    d.size_y = sy
    d.energy = power
    d.color = col
    o = bpy.data.objects.new('a', d)
    o.location = loc
    o.rotation_euler = (Vector(look) - Vector(loc)).to_track_quat('-Z', 'Y').to_euler()
    link(o)
    return o


def studio(w, h, samples):
    "The same light and camera for all pictures. Frame: 12.6 cm wide at the vessel."
    strip((-30, -9, 24), (0, 0, 5), 13, 20, 19000, (1, 0.90, 0.78))
    strip((27, 9, 13), (0, 0, 6), 6, 30, 13000, (1, 0.66, 0.38))
    strip((-25, 17, 12), (0, 0, 6), 4, 28, 6500, (0.80, 0.88, 1))
    strip((2, 24, 34), (0, 0, 4), 24, 10, 9000, (1, 0.93, 0.84))
    strip((10, -44, 20), (0, 0, 6), 10, 16, 2300, (1, 0.93, 0.86))
    if RIM:
        strip((-19, 27, 8), (0, 0, 6), 5, 26, 6500 * RIM, (1, 0.86, 0.70))
        strip((19, 27, 8), (0, 0, 6), 5, 26, 6500 * RIM, (1, 0.78, 0.56))
    wd = bpy.data.worlds.new('w')
    sc.world = wd
    wd.use_nodes = True
    n = wd.node_tree
    g = n.nodes.new('ShaderNodeTexGradient')
    tc = n.nodes.new('ShaderNodeTexCoord')
    mp = n.nodes.new('ShaderNodeMapping')
    mp.inputs['Rotation'].default_value = (0, pi / 2, 0)
    mp.inputs['Location'].default_value = (0.35, 0, 0)
    cr = n.nodes.new('ShaderNodeValToRGB')
    cr.color_ramp.elements[0].color = (0.012, 0.008, 0.006, 1)
    cr.color_ramp.elements[1].color = (0.10, 0.075, 0.055, 1)
    n.links.new(tc.outputs['Generated'], mp.inputs[0])
    n.links.new(mp.outputs[0], g.inputs[0])
    n.links.new(g.outputs[0], cr.inputs[0])
    n.links.new(cr.outputs[0], n.nodes['Background'].inputs[0])
    me = bpy.data.meshes.new('fl')
    me.from_pydata([(-60, -60, 0), (60, -60, 0), (60, 60, 0), (-60, 60, 0)], [], [(0, 1, 2, 3)])
    f = bpy.data.objects.new('floor', me)
    link(f)
    f.is_shadow_catcher = True
    me.materials.append(mat('floor', (0.05, 0.035, 0.028), 0.4))
    cam = bpy.data.cameras.new('c')
    cam.sensor_fit = 'HORIZONTAL'
    cam.sensor_width = 24
    D = 70
    cam.lens = 24 * D / WIDTH
    o = bpy.data.objects.new('c', cam)
    tz = 6.1
    p = math.radians(21)
    o.location = (SHIFT, -D * math.cos(p), tz + D * math.sin(p))
    o.rotation_euler = (Vector((SHIFT, 0, tz)) - o.location).to_track_quat('-Z', 'Y').to_euler()
    link(o)
    sc.camera = o
    cam.clip_end = 500
    global CAM, FLOOR
    CAM = o
    FLOOR = f
    f.visible_glossy = False
    sc.render.resolution_x = w
    sc.render.resolution_y = h
    c.samples = samples
    sc.render.threads_mode = 'FIXED'
    sc.render.threads = int(os.environ.get('TH', '3'))


def shot(out):
    "Linear picture through AgX, and its alpha."
    r = sc.render
    r.image_settings.file_format = 'OPEN_EXR'
    r.image_settings.color_mode = 'RGBA'
    r.image_settings.color_depth = '32'
    r.filepath = out + '.exr'
    sc.view_settings.exposure = 0
    bpy.ops.render.render(write_still=True)
    im = bpy.data.images.load(out + '.exr')
    im.alpha_mode = 'PREMUL'
    w, h = im.size
    a = np.empty(w * h * 4, 'f4')
    im.pixels.foreach_get(a)
    a = a.reshape(h, w, 4)
    al = np.clip(a[..., 3], 0, 1)
    b = a.copy()
    b[..., 3] = 1
    t = bpy.data.images.new('t', w, h, alpha=True, float_buffer=True)
    t.pixels.foreach_set(b.ravel())
    sc.view_settings.view_transform, sc.view_settings.look = VIEW
    sc.view_settings.exposure = EXPO
    r.image_settings.file_format = 'PNG'
    r.image_settings.color_mode = 'RGB'
    r.image_settings.color_depth = '16'
    t.save_render(out + '.rgb.png', scene=sc)
    os.remove(out + '.exr')
    d = bpy.data.images.load(out + '.rgb.png')
    d.colorspace_settings.name = 'Non-Color'
    q = np.empty(w * h * 4, 'f4')
    d.pixels.foreach_get(q)
    q = q.reshape(h, w, 4)[::-1, :, :3].copy()
    os.remove(out + '.rgb.png')
    for x in (im, t, d):
        bpy.data.images.remove(x)
    return q, al[::-1].copy()


def render(out):
    "The vessel, and its mirror image in the ground, taken by a camera below the ground."
    q, al = shot(out)
    r = sc.render
    w, h, n = r.resolution_x, r.resolution_y, c.samples
    l = CAM.location
    l.z = -l.z
    tz = 6.1
    CAM.rotation_euler = (Vector((SHIFT, 0, -tz)) - l).to_track_quat('-Z', 'Y').to_euler()
    FLOOR.hide_render = True
    r.resolution_x = w // 2
    r.resolution_y = h // 2
    c.samples = max(16, n // 3)
    m, ma = shot(out + 'm')
    np.savez_compressed(
        out + '.npz',
        rgb=(q * 65535).astype('u2'),
        a=(al * 65535).astype('u2'),
        mrgb=(m[::-1] * 65535).astype('u2'),
        ma=(ma[::-1] * 65535).astype('u2'),
        cm=WIDTH,
    )


VIEW = 'AgX', 'AgX - Punchy'
EXPO = 1.0
SHIFT = 0.0
WIDTH = 13.0
RIM = 1.0
