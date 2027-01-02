# Surfaces of the films: crema that grows, milk that spreads in coffee.
from render.surfaces.drinks import *
from render.surfaces import drinks as tex


def save2(n, c):
    c = np.clip(c, 0, 1)
    s = np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)
    Image.fromarray((s * 255 + 0.5).astype('u1')).save(f'tex/{n}.png')


b = black(5)
b = mix((0.030, 0.0085, 0.002), (0.06, 0.018, 0.004), noise(5, 4))
cr = crema(1)
n = noise(61, 5, 5, 0.55)
n = warp(n, (noise(62, 3) - 0.5) * 0.5, (noise(63, 3) - 0.5) * 0.5)
bu = bubbles(9, 2600, 0.006, 0.022, lambda r, g: g.random() < 0.5)
for k in range(8):
    t = k / 7
    m = ss(0.0, 0.22, n + 0.30 * R**2 - (0.98 - 1.02 * t))
    c = mix(b, cr, m)
    edge = np.exp(-(((m - 0.5) / 0.22) ** 2))
    c = mix(c, (0.60, 0.33, 0.12), np.clip(edge * 0.35 + bu * (0.55 * (1 - t)), 0, 1) * (t > 0))
    save2(f'esp{k}', c)
# cappuccino: crema, a white spot that grows, at the end foam with a brown ring
ca = foam(7, 0.34)
f0 = foam(7)
base = mix(crema(20), (0.44, 0.19, 0.055), np.full((N, N), 0.4))
w = warp(noise(71, 4, 5), (noise(72, 3) - 0.5) * 0.6, (noise(73, 3) - 0.5) * 0.6)
for k in range(8):
    t = k / 7
    r0 = 1.02 * t**0.75
    m = ss(0.10, -0.10, R - r0 - 0.42 * (w - 0.5) * (1 - 0.35 * t)) if k else np.zeros((N, N))
    c = mix(base, f0, m * 0.97)
    c = mix(c, ca, np.full((N, N), ss(0.72, 1.0, np.float64(t))))
    save2(f'cap{k}', c)
lat = foam(11)
s1 = noise(81, 6, 5)
d = np.hypot((X - 0.05) / 1.0, (Y + 0.12) / 0.9)
m = ss(0.34, 0.10, d + 0.35 * (s1 - 0.5))
c = mix(lat, (0.42, 0.185, 0.06), m * 0.85)
c = mix(c, (0.17, 0.055, 0.014), ss(0.15, 0.03, d + 0.10 * (s1 - 0.5)) * 0.8)
save2('foamspot', c)
