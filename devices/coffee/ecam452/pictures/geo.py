"""Camera of each vessel, shared by Blender and the compositor: px per cm at the axis, middle, floor line, pitch."""

import math

W, H = 480, 320
D = 70.0
#         px   cx   floor pitch box(x0,y0,x1,y1)
V = dict(
    esp=(21.8, 334.0, 258.0, 31, (194, 96, 480, 320)),
    cap=(21.2, 335.0, 258.0, 31, (194, 80, 480, 320)),
    tall=(19.6, 352.0, 286.0, 23, (262, 8, 442, 320)),
    water=(22.5, 312.0, 284.0, 24, (210, 40, 470, 320)),
    fw=(21.2, 330.0, 262.0, 31, (194, 80, 470, 320)),
    cold=(23.0, 350.0, 284.0, 24, (254, 18, 446, 320)),
    bowl=(20.0, 346.0, 272.0, 27, (206, 84, 480, 320)),
    cof=(20.6, 335.0, 262.0, 31, (194, 70, 480, 320)),
    togo=(18.6, 346.0, 290.0, 27, (250, 40, 442, 320)),
    coil=(23.0, 350.0, 268.0, 20, (232, 0, 470, 320)),
    grind=(20.0, 340.0, 200.0, 44, (210, 40, 470, 292)),
)


class Cam:
    def __init__(s, n):
        s.px, s.cx, s.yb, p, s.box = V[n]
        s.p = math.radians(p)
        s.tz = (s.yb - 160) / s.px / math.cos(s.p)

    def project(s, x, y, z):
        a, c = math.sin(s.p), math.cos(s.p)
        dz = z - s.tz
        d = D + y * c - dz * a
        f = s.px * D
        return s.cx + f * x / d, H / 2 - f * (dz * c + y * a) / d
