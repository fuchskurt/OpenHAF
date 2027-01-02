# Steam: a small simulation of warm air (stable fluid), 32 pictures in a loop, half size.
import numpy as np
from render.common import folders


def sim(name, w, h, src, seed, n=36, warm=160, heat=0.045, every=2):
    g = np.random.default_rng(seed)
    H = h + 24
    W = w
    u = np.zeros((H, W))
    v = np.zeros((H, W))
    d = np.zeros((H, W))
    y, x = np.mgrid[0:H, 0:W].astype(float)
    ky = np.fft.fftfreq(H)[:, None] * 2 * np.pi
    kx = np.fft.fftfreq(W)[None] * 2 * np.pi
    k2 = kx**2 + ky**2
    k2[0, 0] = 1

    def adv(a, dt=1.0):
        X = (x - dt * u) % W
        Y = np.clip(y - dt * (v - 0.5), 0, H - 1.01)
        i = X.astype(int)
        j = Y.astype(int)
        fx = X - i
        fy = Y - j
        i1 = (i + 1) % W
        return (a[j, i] * (1 - fx) + a[j, i1] * fx) * (1 - fy) + (a[j + 1, i] * (1 - fx) + a[j + 1, i1] * fx) * fy

    F = []
    cy = H - 14
    for t in range(warm + 2 * n * every):
        s = np.zeros((H, W))
        for sx, a, r, f in src:
            s += (
                np.exp(-(((x - sx - 2.5 * np.sin(t * 0.05 * f + a * 9)) / r) ** 2) - ((y - cy) / 3.0) ** 2)
                * a
                * (0.55 + 0.45 * np.sin(t * 0.11 * f + sx))
            )
        d = np.clip(d + 0.10 * s, 0, 1.2)
        v -= heat * d
        u += 0.022 * g.normal(size=(1, 1)) * d + 0.03 * d * np.sin(y * 0.16 + t * 0.07)
        w_ = np.gradient(v, axis=1) - np.gradient(u, axis=0)
        aw = np.abs(w_)
        gy, gx = np.gradient(aw)
        l = np.hypot(gx, gy) + 1e-5
        u += 0.07 * gy / l * w_
        v += -0.07 * gx / l * w_
        fu, fv = np.fft.fft2(u), np.fft.fft2(v)
        dv = (kx * fu + ky * fv) / k2
        u = np.real(np.fft.ifft2(fu - kx * dv))
        v = np.real(np.fft.ifft2(fv - ky * dv))
        fade = np.clip((H - y) / 8, 0, 1)
        u, v = adv(u) * 0.985, adv(v) * 0.985
        d = adv(d) * 0.988
        if t >= warm and (t - warm) % every == 0:
            F.append(d[:h].copy())
    F = np.array(F)
    L = np.array([F[i] * (i / n) + F[i + n] * (1 - i / n) for i in range(n)])
    f = (
        np.clip(np.arange(h) / (h * 0.42), 0, 1)[:, None] ** 1.3
        * np.clip((h - np.arange(h)) / 5, 0, 1)[:, None]
        * np.clip(np.minimum(np.arange(w), w - 1 - np.arange(w)) / 7, 0, 1)[None]
    )
    L = np.clip(L * f, 0, 1) ** 1.15
    L /= np.quantile(L[L > 0.02], 0.997)
    np.save(f'r/steam_{name}.npy', np.clip(L, 0, 1).astype('f4'))
    return L


if __name__ == '__main__':
    sim('water', 84, 92, [(24, 1, 7, 1), (44, 1, 8, 1.3), (60, 0.9, 6, 0.8)], 1)
    sim('cup', 72, 60, [(24, 1, 6, 1), (46, 0.9, 7, 1.2)], 2)
