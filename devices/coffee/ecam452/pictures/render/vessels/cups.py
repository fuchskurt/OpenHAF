from render.scene.stage import *

which = sys.argv[1]
test = len(sys.argv) > 2
K = 8
if which == 'esp':
    stage('esp')
    at = (0, 0, 0.45)
    saucer(5.9)
    I, z = porcelain(3.75, 5.6, 1.95, at=at, rot=-0.62)
    LV = [0.95 + (4.1 - 0.95) * k / (K - 1) for k in range(K)]
    T = [f'esp{k}' for k in range(K)]
    D = [0] * K
    rough = 0.20
elif which == 'fw':
    stage('fw')
    at = (0, 0, 0)
    I, z = porcelain(5.15, 6.0, 2.3, LBLUE, PORC, belly=0.70, hs=0.95, rot=-0.62)
    LV = [1.9 + (5.2 - 1.9) * k / (K - 1) for k in range(K)]
    T = [f'fw{k}' for k in range(K)]
    D = [0, 0, 0, 0, 0, 0, 0.05, 0.1]
    rough = 0.34
elif which == 'cof':
    stage('cof')
    at = (0, 0, 0.45)
    saucer(6.1)
    I, z = porcelain(4.35, 6.9, 2.2, at=at, belly=0.72, rot=-0.62)
    LV = [1.5 + (6.3 - 1.5) * k / (K - 1) for k in range(K)]
    T = ['black'] * K
    D = [0] * K
    rough = 0.08
elif which == 'togo':  # the cup of the drinks to go without its lid; c: coffee, m: milk
    stage('togo')
    at = (0, 0, 0)
    lathe(
        'body',
        spline([(0, 0.1, 1), (2.75, 0.05), (2.95, 0.3), (3.2, 3), (3.62, 8.3), (3.78, 11.1)], 12)
        + [(3.72, 11.2), (3.6, 11.2)]
        + spline([(3.52, 11.1), (3.36, 8.3), (2.95, 3), (2.7, 0.7, 1), (0, 0.65)], 12),
        PORC,
    )
    b = lambda z: 3.2 + (z - 3) * 0.0785
    lathe(
        'sleeve',
        [(b(3.7) - 0.05, 3.7), (b(3.7) + 0.14, 3.78), (b(5) + 0.17, 5), (b(7) + 0.17, 7), (b(8.5) + 0.14, 8.52), (b(8.5) - 0.05, 8.6)],
        SAND,
    )
    I = prof([(2.7, 0.7), (2.95, 3), (3.36, 8.3), (3.52, 11.1)])
    z = 0.65
    LV = [1.6 + (9.9 - 1.6) * k / (K - 1) for k in range(K)]
elif which == 'cam':
    stage('cap')
    at = (0, 0, 0.45)
    saucer(6.1)
    I, z = porcelain(4.95, 5.9, 2.3, at=at, belly=0.68, hs=0.92, rot=-0.62)
    LV = [1.2, 2.0, 2.8, 3.6, 4.3, 4.65, 5.0, 5.35]
    T = [f'cam{k}' for k in range(K)]
    D = [0.05, 0.1, 0.2, 0.3, 0.4, 0.42, 0.44, 0.45]
    rough = 0.42
else:
    stage('cap')
    at = (0, 0, 0.45)
    saucer(6.1)
    I, z = porcelain(4.95, 5.9, 2.3, at=at, belly=0.68, hs=0.92, rot=-0.62)
    LV = [2.2 + (5.35 - 2.2) * k / (K - 1) for k in range(K)]
    T = [f'cap{k}' for k in range(K)]
    D = [0, 0, 0.05, 0.1, 0.2, 0.3, 0.4, 0.45]
    rough = 0.3
r, h = dict(esp=(3.75, 5.6), fw=(5.15, 6.0), cof=(4.35, 6.9), togo=(3.8, 11.15)).get(which, (4.95, 5.9))
json.dump(
    dict(level=[l + at[2] for l in LV], r=[I(l) + 0.0 for l in LV], rim=[r - 0.25, h + 0.05 + at[2]], floor=z + at[2]),
    open(f'r/{which}.json', 'w'),
)
which == 'cam' or shot(which + '_empty')


def top(n, rough):
    m = topmat(n, rough, 0.08 if which == 'esp' else 0.2, 0.08, 0.3)
    if n == 'black':
        P(m).inputs['Specular IOR Level'].default_value = 0.03  # seen from above it must not turn gray
    return m


KINDS = dict(
    togo=(('c', ['black'] * K, 0.08, [0] * K), ('m', [f'cam{k}' for k in range(K)], 0.42, [0.05, 0.1, 0.2, 0.3, 0.4, 0.42, 0.44, 0.45]))
).get(which)
for s, T, rough, D in KINDS or (('s', T, rough, D),):
    for k in [0, 3, 7] if test else range(K):
        _, o = news(lambda: fill(I, z, LV[k], PORC, top(T[k], rough), D[k], at=at))
        shot(f'{which}_{s}{k}')
        rm(o)
for o in objs_all() if 'objs_all' in globals() else [o for o in sc.objects if o not in STAGE]:
    o.matrix_world = Matrix.Scale(-1, 4, (0, 0, 1)) @ o.matrix_world
[setattr(o, 'hide_render', True) for o in STAGE if o.type == 'MESH']
which == 'cam' or shot(which + '_refl', samples=40)
