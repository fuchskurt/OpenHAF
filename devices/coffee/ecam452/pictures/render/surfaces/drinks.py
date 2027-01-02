# Pictures of the surfaces of drinks, all computed.
import numpy as np
from render.common import folders
from PIL import Image, ImageFilter

N = 768
Y, X = np.mgrid[0:N, 0:N]
X = (X + 0.5) / N * 2 - 1
Y = 1 - (Y + 0.5) / N * 2  # x right, y away from the camera
R = np.hypot(X, Y)


def noise(seed, cells, oct=4, gain=0.5, sx=1, sy=1):
    g = np.random.default_rng(seed)
    o = np.zeros((N, N))
    a = 1
    t = 0
    for k in range(oct):
        c = max(2, int(cells * 2**k))
        s = g.random((int(c * sy) + 3, int(c * sx) + 3)).astype('f4')
        im = Image.fromarray(s).resize((N, N), Image.BICUBIC)
        o += a * np.asarray(im)
        t += a
        a *= gain
    o /= t
    return np.clip((o - o.mean()) / (o.std() * 5) + 0.5, 0, 1)


def warp(a, dx, dy):
    x = np.clip(((X + dx + 1) / 2 * N).astype(int), 0, N - 1)
    y = np.clip(((1 - Y - dy) / 2 * N).astype(int), 0, N - 1)
    return a[y, x]


ss = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1))


def mix(a, b, t):
    t = t[..., None]
    return np.asarray(a) * (1 - t) + np.asarray(b) * t


def bubbles(seed, n, rmin, rmax, where):
    g = np.random.default_rng(seed)
    o = np.zeros((N, N))
    for _ in range(n):
        x, y = g.uniform(-1, 1, 2)
        if not where(np.hypot(x, y), g):
            continue
        r = rmin + (rmax - rmin) * g.random() ** 3
        d = np.hypot
        i0, i1 = int((x - r * 1.4 + 1) / 2 * N), int((x + r * 1.4 + 1) / 2 * N) + 1
        j0, j1 = int((1 - y - r * 1.4) / 2 * N), int((1 - y + r * 1.4) / 2 * N) + 1
        i0, j0 = max(i0, 0), max(j0, 0)
        sl = np.s_[j0:j1, i0:i1]
        q = np.hypot(X[sl] - x, Y[sl] - y) / r
        o[sl] = np.maximum(o[sl], np.exp(-(((q - 0.85) / 0.22) ** 2)))
    return o


def save(n, c):
    c = np.clip(c, 0, 1)
    s = np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)  # linear in, sRGB file
    Image.fromarray((s * 255 + 0.5).astype('u1')).save(f'tex/{n}.png')


CREMA = [(0.43, 0.165, 0.030), (0.235, 0.070, 0.011), (0.085, 0.021, 0.004)]
FOAM = (0.86, 0.74, 0.58)
MILK = (0.90, 0.83, 0.72)


def crema(seed, dark=0.0):
    w = noise(seed, 3) - 0.5
    w2 = noise(seed + 1, 3) - 0.5
    n = warp(noise(seed + 2, 5, 5, 0.55, 2.2, 0.7), w * 0.5, w2 * 0.5)
    f = noise(seed + 3, 60, 3)
    c = mix(CREMA[0], CREMA[1], ss(0.42, 0.72, n + 0.18 * f - 0.09 + dark))
    c = mix(c, CREMA[2], ss(0.66, 0.92, n + dark) * 0.75)
    c = mix(c, (0.20, 0.065, 0.014), ss(0.88, 1.0, R) * 0.55)
    b = bubbles(seed, 900, 0.004, 0.018, lambda r, g: g.random() < 0.25 + 0.75 * (r > 0.8))
    return mix(c, (0.78, 0.50, 0.22), b * 0.45)


