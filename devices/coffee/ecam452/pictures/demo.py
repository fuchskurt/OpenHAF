# The film: swipe from drink to drink, recipe, start, the drink fills up, finished. 60 pictures per second
import sys

from pg import *
import json, subprocess, films


def finger(o, x, y, a):
    "The place of the finger, only in the film"
    if a > 0:
        e = np.hypot(XS - x, YS - y)
        m = (np.clip(21 - e, 0, 1) * 0.20 + np.exp(-(((e - 20) / 1.6) ** 2)) * 0.35) * a
        o = o * (1 - m[..., None]) + 255 * m[..., None]
    return o


class Cup:
    "Cappuccino as the machine makes it; the same as in the film"

    def __init__(s):
        s.f = fl.Film('demo', '', 'hot')
        s.S = films.Cappu(s.f)
        s.V = s.S.V
        s.base = s.S.c.base
        s.C0, s.C1 = s.S.C
        s.END = s.S.END

    def draw(s, t):
        return s.S.draw(t)


def cup():
    return memo('cup', Cup)


def still(w):
    import pages

    c = cup()
    t_ = {'mid': 8.4, 'end': c.END + 0.4}[w]
    o, q1, q2 = c.draw(t_)
    return pages.making(o, 1, q2 if w == 'mid' else 1, w == 'end')


NAMES = ['americano', 'cappuccino', 'latte', 'milkcoffee', 'flatwhite', 'macchiato']
EX = [0, 1]


def mix(a, b, k):
    return a * (1 - k) + b * k


def scene(T):
    o, on = scene_(T)
    for a, b in ((0.62, 1.1), (1.82, 2.3), (2.92, 3.4)):
        if a < T < b:
            q = (T - a) / (b - a)
            o = finger(o, 170 + 170 * ease(q), 165, min(1, q * 6, (1 - q) * 5))
    for a, x, y in ((4.05, 240, 165), (6.1, 160, 221), (7.8, 122, 281)):
        q = (T - a) / 0.5
        if 0 < q < 1:
            o = finger(o, x, y, min(1, q * 5, (1 - q) * 4))
    return o, on


def scene_(T):
    "picture of the display and the lit key at the time T"
    import pages

    A = lambda p: np.asarray(p.im).astype('f4')
    S = lambda a, b: float(ease((T - a) / (b - a)))
    N = NAMES
    pos = 4 - S(0.7, 1.25) - S(1.9, 2.45) - S(3.0, 3.55)
    car = lambda ui=1.0: carousel(N, pos, 'hot', 'hot', AMBER, ui=ui)
    if T < 4.35:
        return A(car()), 2
    if T < 4.95:
        k = S(4.35, 4.95)
        if k < 0.4:
            a = A(car(1 - k / 0.4))
            return a, 2
        return A(recipe(slide=1 - float(ease((k - 0.15) / 0.85)), size=1)), -1
    O = 5.9  # size large is tapped, the amounts follow
    if T < 8.35:
        g = S(6.9, 7.3)
        sz = 0 if T >= 6.9 else 1
        c = mix(65, 45, g) if 0 else 65
        return A(recipe(press=math.sin(math.pi * min(1, max(0, (T - 8.0) / 0.3))), strength=2 if T < 6.3 else 3, changed=S(6.35, 6.8))), -1
    c = cup()
    u = T - 8.8
    if T < 8.95:  # the page fades to the next one
        B = c.V.bgq
        k = (T - 8.35) / 0.6
        return (
            mix(A(recipe(strength=3, changed=1)), B, ease(k / 0.5))
            if k < 0.5
            else mix(B, A(pages.making(c.base, 0, 0)), ease((k - 0.5) / 0.5))
        ), -1
    o, q1, q2 = c.draw(u)
    ph = 0 if u < c.C0 - 0.1 else 1
    done = u >= c.END
    a = A(pages.making(o, ph, 1 if done else min(1, q2 / 0.975 if u <= c.C1 + 0.3 else 1) if ph else q1, done))
    return a, -1


DUR = 8.8 + 12.05 + 2.6


def frames(fps, a=0, b=None):
    n = int((b or DUR) * fps)
    for i in range(int(a * fps), n):
        im, on = scene(i / fps)
        yield np.vstack([d565(q565(im)).astype('u1'), strip(on)])


if __name__ == '__main__':
    if sys.argv[1] == 'look':
        L = int(sys.argv[2])
        texts.lang(L)
        T = [float(x) for x in sys.argv[4:]]
        I = [np.vstack([d565(q565(scene(x)[0])).astype('u1'), strip(scene(x)[1])]) for x in T]
        c = 4
        s = Image.new('RGB', (480 * c, 372 * -(-len(I) // c)))
        [s.paste(Image.fromarray(a), (i % c * 480, i // c * 372)) for i, a in enumerate(I)]
        s.save(sys.argv[3])
    else:  # raw part: demo.py raw LANG a b out
        texts.lang(int(sys.argv[2]))
        p = subprocess.Popen(
            [
                'ffmpeg',
                '-y',
                '-loglevel',
                'error',
                '-f',
                'rawvideo',
                '-pix_fmt',
                'rgb24',
                '-s',
                '480x372',
                '-r',
                '60',
                '-i',
                '-',
                '-c:v',
                'libx264rgb',
                '-qp',
                '0',
                '-preset',
                'veryfast',
                '-threads',
                '1',
                sys.argv[5],
            ],
            stdin=subprocess.PIPE,
        )
        [p.stdin.write(x.tobytes()) for x in frames(60, float(sys.argv[3]), float(sys.argv[4]))]
        p.stdin.close()
        p.wait()
