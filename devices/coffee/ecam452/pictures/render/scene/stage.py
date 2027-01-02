import sys
from render.common import folders
from render.scene import scene as S
from render.scene.scene import *
import json
from render.scene import vessel_camera as geo

OUTD = 'r'
STAGE = set()


def stage(name, samples=64, expo=0.8, light=1.0):
    "The light of the drinks with the camera of the films."
    global CAM
    before = set(sc.objects)
    CAM = geo.Cam(name)
    S.EXPO = expo
    S.SHIFT = 0
    S.WIDTH = geo.W / CAM.px
    studio(geo.W, geo.H, samples)
    o = sc.camera
    tz = CAM.tz
    p = CAM.p
    o.location = (0, -geo.D * math.cos(p), tz + geo.D * math.sin(p))
    o.rotation_euler = (pi / 2 - p, 0, 0)
    o.data.shift_x = -(CAM.cx - geo.W / 2) / geo.W
    for l in sc.objects:
        if l.type == 'LIGHT':
            l.data.energy *= light
    STAGE.update(set(sc.objects) - before)
    sc.render.use_persistent_data = True
    c.use_adaptive_sampling = True
    c.adaptive_threshold = 0.012


def shot(name, box=None, samples=None):
    x0, y0, x1, y1 = box or CAM.box
    r = sc.render
    r.use_border = True
    r.use_crop_to_border = True
    r.border_min_x = (x0 + 0.25) / geo.W
    r.border_max_x = (x1 + 0.25) / geo.W
    r.border_min_y = (geo.H - y1 + 0.25) / geo.H
    r.border_max_y = (geo.H - y0 + 0.25) / geo.H
    if samples:
        c.samples = samples
    q, al = S.shot(os.path.join(OUTD, name))
    np.savez_compressed(os.path.join(OUTD, name + '.npz'), rgb=(q * 65535).astype('u2'), a=(al * 65535).astype('u2'))
    print('SHOT', name, flush=True)


def news(f):
    b = set(sc.objects)
    r = f()
    return r, [o for o in sc.objects if o not in b]


def rm(ob):
    for o in ob:
        bpy.data.objects.remove(o)
