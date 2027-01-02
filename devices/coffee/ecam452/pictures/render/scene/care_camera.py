"""Parallel cameras of the care pictures, shared by Blender and the compositor. A movement of a part in the room is an equal shift of its picture."""

import math

W, H = 480, 320
#        px/cm yaw pitch, point of the room in the middle of the picture, screen place of it
V = dict(
    m=(6.5, 31.0, 19.0, (0, 0, 18.5), (334.0, 166.0)),
    r=(6.5, 58.0, 18.0, (6, 8, 13.0), (356.0, 164.0)),
    z=(11.2, 24.0, 17.0, (-6.2, -2, 13.9), (345.0, 160.0)),
    h=(8.3, 24.0, 42.0, (0, 21, 39), (354.0, 180.0)),
    b=(18.0, 22.0, 17.0, (0, 0, 5.4), (352.0, 161.0)),
)


class Cam:
    def __init__(s, n):
        s.px, a, b, s.at, s.c = V[n]
        a, b = math.radians(a), math.radians(b)
        s.a, s.b = a, b
        s.r = (math.cos(a), math.sin(a), 0.0)
        s.f = (-math.sin(a) * math.cos(b), math.cos(a) * math.cos(b), -math.sin(b))
        s.u = (-math.sin(a) * math.sin(b), math.cos(a) * math.sin(b), math.cos(b))

    def project(s, x, y, z):
        d = (x - s.at[0], y - s.at[1], z - s.at[2])
        q = lambda v: sum(i * j for i, j in zip(v, d))
        return s.c[0] + s.px * q(s.r), s.c[1] - s.px * q(s.u)

    def depth(s, x, y, z):
        d = (x - s.at[0], y - s.at[1], z - s.at[2])
        return sum(i * j for i, j in zip(s.f, d))

    def shift(s, x, y, z):
        "screen x, y and depth of a movement"
        q = lambda v: x * v[0] + y * v[1] + z * v[2]
        return s.px * q(s.r), -s.px * q(s.u), q(s.f)
