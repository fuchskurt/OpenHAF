# Falling drops, three forms each, and bubbles; on a transparent ground.
from render.scene.stage import *
from render.scene import stage as st

stage('cold', samples=90, expo=0.95)
for o in STAGE:
    if o.type == 'MESH':
        o.hide_render = True


def drop(x, z, r, l, m):
    pts = []
    for j in range(33):
        a = pi * j / 32
        q = -math.cos(a)
        rr = math.sin(a) * (1 - 0.40 * max(0, q) * min(l, 1.3))
        pts.append((max(0, r * rr) if 0 < j < 32 else 0, z + r * q * (1 if q < 0 else 1 + 0.8 * l)))
    return lathe('d', pts, m, 48, (x, 0, 0))


M = dict(
    coffee=mat('c', (0.20, 0.07, 0.018), 0.08, Coat_Weight=0.5, Emission_Strength=0.03),
    brew=mat('b', (0.34, 0.055, 0.010), 0.05, Coat_Weight=0.6, Emission_Strength=0.10),
    milk=mat('m', (0.90, 0.83, 0.72), 0.2, Coat_Weight=0.4),
)
P(M['brew']).inputs['Emission Color'].default_value = (0.9, 0.16, 0.03, 1)
w = glassmat('w', ior=1.33)
lw = node(w, 'ShaderNodeLayerWeight', Blend=0.3)
mu = node(w, 'ShaderNodeMath', operation='MULTIPLY')
mu.inputs[1].default_value = 0.5
lk(w, lw.outputs['Facing'], mu.inputs[0])
lk(w, mu.outputs[0], P(w).inputs['Emission Strength'])
P(w).inputs['Emission Color'].default_value = (0.8, 0.9, 1, 1)
M['water'] = w
for n, m in M.items():
    o = [drop(-1.2 + 1.2 * i, 6, (0.19, 0.17, 0.155)[i], (0.25, 0.8, 1.4)[i], m) for i in range(3)]
    c = st.CAM.project(0, 0, 6)
    shot('drop_' + n, (int(c[0]) - 42, int(c[1]) - 12, int(c[0]) + 42, int(c[1]) + 10))
    rm(o)
