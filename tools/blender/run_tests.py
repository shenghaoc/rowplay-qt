# SPDX-License-Identifier: GPL-3.0-or-later
"""Run the pipeline tests with the Python that Blender bundles, on any OS:

    blender --background -noaudio --python-exit-code 1 \\
      --python tools/blender/run_tests.py [-- <unittest discover options>]

Blender's Python carries numpy, which the tests need. They run in a child
process of that interpreter (`sys.executable`), outside Blender's session,
as `python -m unittest discover -s tools/blender`; options after `--` are
passed on, such as `-p 'test_athlete*.py'`. Any Python with numpy runs this
script the same way. The tests that read or draw images need Pillow and
skip without it. `test_athlete_export_blender.py` needs Blender's session
and has its own command (README).
"""
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent


def main():
    options = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    result = subprocess.run([sys.executable, '-m', 'unittest', 'discover', '-s', str(HERE), *options],
                            cwd=HERE.parents[1])
    if result.returncode:
        raise SystemExit(result.returncode)


if __name__ == '__main__':
    main()
