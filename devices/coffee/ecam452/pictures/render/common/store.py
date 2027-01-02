"""The finished parts, `parts/FAMILY/NAME.png`, as the tool of `tools/pictures` reads them.

Colours are a PNG with a palette, alpha not multiplied. Masks, haze and depth are gray. The pictures of a loop are one below the other. The text
`part` has the kind, the number of pictures, and the place from the left and from the top."""

import re, os, numpy as np
from render.common import folders
from PIL import Image, PngImagePlugin

OUT = folders.HERE + '/parts'
_t = open(folders.HERE + '/../crates/pictures/src/names.rs').read()
names = lambda n: re.findall(r'"([^"]+)"', re.search(rf'pub const {n}:[^=]*=\s*\[(.*?)\];', _t, re.S)[1])
FILMS = names('FILMS')
FAMILY = dict(drinks='DRINKS', films='FILMS', fonts='FONTS', keys='KEYS', signs='SIGNS', symbols='SYMBOLS', tables='TABLES')


def path(family, name, end):
    if name not in names(FAMILY[family]):
        raise SystemExit(f'{name} is not in the names of {family}')
    f = f'{OUT}/{family}/{name}{end}'
    os.makedirs(os.path.dirname(f), exist_ok=True)
    return f


def save(family, name, kind, a, at=(0, 0), colours=None, size=''):
    a = np.asarray(a)
    n = a.shape[0] if a.ndim == 3 else 1
    im = Image.fromarray(a.reshape(-1, a.shape[-1]).astype('u1'), 'L' if colours is None else 'P')
    i = PngImagePlugin.PngInfo()
    i.add_text('part', f'{kind} {n} {int(at[0])} {int(at[1])}')
    k = {}
    if colours is not None:
        im.putpalette(colours[:, :3].tobytes())
        k = dict(transparency=colours[:, 3].tobytes(), bits=8)
    im.save(path(family, name, size + '.png'), pnginfo=i, optimize=True, **k)


def table(family, name, b):
    open(path(family, name, '.bin'), 'wb').write(b)
