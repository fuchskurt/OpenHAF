"""Sheets and demo film of the README from what the firmware draws: preview.py <work>."""
import sys
from pathlib import Path

from PIL import Image

PAGES = '''
    02-hot 04-hot-six 12-cold-drops 09-to-go-six
    16-recipe-milk 17-amounts-more 20-recipe-tea 20-teas
    61-drink-heat-2 film-cappuccino-2 film-latte-2 film-cappuccino-5
    hand-clean-milk-4 hand-grounds-2 66-descaling 88-care-due
    22-menu 30-settings 41-blend 42-test
    99-standby-tiles 96-update-module 43-information 46-information-drinks
    unit-coffee-2-press-3 unit-coffee-4-home-8 47-information-consumption 48-information-cleanings
'''.split()
WIDTH, HEIGHT, COLUMNS, GAP = 480, 320, 4, 20
INTO = Path(__file__).parent / 'preview'


def sheet(folder, into):
    rows = -(-len(PAGES) // COLUMNS)
    whole = Image.new('RGB', (COLUMNS * (WIDTH + GAP) + GAP, rows * (HEIGHT + GAP) + GAP), (222, 222, 222))
    for number, name in enumerate(PAGES):
        row, column = divmod(number, COLUMNS)
        page = Image.open(folder / f'{name}.png').convert('RGB')
        whole.paste(page, (GAP + column * (WIDTH + GAP), GAP + row * (HEIGHT + GAP)))
    whole.save(into, optimize=True)


def film(folder, into):
    first, *rest = [Image.open(path).convert('RGB') for path in sorted(folder.glob('*.png'))]
    first.save(into, save_all=True, append_images=rest, duration=50, loop=0, quality=88, method=4)


def small(folder, into):
    """A film for the list of the devices, sharp on displays with many points, with every second picture."""
    size = (WIDTH * 2, HEIGHT * 2)
    paths = sorted(folder.glob('*.png'))[::2]
    first, *rest = [Image.open(path).convert('RGB').resize(size, Image.Resampling.LANCZOS) for path in paths]
    first.save(into, save_all=True, append_images=rest, duration=100, loop=0, quality=85, method=2)


work = Path(sys.argv[1])
for language in ('de', 'en'):
    sheet(work / 'pages' / language, INTO / f'{language}.png')
    film(work / 'film' / language, INTO / f'demo-{language}.webp')
small(work / 'film' / 'en', INTO / 'small.webp')
