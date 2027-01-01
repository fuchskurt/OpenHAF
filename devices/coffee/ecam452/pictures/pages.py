"""All pages of the display in both languages: pages.py [BEGIN OF A NAME...]. They go to work/pages/de and en, with a sheet of each."""

import sys, folders
from pg import *
import demo


# --- drinks
def tiles(items, title, tint, acc, stars=(), dots=None, dim=()):
    "Six drinks of 152 x 130, or three large ones; the star stands before the name"
    big = len(items) <= 3
    o = bg(tint, 240, 165.0)
    cx = [88, 240, 392]
    yb = [250] if big else [150, 278]
    size = (142, 182) if big else (116, 80)
    for i, k in enumerate(items):
        fitin(
            o,
            drink(k),
            cx[i % 3],
            yb[i // 3],
            *(v * (0.8 if k in ('espresso', 'macchiato') else 1) for v in size),
            dim=0.35 if k in dim else 1.0,
        )
    p = Pg(o)
    p.text(20, 30, t(title), 'SemiBold', 28, acc, an='lm')
    p.small('single', 394, 30)
    p.small('menu', 448, 30)
    for i, k in enumerate(items):
        st = k in stars
        f = 19 if big else 18
        while p.w(t(k), 'Medium', f) > 150 - 20 * st:
            f -= 1
        w = p.w(t(k), 'Medium', f)
        x, y = cx[i % 3] + 10 * st, yb[i // 3] + (27 if big else 21)
        p.text(x, y, t(k), 'Medium', f, FAINT if k in dim else WHITE, an='ms')
        if st:
            p.icon('starf', x - w / 2 - 13, y - 6, 15, AMBER, 1.6)
    if dots:
        points(p, *dots, 300 if big else 309, acc)
    return p


def points(p, n, a, Y, acc):
    f = lambda i: 240 + (i - (n - 1) / 2) * 16 + 4 * ((i > a) - (i < a))
    p.mask(
        lambda d, k: [
            d.rounded_rectangle(
                (f(i) * k - (7 if i == a else 3) * k, 0, f(i) * k + (7 if i == a else 3) * k, 6 * k), 3 * k, fill=255 if i == a else 135
            )
            for i in range(n)
        ],
        acc,
        1,
        (0, Y, 480, Y + 7),
    )


def hot():
    return carousel(['pot', 'cappuccino', 'latte', 'milkcoffee', 'flatwhite', 'macchiato'], 1, 'hot', 'hot', AMBER)


def overview():
    return tiles('pot cappuccino latte milkcoffee flatwhite macchiato'.split(), 'hot', 'hot', AMBER, ('cappuccino', 'latte'), (3, 1))


def cold():
    return carousel(['coldmilk', 'brew', 'brew_latte', 'brew_espresso'], 1, 'cold', 'cold', ICE)


def togo():
    return tiles('togo_americano togo_cappuccino togo_latte'.split(), 'togo', 'togo', SILVER, ('togo_cappuccino',), (3, 0))


def favs():
    return tiles('cappuccino latte espresso flatwhite brew togo_cappuccino'.split(), 'fav', 'gold', GOLD)


def everything():
    return tiles('espresso coffee cappuccino latte brew togo_latte'.split(), 'all', 'care', WHITE, ('cappuccino', 'latte'), (9, 0))


def nofavs():
    o = bg('gold', 240, 165.0)
    p = Pg(o)
    p.text(20, 30, t('fav'), 'SemiBold', 28, GOLD, an='lm')
    p.small('menu', 448, 30)
    p.icon('star', 240, 128, 54, GOLD, 1.6)
    p.lines(240, 196, t('nofav'), 'Medium', 21, 380, GREY, 'ms')
    return p


def alarmed():
    p = hot()
    im = np.asarray(p.im).copy()
    im[300:] = bg('hot').clip(0, 255).astype('u1')[300:]
    p.im = Image.fromarray(im)
    p.d = ImageDraw.Draw(p.im)
    due(p, t('a_descale'), 240, 311, 17, True)
    return p


def due(p, tx, x, y, size=20, middle=False):
    w = p.w(tx, 'SemiBold', size)
    x = x - (w + 28) / 2 if middle else x
    p.icon('warn', x + 10, y, size + 1, AMBER, 2.1)
    p.text(round(x + 28), y, tx, 'SemiBold', size, AMBER, 'lm')


def recipe_tea():
    p = recipe(name='tea', cup=True, rows=((t('water_'), '250', 'ml', 0.62), (t('tea_'), '85', '°C', 0.55)), strength=-9)
    return p


def pot():
    return recipe(
        name='pot', size=2, strength=3, fav=False, names=('cups2', 'cups3', 'cups4'), rows=((t('coffee_'), '4 × 125', 'ml', 0.66),)
    )


# --- machine
def film(n, k):
    "A picture of a film of care: the page is the film"
    l = ('de', 'en')[texts.L]
    a = np.asarray(Image.open(f'films/{l}/{n}.png').convert('RGB'))[:320, 488 * k : 488 * k + 480]
    return Pg(a.astype('f4'))


def making(frame, phase, q, done=False, uia=1.0):
    "Texts beside the film: phase 0 milk, 1 coffee; q share of the phase"
    p = Pg(frame)
    p.text(18, 44, t('cappuccino'), 'SemiBold', 28)
    p.text(18, 75, t('isdone') if done else t('milkflows' if phase == 0 else 'coffeeflows'), 'Medium', 21, AMBER)
    v = num(20.5 * q) if phase == 0 else str(round(65 * q))
    u = 's' if phase == 0 else 'ml'
    p.text(16, 182, v, 'Medium', 66)
    p.text(16 + p.w(v, 'Medium', 66) + 8, 182, u, 'Medium', 26, GREY)
    p.text(18, 211, t('enjoy') if done else f'{t("of")} {num(20.5)} s' if phase == 0 else f'{t("of")} 65 ml', 'Medium', 20, GREY)
    if not done:
        p.bar(18, 226, 79, q if phase == 0 else 1)
        p.bar(101, 226, 79, q if phase else 0)
        p.stopkey()
    else:
        p.donekeys()
    return p


def machine_off(sym, title):
    "A page that needs a machine that is on"
    p = Pg(bg('care', 240, 150.0))
    p.header(t(title))
    p.sym(sym, 240, 132)
    p.lines(240, 222, t('turnon'), 'Medium', 22, 360, WHITE, 'ms')
    return p


def message(sym, title, text_, key=None, tint='care'):
    p = Pg(bg(tint, 240, 150.0))
    p.sym(sym, 240, 84)
    p.text(240, 168, t(title), 'SemiBold', 26, an='ms')
    p.lines(240, 202, t(text_), 'Medium', 20, 400, GREY, 'ms')
    key and p.key('side', 159, 250, 162, t(key))
    return p


def notice():
    p = Pg(np.asarray(hot().im).astype('f4') * 0.32)
    p.put('tile', 24, 108, 432, 1.0, 104)
    p.icon('warn', 60, 160, 34, AMBER, 1.9)
    p.lines(94, 154, t('n_milk'), 'Medium', 21, 340)
    return p


def alarms():
    p = Pg(bg('care', 240, 170.0))
    p.header(t('notes'))
    for i, (a, b, k) in enumerate((('a_fine', 'b_fine', 0), ('a_beans', 'b_beans', 'filled'), ('a_descale', 'b_descale', 0))):
        y = 58 + 86 * i
        p.icon('warn', 34, y + 22, 26, AMBER, 2.1)
        p.text(62, y + 28, t(a), 'SemiBold', 21, AMBER)
        p.lines(62, y + 52, t(b), 'Medium', 18, 396 if not k else 250, WHITE, step=1.2)
        i < 2 and p.rule(y + 80)
        if k:
            p.key('side', 320, y + 10, 140, t(k), size=19)
    return p


# --- standby: no key to turn the machine on, as it has a real one
def clock(tiled=True):
    p = Pg(bg('night', 240, 150.0))
    if tiled:
        p.text(18, 66, '7:42', 'Medium', 66)
        p.small('menu', 442, 36)
        p.text(408, 26, t('date'), 'Medium', 20, GREY, 'rm')
        w = p.w(t('a_descale'), 'SemiBold', 18)
        due(p, t('a_descale'), 408 - w - 28, 54, 18)
        return p
    p.small('menu', 448, 30)
    p.text(240, 182, '7:42', 'Light', 116, an='ms')
    p.text(240, 222, t('date'), 'Medium', 23, GREY, 'ms')
    due(p, t('a_descale'), 240, 272, 21, True)
    return p


def home():
    p = clock()
    for i, (k, ic, on) in enumerate(
        (('light', 'bulb', 1), ('out', 'thermo', 2), ('wash', 'washer', 2), ('plug', 'plug', 0), ('win', 'window', 1), ('scene', 'moon', 0))
    ):
        x, y = 16 + 152 * (i % 3), 92 + 112 * (i // 3)
        p.put('tile-active' if on == 1 else 'tile', x, y, 144, 1.0, 104)
        p.icon(ic, x + 30, y + 32, 30, AMBER if on == 1 else WHITE if on == 2 else GREY, 1.9)
        p.fit(x + 14, y + 88, t('h_' + k), 'Medium', 18, 118, (212, 216, 222))
        p.fit(x + 130, y + 39, t('v_' + k), 'SemiBold', 21, 78, WHITE if on else GREY, 'rs')
    return p


def standby_menu():
    return discs(
        (('care', 'care'), ('settings', 'settings'), ('profiles', 'profiles'), ('beans', 'beans'), ('information', 'info')), 'menu'
    )


# --- discs
def discs(items, title, due_=(), back=True):
    p = Pg(bg('care', 240, 170.0))
    p.header(t(title), back)
    for i, (s, k) in enumerate(items):
        x, y = 88 + 152 * (i % 3), 104 + 128 * (i // 3)
        p.sym(s, x, y - 4)
        p.fit(x, y + 66, t(k), 'Medium', 18, 150, an='ms')
        if k in due_:
            p.put('badge', x + 4, y - 47, 70)
            p.text(x + 39, y - 33, t('due'), 'SemiBold', 16, DARK, 'mm')
    return p


def menu_():
    return discs(
        (
            ('care', 'care'),
            ('settings', 'settings'),
            ('profiles', 'profiles'),
            ('beans', 'beans'),
            ('information', 'info'),
            ('power', 'off'),
        ),
        'menu',
    )


def care():
    return discs(
        (('rinse', 'rinse'), ('milk', 'milkclean'), ('descale', 'descale'), ('filter', 'filter'), ('empty', 'empty'), ('unit', 'unit')),
        'care',
        ('descale',),
    )


def ask(sym, title, steps, go='start', other=None, warm=False):
    "What the user has to do before a program starts"
    p = Pg(bg('care', 88, 150.0))
    p.header(t(title))
    p.sym(sym, 76, 142)
    L = [len(p.wrap(t(k), 'Medium', 21, 290)) for k in steps]
    y = round(150 - (26 * sum(L) + 10 * (len(L) - 1)) / 2 + 13)
    for i, k in enumerate(steps):
        len(steps) > 1 and p.mask(lambda d, z: d.ellipse((0, 0, 8 * z, 8 * z), fill=255), INK, 1, (150, y - 10, 158, y - 2))
        y = p.lines(172, y, t(k), 'Medium', 21, 290, step=1.22) + 10
    if other:
        p.key('side', 18, 250, 218, t(other))
        p.key('start', 244, 250, 218, t(go))
    else:
        p.key('start', 18, 250, 446, t(go), size=24)
    return p


# --- updates: a large disc, and the progress as a line of light in its groove
def install(what, q, state='dontoff', title='install'):
    p = Pg(bg('care', 358, 160.0))
    p.sym(what, 358, 160, r=102)
    p.im = controls.ring(p.im, 358, 160, q)
    p.d = ImageDraw.Draw(p.im)
    p.text(18, 44, t(title), 'SemiBold', 28)
    p.text(18, 75, t('w_' + what), 'Medium', 21, AMBER)
    if q < 1:
        v = str(round(100 * q))
        p.text(16, 182, v, 'Medium', 66)
        p.text(16 + p.w(v, 'Medium', 66) + 8, 182, '%', 'Medium', 26, GREY)
        p.text(18, 213, '0.4.0', 'Medium', 20, GREY)
        due(p, t(state), 18, 270, 20) if state != 'usable' else p.text(18, 270, t(state), 'Medium', 20, GREY, 'lm')
    else:
        p.text(18, 150, t(state), 'SemiBold', 26)
        p.text(18, 182, '0.4.0', 'Medium', 20, GREY)
        p.key('start', 18, 242, 104, t('done'))
    return p


def failed():
    return install('board', 0.42, 'w_again', 'w_failed')


def announce():
    p = Pg(bg('care', 358, 160.0))
    p.sym('display', 358, 160, r=102)
    p.text(18, 44, t('install'), 'SemiBold', 28)
    p.text(18, 75, t('w_display'), 'Medium', 21, AMBER)
    p.lines(18, 128, t('w_dark'), 'Medium', 21, 205)
    due(p, t('dontoff'), 18, 290, 20)
    return p


# --- lists
def rows(p, R, y=56, h=52, rule=True):
    for i, (a, v, ic) in enumerate(R):
        Y = y + h * i
        p.fit(20, Y + h / 2, a, 'Medium', 21, 300, an='lm')
        x = 460
        if ic:
            p.icon(ic, 452, Y + h / 2, 17, FAINT, 2.2)
            x = 434
        if v in ('on!', 'off!'):
            p.put('switch-' + v[:-1], x - 72, round(Y + h / 2) - 20)
        elif v:
            p.text(x, Y + h / 2, v, 'Medium', 21, AMBER, 'rm')
        if rule and i < len(R) - 1:
            p.rule(round(Y + h))
    return p


def slidebar(p, n, a):
    "Where the list is"
    H = 252 / n
    p.mask(
        lambda d, z: d.rounded_rectangle((0, 0, 3 * z, (H - 6) * z), 1.5 * z, fill=255),
        FAINT,
        0.9,
        (472, round(58 + H * a), 475, round(58 + H * a + H - 6)),
    )


def settings(k):
    G = (
        (('temp', 'u_temp', 1), ('off', 'u_off', 1), ('hard', 'u_hard', 1), ('eco', 'on!', 0), ('lang', 'u_lang', 1)),
        (('bright', '90 %', 1), ('dim', '20 %', 1), ('dark', 'u_dark', 1), ('hz', 'u_hz', 1), ('tones', 'u_tones', 1)),
        (('dark', 'u_dark', 1), ('hz', 'u_hz', 1), ('tones', 'u_tones', 1), ('remote', 'u_remote', 1), ('reset', '', 1)),
    )[k]
    p = Pg(bg('care', 240, 170.0))
    p.header(t('settings'))
    rows(p, [(t('s_' + a), t(v) if v in texts.T else v, 'fwd' if f else None) for a, v, f in G])
    slidebar(p, 2.4, (0, 1, 1.4)[k])
    return p


def stops(title, L, on, picture=None, note=None, value=None):
    "A choice of steps on a groove"
    o = bg('hot' if picture else 'care', 342 if picture else 240, 150.0)
    picture and picture(o)
    p = Pg(o)
    p.header(t(title))
    v = value or L[on]
    p.text(18 if picture else 240, 150 if picture else 148, v, 'SemiBold', 30, an='ls' if picture else 'ms')
    if note:
        p.lines(18 if picture else 240, 186, t(note), 'Medium', 19, 200 if picture else 420, GREY, 'ls' if picture else 'ms')
    X = 50
    W = 380
    y = 258
    n = len(L)
    p.bar(X - 2, y, W + 4, on / (n - 1))
    for i, k in enumerate(L):
        x = X + W * i / (n - 1)
        c = INK if i <= on else FAINT
        i != on and p.mask(
            lambda d, z: d.ellipse((z, z, 7 * z, 7 * z), fill=255), c if i > on else DARK, 1, (round(x) - 4, y - 4, round(x) + 4, y + 4)
        )
        w = p.w(k, 'Medium', 20)
        p.text(
            max(x, 20 + w / 2) if i == 0 else min(x, 460 - w / 2),
            y + 40,
            k,
            'SemiBold' if i == on else 'Medium',
            20,
            WHITE if i == on else GREY,
            'ms',
        )
    p.put('knob', round(X + W * on / (n - 1)) - 14, y - 14)
    return p


def temperature():
    def cup(o):
        place(o, drink('espresso'), 232, -22, 0.52)
        f = fl.Film('x', 'x', 'hot')
        memo('steam', lambda: fl.Steam(f, 'cup')).draw(o, 338, 134, 2.2, 0.5)

    return stops('s_temp', [t('low'), t('u_temp'), t('high')], 1, cup)


def percent(title, v, lo, note=None, sign=True):
    p = Pg(bg('care', 240, 150.0))
    p.header(t(title))
    q = (v - lo) / (100 - lo)
    w = p.w(str(v), 'Medium', 66)
    p.text(228, 160, str(v), 'Medium', 66, an='ms')
    p.text(228 + w / 2 + 8, 160, '%', 'Medium', 26, GREY)
    note and p.lines(240, 196, t(note), 'Medium', 19, 420, GREY, 'ms')
    p.bar(64, 258, 352, q, knob=True)
    p.small('minus', 32, 258)
    p.small('plus', 448, 258)
    return p


def options(title, L, on, note=None, y=130, more=None):
    p = Pg(bg('care', 240, 150.0))
    p.header(t(title))
    choice(p, 20, y, 440, L, on)
    note and p.lines(240, y + 92, t(note), 'Medium', 20, 420, GREY, 'ms')
    more and more(p)
    return p


def language():
    return options('s_lang', ['Deutsch', 'English'], texts.L)


def remote():
    return options('s_remote', [t('r_none'), t('r_show'), t('r_all')], 2, 'r_note', 110)


def rate():
    return options('s_hz', ['50', '60'], 0, 'hz_note', 110)


def rate_ask():
    p = Pg(bg('hot', 240, 120.0))
    place(p_ := np.asarray(p.im).astype('f4'), drink('cappuccino'), 150, -26, 0.45)
    p = Pg(p_)
    p.text(240, 232, t('hz_ask'), 'SemiBold', 25, an='ms')
    p.key('side', 18, 250, 218, t('hz_back') + ' (12 s)', size=20)
    p.key('start', 244, 250, 218, t('hz_good'))
    return p


def tones():
    p = Pg(bg('care', 240, 170.0))
    p.header(t('s_tones'))
    choice(p, 20, 58, 440, [t('v_off'), t('v_soft'), t('v_normal')], 1)
    p.text(20, 146, t('try'), 'Medium', 19, GREY)
    for i, k in enumerate(('ready', 'finished', 'question', 'alarm', 'tank', 'key')):
        x, y = 42 + 230 * (i % 2), 176 + 48 * (i // 2)
        p.small('speaker', x, y, sz=19)
        p.fit(x + 34, y, t('o_' + k), 'Medium', 20, 160, an='lm')
    return p


def factory():
    p = Pg(bg('care', 240, 150.0))
    p.header(t('s_reset'))
    p.icon('warn', 240, 112, 54, AMBER, 1.7)
    p.lines(240, 174, t('resetall'), 'Medium', 21, 400, an='ms')
    p.key('side', 18, 250, 218, t('cancel'))
    p.put('stop', 244, 250, 218)
    p.text(367, 280, t('wipe'), 'SemiBold', 20, an='mm')
    return p


def profiles():
    p = Pg(bg('care', 240, 170.0))
    p.header(t('profiles'))
    for i, n in enumerate(('Anna', 'Jonas', t('profile') + ' 3', t('profile') + ' 4')):
        chosen(p, i, n, i == 0, 64, 62)
    return p


def chosen(p, i, n, on, y, h, ic='pencil', col=WHITE):
    "A line of a list that is chosen by a touch, with a small disc for its page"
    Y = round(y + h * i + h / 2 - 4)
    p.text(66, Y, n, 'SemiBold' if on else 'Medium', 23, AMBER if on else col, 'lm')
    if on:
        p.icon('check', 34, Y, 22, INK, 2.8)
    if ic:
        p.small(ic, 438, Y, sz=19)
    i < 3 and h > 56 and p.rule(round(Y + h / 2))


def beans_():
    p = Pg(bg('care', 240, 170.0))
    p.header(t('beans'))
    for i, (n, ic, c) in enumerate(
        (
            (t('b_none'), None, WHITE),
            ('Hausmischung' if texts.L == 0 else 'House blend', 'pencil', WHITE),
            ('Äthiopien' if texts.L == 0 else 'Ethiopia', 'pencil', WHITE),
            (t('b_new'), 'plus', GREY),
            (t('b_new'), 'plus', GREY),
        )
    ):
        chosen(p, i, n, i == 1, 58, 52, ic, c)
    return p


def blend():
    p = Pg(bg('care', 240, 170.0))
    p.header('Hausmischung' if texts.L == 0 else 'House blend', right=('pencil',))
    p.text(20, 84, t('roast'), 'Medium', 21, GREY, an='lm')
    choice(p, 170, 56, 290, [t('light_'), t('medium_'), t('dark_')], 1)
    rows(p, ((t('dial'), '5', 'fwd'), (t('tempshort'), t('normal'), 'fwd'), (t('strength'), t('stronger'), 'fwd')), 118, 42, True)
    p.key('side', 18, 250, 218, t('delete'))
    p.key('start', 244, 250, 218, t('test'))
    return p


def test():
    o = bg('hot', 350, 160.0)
    place(o, drink('espresso'), 230, 4, 0.52)
    p = Pg(o)
    p.header(t('test'))
    p.lines(20, 98, t('testhow'), 'Medium', 20, 230)
    p.key('start', 18, 250, 446, t('start'), size=24)
    return p


def taste():
    p = Pg(bg('hot', 240, 170.0))
    p.header(t('tastes'))
    p.text(20, 84, t('measured'), 'Medium', 20, GREY)
    p.text(460, 84, '40 ml · 17 s', 'SemiBold', 22, an='rs')
    for i, k in enumerate(('sour', 'bitter', 'thin', 'strong_')):
        p.key('side', 18 + 226 * (i % 2), 104 + 68 * (i // 2), 218, t(k))
    p.key('start', 18, 250, 446, t('fits'), size=24)
    return p


def advice():
    o = bg('hot', 350, 160.0)
    place(o, drink('espresso'), 230, 4, 0.52)
    p = Pg(o)
    p.header(t('advice'))
    p.text(20, 120, t('finer'), 'SemiBold', 34, AMBER)
    p.lines(20, 154, t('finerwhy'), 'Medium', 20, 225)
    p.key('side', 18, 250, 218, t('done'))
    p.key('start', 244, 250, 218, t('testagain'), size=20)
    return p


def information(k):
    p = Pg(bg('care', 240, 170.0))
    p.header(t('info'))
    if k == 0:
        for i, (a, v, n) in enumerate(
            (('w_display', '0.4.0', None), ('w_board', '0.4.0', None), ('w_module', '0.3.0', '0.4.0'), ('w_pictures', '1.0.0', None))
        ):
            y = 82 + 52 * i
            p.text(20, y, t(a), 'Medium', 21, an='lm')
            p.text(460 if not n else 300, y, v, 'Medium', 21, GREY, 'rm')
            n and (
                p.icon('fwd', 318, y, 14, AMBER, 2.2),
                p.text(334, y, n, 'SemiBold', 21, AMBER, 'lm'),
                p.put('badge', 390, y - 14, 70),
                p.text(425, y, t('new'), 'SemiBold', 16, DARK, 'mm'),
            )
            p.rule(y + 26) if i < 3 else None
        p.lines(20, 286, t('i_when'), 'Medium', 17, 440, GREY)
    else:
        L = (
            (
                ('i_clock', '280 MHz'),
                ('i_time', num(9.4) + ' ms'),
                ('i_rate', '60'),
                ('i_chip', '47 °C'),
                ('i_boiler', num(92.5) + ' °C'),
                ('i_mains', '231 V, 50 Hz'),
                ('i_fault', t('none')),
                ('i_bad', '0'),
            ),
            (
                ('i_grounds', '40 %'),
                ('i_scale', '72 %'),
                ('i_filter', '18 %'),
                ('i_black', '1284'),
                ('i_milk', '512'),
                ('i_hot', '96'),
                ('i_cold', '41'),
                ('i_water', num(386.2) + ' l'),
            ),
        )[k - 1]
        for i, (a, v) in enumerate(L):
            y = 76 + 31 * i
            p.text(20, y, t(a), 'Medium', 18, GREY, 'lm')
            p.text(456, y, v, 'Medium', 19, an='rm')
    slidebar(p, 4, k)
    return p


def letters(state=0):
    "The keyboard; its caps are pieces of one part"
    p = Pg(bg('care', 240, 190.0))
    p.small('back', 32, 30)
    p.put('choice', 66, 2, 290)
    p.text(88, 30, ((('Hausm', 'House')[texts.L], 'ETH', '85%')[state]), 'SemiBold', 22, an='lm')
    w = p.w(((('Hausm', 'House')[texts.L], 'ETH', '85%')[state]), 'SemiBold', 22)
    p.mask(lambda d, z: d.rectangle((0, 0, 2 * z, 24 * z), fill=255), AMBER, 1, (round(90 + w), 18, round(92 + w), 42))
    p.key('start', 366, 0, 98, 'OK')
    A = (('qwertzuiopü', 'asdfghjklöä', 'yxcvbnmß') if texts.L == 0 else ('qwertyuiop', 'asdfghjkl', 'zxcvbnm'),) * 2 + (
        ('1234567890', '-+&/()%.,:!', '\'"?*#=_é'),
    )
    R_ = A[state]

    def cap(x, y, w, tx=None, ic=None, on=False):
        p.put('tile', x, y, w, 1.0, 58)
        tx and p.text(x + w / 2, y + 29, tx, 'Medium', 23 if len(tx) == 1 else 19, an='mm')
        ic and p.icon(ic, x + w / 2, y + 29, 22, AMBER if on else WHITE, 2.1)

    if state == 1:
        R_ = [r.upper() if r != 'yxcvbnmß' else 'YXCVBNMß' for r in R_]
    for j, r in enumerate(R_):
        n = max(len(R_[0]), len(R_[1]))
        W = (474 + 3) / n
        y = 66 + 63 * j
        m = (474 - (W * len(r) - 3)) / 2
        for i, ch in enumerate(r):
            x = 3 + m + W * i
            cap(round(x), y, round(x + W - 3) - round(x), ch)
    e = 3 + (474 - (((474 + 3) / max(len(R_[0]), len(R_[1]))) * len(R_[2]) - 3)) / 2 - 4
    e = int(e)
    state < 2 and cap(3, 192, e - 3, None, 'shift', state == 1)
    cap(477 - (e - 3), 192, e - 3, None, 'erase')
    cap(3, 255, 105, 'abc' if state == 2 else '123')
    cap(111, 255, 366, t('space'))
    return p


CARE = dict(
    rinse=('p_vessel',),
    milk=('p_clean', 'p_vessel'),
    descale=('p_descaler', 'p_spout', 'p_vessel2'),
    filter=('p_filter', 'p_spout', 'p_vessel'),
    empty=('p_spout', 'p_vessel'),
    unit=('p_unit',),
)
PAGES = [
    ('01-hot-drink', hot, 2),
    ('02-hot-overview', overview, 2),
    ('03-cold', cold, 1),
    ('04-to-go', togo, 0),
    ('05-favourites', favs, 3),
    ('06-all-drinks', everything, -1),
    ('07-no-favourites', nofavs, 3),
    ('08-alarm-line', alarmed, 2),
    ('10-recipe', lambda: recipe(changed=1, strength=3), -1),
    ('11-recipe-tea', recipe_tea, -1),
    ('12-recipe-pot', pot, -1),
    ('13-making', lambda: demo.still('mid'), -1),
    ('14-finished', lambda: demo.still('end'), -1),
    ('15-grinding', lambda: film('6-mahlen', 2), -1),
    ('16-heating', lambda: film('7-aufheizen', 3), -1),
    ('17-hot-water', lambda: film('3-heisswasser', 2), -1),
    ('18-coffee', lambda: film('1b-kaffee', 3), 2),
    ('19-to-go', lambda: film('1d-to-go-milch', 3), 0),
    ('20-water-tank', lambda: film('11-wassertank', 3), -1),
    ('21-grounds', lambda: film('12-satzbehaelter', 3), -1),
    ('22-milk-container', lambda: film('13-milch-einsetzen', 3), -1),
    ('23-water-spout', lambda: film('15-auslauf-einsetzen', 3), -1),
    ('24-beans', lambda: film('21-bohnen', 2), -1),
    ('25-ground-coffee', lambda: film('22-kaffeepulver', 3), -1),
    ('26-cup', lambda: film('17-tasse', 3), -1),
    ('27-notes', alarms, -1),
    ('28-notice', notice, -1),
    ('30-menu', menu_, -1),
    ('31-care', care, -1),
    *[
        (f'3{i + 2}-{k}', (lambda k=k, a=a, s=s: ask(k, a, s, other='unfit' if k == 'filter' else None)), -1)
        for i, (k, a, s) in enumerate((k, dict(milk='milkclean2', empty='empty', unit='unit2').get(k, k), s) for k, s in CARE.items())
    ],
    ('38-machine-off', lambda: machine_off('care', 'care'), -1),
    ('40-clean-milk', lambda: film('10-milch-reinigen', 3), -1),
    ('41-descaler', lambda: film('19-entkalker', 3), -1),
    ('42-descaling', lambda: film('9-entkalken', 2), -1),
    ('43-rinsing', lambda: film('8-spuelen', 2), -1),
    ('44-filter', lambda: film('18-wasserfilter', 2), -1),
    ('45-circuit', lambda: film('23-wasser-entleeren', 3), -1),
    ('46-brew-unit', lambda: film('20-bruehgruppe', 3), -1),
    ('50-settings', lambda: settings(0), -1),
    ('51-settings', lambda: settings(1), -1),
    ('52-settings', lambda: settings(2), -1),
    ('53-temperature', temperature, -1),
    ('54-switch-off', lambda: stops('s_off', ['15 min', '30 min', '1 h', '3 h'], 1), -1),
    ('55-hardness', lambda: stops('s_hard', [t('h0'), t('h1'), t('h2'), t('h3')], 3, note='hard_note'), -1),
    ('56-language', language, -1),
    ('57-brightness', lambda: percent('s_bright', 90, 10), -1),
    ('58-standby-brightness', lambda: stops('s_dim', [t('byday'), '10', '15', '20', '30', '40', '60', '80'], 3, value='20 %'), -1),
    ('59-dark', lambda: stops('s_dark', ['30 s', '1 min', '5 min', '30 min'], 1, note='dark_note'), -1),
    ('60-rate', rate, -1),
    ('61-rate-question', rate_ask, -1),
    ('62-tones', tones, -1),
    ('63-remote-control', remote, -1),
    ('64-factory', factory, -1),
    ('65-profiles', profiles, -1),
    ('66-beans', beans_, -1),
    ('67-blend', blend, -1),
    ('68-test', test, -1),
    ('69-taste', taste, -1),
    ('70-advice', advice, -1),
    ('71-letters', letters, -1),
    ('72-letters-large', lambda: letters(1), -1),
    ('73-digits', lambda: letters(2), -1),
    ('74-information', lambda: information(0), -1),
    ('75-information', lambda: information(1), -1),
    ('76-information', lambda: information(2), -1),
    ('80-standby-tiles', home, -1),
    ('81-standby-clock', lambda: clock(False), -1),
    ('82-standby-menu', standby_menu, -1),
    ('83-update-module', lambda: install('module', 0.42), -1),
    ('84-update-board', lambda: install('board', 0.86), -1),
    ('85-update-display', announce, -1),
    ('86-update-pictures', lambda: install('pictures', 0.13, 'usable'), -1),
    ('87-update-done', lambda: install('module', 1, 'updated'), -1),
    ('88-update-failed', failed, -1),
    ('89-no-connection', lambda: message('information', 'm_silent', 'm_silent2'), -1),
    ('90-no-touch', lambda: message('information', 'm_deaf', 'm_deaf2'), -1),
    ('91-other-version', lambda: message('information', 'm_other', 'm_other2'), -1),
]
PREVIEW = (
    '01',
    '02',
    '03',
    '04',
    '10',
    '13',
    '14',
    '21',
    '31',
    '40',
    '42',
    '50',
    '53',
    '67',
    '69',
    '71',
    '74',
    '80',
    '84',
    '86',
)  # those of the README


def sheet(A, f, cols=4):
    s = Image.new('RGB', (cols * 500 + 20, -(-len(A) // cols) * 392 + 20), (222, 222, 222))
    [s.paste(Image.fromarray(a), (20 + 500 * (i % cols), 20 + 392 * (i // cols))) for i, a in enumerate(A)]
    s.save(f, optimize=True)


if __name__ == '__main__':
    want = sys.argv[1:]
    for li, l in enumerate(('de', 'en')):
        texts.lang(li)
        D = f'pages/{l}'
        os.makedirs(D, exist_ok=True)
        A = []
        for n, f, on in PAGES:
            if not want or n.startswith(tuple(want)):
                Image.fromarray(f().out()).save(f'{D}/{n}.png', optimize=True)
            if os.path.exists(f'{D}/{n}.png'):
                A.append(np.vstack([np.asarray(Image.open(f'{D}/{n}.png')), strip(on)]))
        if len(A) == len(PAGES):
            sheet(A, f'{D}/sheet.png')
            O = folders.HERE + '/preview'
            os.makedirs(O, exist_ok=True)
            sheet([a for a, (n, *_) in zip(A, PAGES) if n[:2] in PREVIEW], f'{O}/{l}.png')
