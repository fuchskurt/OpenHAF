# Cappuccino as the machine makes it: milk with foam first, then coffee that spreads below the foam; at the end the surface of the start page.
from render.surfaces.films import *

fo = foam(7)
end = foam(7, 0.34)
s = warp(noise(91, 4, 6, 0.55), (noise(92, 3) - 0.5) * 0.5, (noise(93, 3) - 0.5) * 0.5)
s2 = noise(94, 14, 4)
for k in range(5):
    save2(f'cam{k}', fo)
for k, (r, g) in enumerate([(0.34, 0.15), (0.74, 0.55)]):
    d = np.minimum(np.hypot(X + 0.21, (Y + 0.08) * 1.1), np.hypot(X - 0.21, (Y + 0.05) * 1.1)) + 0.55 * (s - 0.5) + 0.25 * (s2 - 0.5)
    m = ss(r * 1.7, -0.05, d)
    c = mix(mix(fo, end, np.full((N, N), g)), (0.66, 0.43, 0.235), m * (0.62 if k == 0 else 0.50))
    c = mix(c, (0.47, 0.235, 0.085), ss(r * 0.8, -0.12, d) * (0.45 if k == 0 else 0.25))
    save2(f'cam{5 + k}', c)
save2('cam7', end)
# flat white: crema first, then milk that comes up in the middle and is drawn to the figure of the start page
cr = mix(crema(6), (0.44, 0.19, 0.055), np.full((N, N), 0.45))
tu = tulip(3)
w = warp(noise(71, 4, 5), (noise(72, 3) - 0.5) * 0.5, (noise(73, 3) - 0.5) * 0.5)
for k in range(8):
    t = k / 7
    r0 = 0.62 * min(1, t * 1.25) ** 0.7
    m = ss(0.16, -0.16, np.hypot(X / 1.12, (Y + 0.05)) - r0 - 0.34 * (w - 0.5)) if k else np.zeros((N, N))
    m2 = ss(0.10, -0.10, np.hypot(X / 1.12, Y + 0.05) - r0 * 0.62 - 0.25 * (w - 0.5)) * (k > 1)
    c = mix(cr, (0.70, 0.47, 0.27), m * 0.75)
    c = mix(c, FOAM, m2 * 0.85)
    save2(f'fw{k}', mix(c, tu, np.full((N, N), [0, 0, 0, 0, 0, 0.25, 0.7, 1.0][k])))
