"""Keys, controls and discs with symbols, all of one metal under one light: metal SAMPLES [NAME...]

A unit is 46 points of the display, so a disc of the menu has the radius 1. The camera looks straight on without perspective, and only the
surroundings give light, so every part is lit the same wherever it lies. Pills, grooves and tiles are the same over all of their width, and
tiles over their height: the display makes a smaller one of the four corners."""

import sys, json
from render.scene import scene as S
from render.scene.scene import *

U = 1 / 46.0
SCALE = 3
GAP = 12  # points of the picture for one of the display, room for the shadow
SHEET = 1100  # width of the sheet with all parts, in points


# --- strokes
def arc(x, y, r, a, b, n=40):
    return [
        (x + r * math.cos(math.radians(a + (b - a) * i / n)), y + r * math.sin(math.radians(a + (b - a) * i / n))) for i in range(n + 1)
    ]


def ell(x, y, a, b, t0=0, t1=360, n=60):
    return [
        (x + a * math.cos(math.radians(t0 + (t1 - t0) * i / n)), y + b * math.sin(math.radians(t0 + (t1 - t0) * i / n)))
        for i in range(n + 1)
    ]


def bez(p, n=24):
    return [
        tuple(sum(c * q[k] for c, q in zip(((1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t * t, t**3), p)) for k in (0, 1))
        for t in (i / n for i in range(n + 1))
    ]


def turn(p, a):
    a = math.radians(a)
    return [(x * math.cos(a) - y * math.sin(a), x * math.sin(a) + y * math.cos(a)) for x, y in p]


def move(p, x, y, k=1.0):
    return [(a * k + x, b * k + y) for a, b in p]


def rrect(x0, y0, x1, y1, r):
    return (
        arc(x1 - r, y1 - r, r, 0, 90, 10)
        + arc(x0 + r, y1 - r, r, 90, 180, 10)
        + arc(x0 + r, y0 + r, r, 180, 270, 10)
        + arc(x1 - r, y0 + r, r, 270, 360, 10)
        + [(x1, y1 - r)]
    )


def drop(x, y, k):
    return move(
        bez([(0, 0.62), (0.1, 0.35), (0.44, 0.1), (0.44, -0.16)])
        + arc(0, -0.16, 0.44, 0, -180)
        + bez([(-0.44, -0.16), (-0.44, 0.1), (-0.1, 0.35), (0, 0.62)]),
        x,
        y,
        k,
    )


def bean(x, y):
    return [move(turn(ell(0, 0, 0.37, 0.25), 50), x, y), move(turn(bez([(-0.37, 0), (-0.11, 0.16), (0.11, -0.16), (0.37, 0)]), 50), x, y)]


def dot(x, y):
    return arc(x, y, 0.022, 0, 360, 12)


SYM = dict(
    care=[drop(0, 0, 1), arc(0, -0.16, 0.24, -85, -15)],
    settings=[
        q
        for y, x in ((0.36, 0.14), (0, -0.18), (-0.36, 0.26))
        for q in ([(-0.52, y), (x - 0.15, y)], arc(x, y, 0.15, 0, 360), [(x + 0.15, y), (0.52, y)])
    ],
    profiles=[arc(0, 0.27, 0.26, 0, 360), bez([(-0.5, -0.52), (-0.48, -0.02), (0.48, -0.02), (0.5, -0.52)])],
    beans=bean(-0.2, 0.2) + bean(0.24, -0.2),
    information=[arc(0, 0, 0.55, 0, 360), [(0, 0.06), (0, -0.28)], dot(0, 0.27)],
    power=[arc(0, -0.03, 0.5, 125, 415), [(0, 0.58), (0, 0.06)]],
    rinse=[
        drop(0, 0.24, 0.52),
        *[[(x / 40 * 1.04 - 0.52, y + 0.055 * math.sin(x / 40 * 4 * math.pi)) for x in range(41)] for y in (-0.20, -0.44)],
    ],
    milk=[
        rrect(-0.40, -0.56, 0.22, 0.30, 0.10),
        rrect(-0.34, 0.30, 0.16, 0.44, 0.05),
        rrect(-0.20, 0.44, 0.02, 0.58, 0.05),
        bez([(0.16, 0.38), (0.44, 0.38), (0.46, 0.20), (0.44, -0.16)]),
        bez([(-0.40, -0.08), (-0.24, 0.02), (-0.06, -0.16), (0.22, -0.06)]),
    ],
    descale=[drop(0, 0, 1), [(0.20 * math.sin(math.radians(a)), -0.16 + 0.20 * math.cos(math.radians(a))) for a in range(0, 361, 60)]],
    filter=[
        rrect(-0.28, -0.18, 0.28, 0.40, 0.08),
        rrect(-0.15, 0.40, 0.15, 0.56, 0.05),
        *[[(x, 0.24), (x, -0.02)] for x in (-0.12, 0, 0.12)],
        drop(0, -0.42, 0.26),
    ],
    empty=[
        [(-0.44, 0.50), (-0.44, -0.10), (-0.34, -0.20), (-0.14, -0.20)],
        [(0.44, 0.50), (0.44, -0.10), (0.34, -0.20), (0.14, -0.20)],
        bez([(-0.44, 0.22), (-0.22, 0.32), (0.22, 0.12), (0.44, 0.22)]),
        [(0, 0.04), (0, -0.58)],
        [(-0.16, -0.42), (0, -0.58), (0.16, -0.42)],
    ],
    unit=[
        rrect(-0.40, -0.46, 0.40, 0.46, 0.14),
        arc(0, 0.10, 0.20, 0, 360),
        arc(0, 0.10, 0.07, 0, 360),
        [(-0.18, -0.28), (0.18, -0.28)],
        [(-0.56, 0.16), (-0.56, -0.10)],
        [(0.56, 0.16), (0.56, -0.10)],
    ],
    module=[*[arc(0, -0.30, r, 45, 135) for r in (0.30, 0.56, 0.82)], dot(0, -0.27)],
    board=[
        rrect(-0.30, -0.30, 0.30, 0.30, 0.07),
        arc(-0.14, 0.14, 0.05, 0, 360),
        *[
            q
            for x in (-0.16, 0, 0.16)
            for q in ([(x, 0.30), (x, 0.50)], [(x, -0.30), (x, -0.50)], [(0.30, x), (0.50, x)], [(-0.30, x), (-0.50, x)])
        ],
    ],
    display=[
        rrect(-0.56, -0.24, 0.56, 0.44, 0.08),
        *[dot(x, -0.42) for x in (-0.36, -0.12, 0.12, 0.36)],
        arc(0, 0.10, 0.14, 125, 415),
        [(0, 0.29), (0, 0.12)],
    ],
    pictures=[
        rrect(-0.54, -0.42, 0.54, 0.42, 0.09),
        [(-0.54, -0.24), (-0.20, 0.10), (0.06, -0.16), (0.24, 0.02), (0.54, -0.26)],
        arc(0.24, 0.20, 0.09, 0, 360),
    ],
    grounds=[
        [(-0.48, 0.10), (-0.42, -0.38), (-0.32, -0.48), (0.32, -0.48), (0.42, -0.38), (0.48, 0.10)],
        [(-0.60, 0.10), (0.60, 0.10)],
        bez([(-0.43, -0.16), (-0.22, 0.02), (0.02, -0.34), (0.44, -0.14)]),
        ell(0, 0.40, 0.23, 0.10),
    ],
    tank=[
        [(-0.36, 0.26), (-0.36, -0.44), (-0.26, -0.54), (0.26, -0.54), (0.36, -0.44), (0.36, 0.26)],
        [(-0.48, 0.26), (0.48, 0.26)],
        bez([(-0.20, 0.26), (-0.20, 0.58), (0.20, 0.58), (0.20, 0.26)]),
        *[bez([(-0.36, y), (-0.18, y + 0.12), (0.18, y - 0.12), (0.36, y)]) for y in (0.0, -0.24)],
    ],
)


# --- materials
def bump(m, height, strength, normal=None):
    b = node(m, 'ShaderNodeBump', Strength=strength, Distance=0.01)
    lk(m, height, b.inputs['Height'])
    lk(m, b.outputs[0], P(m).inputs['Normal'])
    if normal:
        lk(m, normal, b.inputs['Normal'])


def turned(n, col, rough, strength=0.14, scale=70):
    "Turned on a lathe: fine rings around the axis, which stretch each light to a ray"
    m = mat(n, col, rough, Metallic=1.0, Anisotropic=0.78)
    t = node(m, 'ShaderNodeTexCoord')
    s = node(m, 'ShaderNodeVectorMath', operation='MULTIPLY')
    s.inputs[1].default_value = (1, 0, 1)
    l = node(m, 'ShaderNodeVectorMath', operation='LENGTH')
    w = node(m, 'ShaderNodeTexNoise', noise_dimensions='1D', Scale=scale, Detail=5.0)
    lk(m, t.outputs['Object'], s.inputs[0])
    lk(m, s.outputs[0], l.inputs[0])
    lk(m, l.outputs['Value'], w.inputs['W'])
    bump(m, w.outputs[0], strength)
    g = node(m, 'ShaderNodeTangent', direction_type='RADIAL', axis='Y')
    lk(m, g.outputs[0], P(m).inputs['Tangent'])
    return m


def brushed(n, col, rough, bow, strength=0.15, flat=0.0):
    "Brushed along its length. The face is a little round from above to below, hollow for a groove. It is flat up to this distance from the middle"
    m = mat(n, col, rough, Metallic=1.0, Anisotropic=0.6)
    g = node(m, 'ShaderNodeNewGeometry')
    s = node(m, 'ShaderNodeVectorMath', operation='MULTIPLY')
    s.inputs[1].default_value = (0.35, 1, 60)
    w = node(m, 'ShaderNodeTexNoise', Scale=3.0, Detail=5.0)
    lk(m, g.outputs['Position'], s.inputs[0])
    lk(m, s.outputs[0], w.inputs[0])
    t = node(m, 'ShaderNodeTexCoord')
    x = node(m, 'ShaderNodeSeparateXYZ')
    k = node(m, 'ShaderNodeMath', operation='MULTIPLY')
    k.inputs[1].default_value = bow
    c_ = node(m, 'ShaderNodeCombineXYZ')
    c_.inputs[1].default_value = -1.0
    z = node(m, 'ShaderNodeVectorMath', operation='NORMALIZE')
    lk(m, t.outputs['Object'], x.inputs[0])
    v = node(m, 'ShaderNodeClamp', Min=-flat, Max=flat)
    u = node(m, 'ShaderNodeMath', operation='SUBTRACT')
    lk(m, x.outputs['Z'], v.inputs[0])
    lk(m, x.outputs['Z'], u.inputs[0])
    lk(m, v.outputs[0], u.inputs[1])
    lk(m, u.outputs[0], k.inputs[0])
    lk(m, k.outputs[0], c_.inputs[2])
    lk(m, c_.outputs[0], z.inputs[0])
    bump(m, w.outputs[0], strength, z.outputs[0])
    return m


def glow(n, seen, cast):
    "A line of light: the colour that is seen, and how strong it shines on the metal"
    m = mat(n, (0.02, 0.02, 0.02), 0.5)
    e = P(m).inputs['Emission Color']
    e.default_value = (*seen, 1)
    l = node(m, 'ShaderNodeLightPath')
    k = node(m, 'ShaderNodeMapRange')
    k.inputs['To Min'].default_value = cast
    k.inputs['To Max'].default_value = 1.0
    lk(m, l.outputs['Is Camera Ray'], k.inputs[0])
    lk(m, k.outputs[0], P(m).inputs['Emission Strength'])
    return m


BLACK_ = turned('black_metal', (0.052, 0.054, 0.059), 0.31)
COPPER_ = turned('copper_knob', (1.0, 0.47, 0.15), 0.24, 0.10)
DARK = lambda h: brushed('dark', (0.050, 0.052, 0.057), 0.30, 0.62 / h)
GOLD = lambda h: lit(brushed('copper', (1.0, 0.47, 0.15), 0.30, 0.40 / h, 0.08), 0.26)
SLAB = lambda h: brushed('slab', (0.050, 0.052, 0.057), 0.30, 0.31 / (26 * U), 0.15, h / 2 - 26 * U)
HOLLOW = lambda h: brushed('hollow', (0.020, 0.021, 0.024), 0.40, -0.5 / h, 0.06)


def lit(m, k):
    "A little light of its own, so that dark words stay readable on all of it"
    P(m).inputs['Emission Color'].default_value = (1.0, 0.50, 0.17, 1)
    P(m).inputs['Emission Strength'].default_value = k
    return m


EDGE = mat('edge', (0.42, 0.40, 0.38), 0.20, Metallic=1.0)
RIM_ = mat('copper_edge', (1.0, 0.60, 0.26), 0.18, Metallic=1.0)
LIGHT = glow('light', (1.0, 0.50, 0.135), 16.0)
REDL = glow('red_light', (0.80, 0.030, 0.022), 9.0)
TROUGH = mat('trough', (0.010, 0.010, 0.011), 0.45)


# --- shapes
def tube(pts, x, z, r, m, y=0.0):
    cu = bpy.data.curves.new('c', 'CURVE')
    cu.dimensions = '3D'
    cu.bevel_depth = r
    cu.bevel_resolution = 6
    cu.use_fill_caps = True
    closed = len(pts) > 3 and math.dist(pts[0], pts[-1]) < 1e-4
    pts = pts[:-1] if closed else pts
    s = cu.splines.new('POLY')
    s.points.add(len(pts) - 1)
    s.use_cyclic_u = closed
    for p, (a, b) in zip(s.points, pts):
        p.co = (a, 0, b, 1)
    o = bpy.data.objects.new('c', cu)
    o.location = (x, y, z)
    cu.materials.append(m)
    link(o)
    for a, b in () if closed else (pts[0], pts[-1]):
        bpy.ops.mesh.primitive_uv_sphere_add(radius=r, location=(x + a, y, z + b), segments=24, ring_count=12)
        q = bpy.context.object
        q.data.materials.append(m)
        bpy.ops.object.shade_smooth()


def plate(x, z, pts, m, front, back=0.3, bevel=0.05, smooth=False):
    "Flat part with the outline pts; its face is at -front"
    n = len(pts)
    o = mesh(
        'p',
        [(a, y, b) for y in (-front, back) for a, b in pts],
        [tuple(range(n)), tuple(range(2 * n - 1, n - 1, -1))] + [(q, q + n, (q + 1) % n + n, (q + 1) % n) for q in range(n)],
        m,
        smooth,
    )
    o.location = (x, 0, z)
    b = o.modifiers.new('b', 'BEVEL')
    b.width = bevel
    b.segments = 5
    b.limit_method = 'ANGLE'
    b.harden_normals = False
    return o


def outline(w, h, r):
    return rrect(-w / 2, -h / 2, w / 2, h / 2, r)[:-1]


def body(x, z, w, h, m, edge=EDGE, r=None, front=0.13):
    "Pill or tile of w x h points with a bright chamfer"
    w, h = w * U, h * U
    r = h / 2 - 1e-4 if r is None else r * U
    plate(x, z, outline(w, h, r), m, front)
    p = outline(w - 0.04, h - 0.04, r - 0.02)
    tube(p + [p[0]], x, z, 0.0125, edge, -front + 0.012)


def groove(x, z, w, h, r=None):
    "A trough: a hollow dark floor in a fine bright edge"
    w, h = w * U, h * U
    r = h / 2 - 1e-4 if r is None else r * U
    plate(x, z, outline(w, h, r), HOLLOW(h), 0.02, bevel=0.012)
    p = outline(w - 0.016, h - 0.016, r - 0.008)
    tube(p + [p[0]], x, z, 0.013, EDGE, -0.035)


def disc(x, z, d, strokes=(), line=0.0235, m=BLACK_, edge=EDGE, track=0):
    "Disc of d points, turned; the lines of light lie half in the metal. track: radius of the groove for the progress"
    r = d * U / 2
    bpy.ops.mesh.primitive_cylinder_add(radius=r, depth=0.3, location=(x, 0.02, z), rotation=(pi / 2, 0, 0), vertices=160)
    o = bpy.context.object
    bpy.ops.object.transform_apply(rotation=True)
    b = o.modifiers.new('b', 'BEVEL')
    b.width = 0.04 * min(1, r)
    b.segments = 5
    b.limit_method = 'ANGLE'
    o.data.materials.append(m)
    bpy.ops.object.shade_smooth()
    tube(arc(0, 0, r - 0.02, 0, 360, 160), x, z, 0.0125, edge, -0.120)
    if track:
        tube(arc(0, 0, track * U, 0, 360, 200), x, z, 0.052, TROUGH, -0.128)
        [tube(arc(0, 0, track * U + q, 0, 360, 200), x, z, 0.008, EDGE, -0.137) for q in (-0.056, 0.056)]
    for p in strokes:
        tube([(a * 0.79, b * 0.79) for a, b in p], x, z, line, LIGHT, -0.140)


RING = 87  # radius of the groove for the progress in points
DIAL = 48  # the same around a disc of the menu
# --- parts: name -> width, height in points, and what is drawn at the middle
W_ = 464  # the widest key
PARTS = {
    f'symbols/{n}': (84, 84, lambda x, z, n=n: disc(x, z, 84, SYM[n]))
    for n in 'care settings profiles beans information power rinse milk descale filter empty unit grounds tank'.split()
}
PARTS |= {
    f'symbols/{n}': (204, 204, lambda x, z, n=n: disc(x, z, 204, [move(p, 0, 0, 1.5) for p in SYM[n]], 0.030, track=RING))
    for n in 'module board display pictures'.split()
}
PARTS |= {
    'keys/stop': (
        W_,
        60,
        lambda x, z: (
            body(x, z, W_, 60, DARK(60 * U)),
            plate(x - (W_ / 2 - 32) * U, z, outline(15 * U, 15 * U, 4 * U), REDL, 0.140, 0.0, 0.03),
        ),
    ),
    'keys/start': (W_, 60, lambda x, z: body(x, z, W_, 60, GOLD(60 * U), RIM_)),
    'keys/side': (W_, 60, lambda x, z: body(x, z, W_, 60, DARK(60 * U))),
    'keys/round': (60, 60, lambda x, z: disc(x, z, 60)),
    'keys/round-small': (44, 44, lambda x, z: disc(x, z, 44)),
    'keys/choice': (W_, 56, lambda x, z: groove(x, z, W_, 56)),
    'keys/choice-chosen': (W_, 50, lambda x, z: body(x, z, W_, 50, GOLD(50 * U), RIM_)),
    'keys/slider': (W_, 8, lambda x, z: groove(x, z, W_, 8)),
    'keys/slider-light': (W_, 8, lambda x, z: plate(x, z, outline((W_ - 4) * U, 4 * U, 1.9 * U), LIGHT, 0.03, 0.0, 0.01)),
    'keys/knob': (28, 28, lambda x, z: disc(x, z, 28, m=COPPER_, edge=RIM_)),
    'keys/switch-off': (72, 40, lambda x, z: (groove(x, z, 72, 40), disc(x - 16 * U, z, 32))),
    'keys/switch-on': (72, 40, lambda x, z: (groove(x, z, 72, 40), disc(x + 16 * U, z, 32, m=COPPER_, edge=RIM_))),
    'keys/tile': (W_, 200, lambda x, z: body(x, z, W_, 200, SLAB(200 * U), r=14)),
    'keys/tile-active': (
        W_,
        200,
        lambda x, z: (
            body(x, z, W_, 200, SLAB(200 * U), r=14),
            (lambda p: tube(p + [p[0]], x, z, 0.020, LIGHT, -0.128))(outline((W_ - 9) * U, 191 * U, 9.5 * U)),
        ),
    ),
    'keys/ring': (180, 180, lambda x, z: tube(arc(0, 0, RING * U, 0, 360, 240), x, z, 0.030, LIGHT, -0.150)),
    'keys/gauge': (110, 110, lambda x, z: disc(x, z, 110, track=DIAL)),
    'keys/gauge-light': (100, 100, lambda x, z: tube(arc(0, 0, DIAL * U, 0, 360, 200), x, z, 0.030, LIGHT, -0.150)),
    'keys/badge': (120, 28, lambda x, z: body(x, z, 120, 28, GOLD(28 * U), RIM_)),
}


def surroundings():
    "A dark room with one wide light above at the left, a small cool one at the right and a faint warm one below"
    w = bpy.data.worlds.new('w')
    sc.world = w
    w.use_nodes = True
    n = w.node_tree
    t = n.nodes.new('ShaderNodeTexCoord')
    last = None
    for d, a0, a1, col in (
        ((-0.55, -0.62, 0.58), 0.70, 0.97, (5.0, 4.7, 4.3)),
        ((0.80, -0.45, 0.38), 0.90, 0.985, (3.0, 3.3, 3.9)),
        ((0.15, -0.60, -0.78), 0.55, 0.98, (0.50, 0.40, 0.30)),
        ((0, -1, 0), 0.0, 1.0, (0.07, 0.07, 0.075)),
    ):
        d = Vector(d).normalized()
        q = n.nodes.new('ShaderNodeVectorMath')
        q.operation = 'DOT_PRODUCT'
        q.inputs[1].default_value = d
        m = n.nodes.new('ShaderNodeMapRange')
        m.interpolation_type = 'SMOOTHSTEP'
        m.inputs['From Min'].default_value = a0
        m.inputs['From Max'].default_value = a1
        s = n.nodes.new('ShaderNodeVectorMath')
        s.operation = 'SCALE'
        s.inputs[0].default_value = col
        n.links.new(t.outputs['Generated'], q.inputs[0])
        n.links.new(q.outputs['Value'], m.inputs[0])
        n.links.new(m.outputs[0], s.inputs['Scale'])
        if last:
            a = n.nodes.new('ShaderNodeVectorMath')
            a.operation = 'ADD'
            n.links.new(last.outputs[0], a.inputs[0])
            n.links.new(s.outputs[0], a.inputs[1])
            last = a
        else:
            last = s
    n.links.new(last.outputs[0], n.nodes['Background'].inputs[0])


def place(names):
    "Rows on one sheet: name -> middle in points"
    x = y = GAP
    row = 0
    O = {}
    for k in sorted(names, key=lambda k: (-PARTS[k][1], -PARTS[k][0])):
        w, h, _ = PARTS[k]
        if x + w + GAP > SHEET:
            x = GAP
            y += row + 2 * GAP
            row = 0
        O[k] = (x + w / 2, y + h / 2)
        x += w + 2 * GAP
        row = max(row, h)
    return O, int(y + row + GAP)


if __name__ == '__main__':
    names = sys.argv[2:] or list(PARTS)
    O, H_ = place(names)
    surroundings()
    for k, (x, y) in O.items():
        PARTS[k][2]((x - SHEET / 2) * U, (H_ / 2 - y) * U)
    cam = bpy.data.cameras.new('c')
    cam.type = 'ORTHO'
    cam.sensor_fit = 'HORIZONTAL'
    cam.ortho_scale = SHEET * U
    o = bpy.data.objects.new('c', cam)
    o.location = (0, -20, 0)
    o.rotation_euler = (pi / 2, 0, 0)
    link(o)
    sc.camera = o
    r = sc.render
    r.resolution_x = SHEET * SCALE
    r.resolution_y = H_ * SCALE
    c.samples = int(sys.argv[1])
    r.threads_mode = 'FIXED'
    r.threads = int(os.environ.get('TH', '3'))
    S.EXPO = 0.0
    S.VIEW = 'Standard', 'None'
    q, a = shot('metal/sheet')
    for k, (x, y) in O.items():
        w, h, _ = PARTS[k]
        x0, y0 = int((x - w / 2 - GAP) * SCALE), int((y - h / 2 - GAP) * SCALE)
        b = np.s_[y0 : y0 + (h + 2 * GAP) * SCALE, x0 : x0 + (w + 2 * GAP) * SCALE]
        os.makedirs('metal/' + k.split('/')[0], exist_ok=True)
        np.savez_compressed(f'metal/{k}.npz', rgb=(q[b] * 65535).astype('u2'), a=(a[b] * 65535).astype('u2'))
    print('DONE', len(O))