def black(seed):
    c = mix((0.008, 0.0021, 0.0006), (0.014, 0.0038, 0.001), noise(seed, 3))
    e = ss(0.93, 0.985, R + 0.03 * (noise(seed + 1, 6) - 0.5))
    c = mix(c, (0.24, 0.085, 0.020), e)
    b = bubbles(seed, 1500, 0.006, 0.026, lambda r, g: r > 0.86 + 0.1 * g.random() and r < 0.99)
    return mix(c, (0.52, 0.25, 0.08), b * 0.75)


def foam(seed, ring=0.0, cocoa=0, tone=FOAM):
    n = noise(seed, 4)
    f = noise(seed + 1, 70, 2)
    c = mix(tone, np.array(tone) * (0.90, 0.84, 0.74), ss(0.35, 0.8, n) * 0.6 + f * 0.12)
    if ring:
        w = warp(noise(seed + 2, 5, 4), (noise(seed + 5, 3) - 0.5) * 0.4, 0)
        e = ss(1 - ring * 1.5, 1 - ring * 0.25, R + 0.30 * (w - 0.5))
        c = mix(c, (0.50, 0.235, 0.075), e * 0.92)
        c = mix(c, (0.27, 0.095, 0.022), ss(1 - ring * 0.55, 1.0, R + 0.14 * (w - 0.5)) * 0.8)
    c = mix(c, (0.97, 0.90, 0.78), bubbles(seed, 1400, 0.004, 0.016, lambda r, g: True) * 0.35)
    if cocoa:
        g = np.random.default_rng(seed)
        d = np.zeros((N, N))
        m = ss(0.72, 0.2, R + 0.25 * (noise(seed + 7, 4) - 0.5))
        sp = (g.random((N // 2, N // 2))).repeat(2, 0).repeat(2, 1)
        d = (sp < 0.55 * m * cocoa) * 1.0
        d = np.asarray(Image.fromarray((d * 255).astype('u1')).filter(ImageFilter.GaussianBlur(1.1))) / 255.0
        c = mix(c, (0.14, 0.045, 0.014), d * 0.8)
    return c


def heart(x, y, s):
    x = x / s
    y = y / s
    return (x * x + y * y - 1) ** 3 - x * x * y * y * y  # <0 inside


def tulip(seed):
    w = (noise(seed, 4) - 0.5) * 0.06
    w2 = (noise(seed + 1, 4) - 0.5) * 0.06
    x = X + w
    y = Y + w2
    base = crema(seed + 3)
    base = mix(base, (0.44, 0.19, 0.055), np.full((N, N), 0.45))
    c = base
    m = np.zeros((N, N))
    a = lambda d, k=0.02: ss(k, -k, d)
    # stacked crescents, closed by a heart
    for cy, rx, ry in [(-0.30, 0.74, 0.50), (-0.02, 0.66, 0.42), (0.24, 0.54, 0.33)]:
        o = np.sqrt((x / rx) ** 2 + ((y - cy) / ry) ** 2) - 1
        i = np.sqrt((x / (rx * 0.94)) ** 2 + ((y - cy - 0.20) / (ry * 0.96)) ** 2) - 1
        m = np.where(i < 0.0, m * ss(-0.05, 0.0, i), m)
        m = np.maximum(m, a(np.maximum(o, -i), 0.04))
    h = heart(x, (y - 0.44), 0.27)
    m = np.maximum(m * ss(-0.1, 0.9, np.cbrt(h) + 0.35), a(np.cbrt(h), 0.10))
    stem = np.abs(x) - 0.022 * np.clip(0.9 - y, 0.2, 1)
    m *= 1 - a(stem, 0.010) * (y < 0.3) * 0.9
    return mix(c, FOAM, np.clip(m, 0, 1) * 0.97)


def heartart(seed):
    w = (noise(seed, 3) - 0.5) * 0.10
    w2 = (noise(seed + 1, 3) - 0.5) * 0.10
    x = X + w
    y = Y + w2 + 0.02
    c = mix(crema(seed + 3), (0.44, 0.19, 0.055), np.full((N, N), 0.4))
    h = np.cbrt(heart(x, y * 1.0, 0.52))
    return mix(c, FOAM, ss(0.09, -0.05, h))


def marble(seed, a=(0.62, 0.37, 0.17), b=FOAM):
    w = noise(seed, 3) - 0.5
    w2 = noise(seed + 1, 3) - 0.5
    th = np.arctan2(Y, X)
    n = 0.5 + 0.5 * np.sin(th * 1 + R * 13 + w * 9 + w2 * 4)
    n = warp(n, w * 0.2, w2 * 0.2)
    c = mix(a, b, ss(0.15, 0.95, n) * 0.9)
    c = mix(c, (0.40, 0.17, 0.05), ss(0.90, 1, R) * 0.7)
    return mix(c, (0.95, 0.86, 0.7), bubbles(seed, 900, 0.004, 0.016, lambda r, g: True) * 0.35)


def swirl(seed):
    "Low foam with a drawn swirl of cocoa: the sign of the mix drinks"
    w = noise(seed, 3) - 0.5
    w2 = noise(seed + 1, 4) - 0.5
    th = np.arctan2(Y + w2 * 0.10, X + w * 0.10)
    r = R * (1 + 0.10 * w)
    a = np.abs(((th / (2 * np.pi) - 2.35 * r**0.85) % 1) - 0.5) * 2
    c = foam(seed, 0.16)
    m = ss(0.66, 0.90, a + 0.10 * (noise(seed + 3, 40, 2) - 0.5)) * ss(0.90, 0.80, R) * ss(0.02, 0.10, R)
    return mix(mix(c, (0.30, 0.115, 0.032), m * 0.9), (0.11, 0.035, 0.010), ss(0.84, 1.0, a) * ss(0.88, 0.78, R) * 0.75)


def milky(seed, col):
    c = mix(col, np.array(col) * (0.86, 0.78, 0.66), noise(seed, 3))
    b = bubbles(seed, 1200, 0.006, 0.024, lambda r, g: r > 0.84 + 0.1 * g.random() and r < 0.99)
    c = mix(c, np.array(col) * 0.55, ss(0.95, 1, R) * 0.4)
    return mix(c, np.clip(np.array(col) * 1.5, 0, 0.9), b * 0.7)


def bleed(seed):
    w = noise(seed, 3) - 0.5
    w2 = noise(seed + 1, 3) - 0.5
    n = warp(noise(seed + 2, 4, 4, 0.5), w * 0.8, w2 * 0.8)
    return mix((0.66, 0.42, 0.22), (0.20, 0.07, 0.018), ss(0.40, 0.66, n))


if __name__ == '__main__':
    save('crema1', crema(1))
    save('crema2', crema(20))
    save('crema3', crema(40, 0.08))
    save('black', black(5))
    save('cappu', foam(7, 0.34))
    save('cappuc', foam(9, 0.22, 0.6))
    save('cappud', foam(33, 0.55))
    save('foam', foam(11))
    save('tulip', tulip(3))
    save('heart', heartart(8))
    save('marble', marble(4))
    save('swirl', swirl(4))
    save('marblec', marble(14, (0.52, 0.30, 0.13)))
    save('milkcoffee', milky(6, (0.56, 0.33, 0.16)))
    save('milk', milky(7, MILK))
    save('bleed', bleed(3))
    save('latte', foam(12, 0.06))
    spot = foam(15)
    spot2 = crema(44)
    w = 0.16 * (noise(70, 5) - 0.5)
    save('macchiato', mix(spot2, spot, ss(0.62, 0.50, R + w)))
    L = 'crema1 crema2 crema3 black cappu cappuc cappud foam tulip heart marble marblec milkcoffee milk bleed macchiato'.split()
    s = Image.new('RGB', (4 * 256, 4 * 256))
    for i, n in enumerate(L):
        s.paste(Image.open(f'tex/{n}.png').resize((256, 256)), (i % 4 * 256, i // 4 * 256))
    s.save('tex_sheet.png')
