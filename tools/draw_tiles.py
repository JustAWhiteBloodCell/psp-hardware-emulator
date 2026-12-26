"""Collect what a program of the feature suite draws. See docs/feature-suite.md#picture.

The checks draw into a small buffer that the screen does not show. The emulator can write the draws
of one frame, so each frame is one run that continues the state of the frame before it.
"""
import shutil
import subprocess

from feature_runs import RunError
from ppm_png import cut, read_ppm
from suite_cases import STEPS_PER_FRAME

# The buffer of guest/suite/graphics/draw.h. The firmware uses a wider one.
SIZE = 64
# On 1.50, the program of a disc starts after this frame.
FRAMES = range(800, 1300)
# The checks are complete after this number of frames without a draw.
LAST_PAUSE = 40


def collect(command, console, options, folder, environment, frames=FRAMES, pause=LAST_PAUSE):
    """Give the picture after each draw of the program. `command` has all parts before the steps.
    The options in `console` are only for the first run, because the state has their data."""
    folder.mkdir()
    old, new = folder / "old.state", folder / "new.state"
    first = frames[0]
    run(command, first, console + options + ["--save-state", new, first * STEPS_PER_FRAME],
        environment)
    tiles, last_draw = [], None
    for frame in frames[1:]:
        new.replace(old)
        pictures = folder / "draws"
        run(command, frame, options + ["--load-state", old, "--draw-pictures", pictures, frame,
                                       "--save-state", new, frame * STEPS_PER_FRAME], environment)
        found = read_tiles(pictures)
        tiles += found
        last_draw = frame if found else last_draw
        if last_draw and frame - last_draw >= pause:
            return tiles
    raise RunError(f"the draws of the program did not end before frame {frames[-1]}")


def run(command, frame, options, environment):
    parts = [*command, frame * STEPS_PER_FRAME, *options]
    result = subprocess.run([str(part) for part in parts], env=environment, text=True,
                            errors="replace", stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if result.returncode:
        raise RunError(f"the emulator stopped in frame {frame}: {result.stdout[-500:]}")


def read_tiles(folder):
    """The lines after the buffer have data of the firmware, so this function cuts them away."""
    if not folder.exists():
        return []
    pictures = [read_ppm(path.read_bytes()) for path in sorted(folder.glob("*.ppm"))]
    shutil.rmtree(folder)
    return [cut(picture, SIZE, SIZE) for picture in pictures if picture.width == SIZE]
