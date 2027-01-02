"""The folder of everything that is rendered. All scripts work in it, as only the sources and the finished parts are kept."""

import os

HERE = os.path.abspath(__file__).rsplit(os.sep, 3)[0]
WORK = os.environ.get('PICTURES_WORK', HERE + '/work')
for n in ('tex', 'm', 'r', 'care', 'films', 'metal', 'pages'):
    os.makedirs(f'{WORK}/{n}', exist_ok=True)
os.chdir(WORK)
