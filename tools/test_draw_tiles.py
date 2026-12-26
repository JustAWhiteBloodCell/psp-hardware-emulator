#!/usr/bin/env python3
"""Tests for draw_tiles.py. A small script takes the place of the emulator."""
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import draw_tiles as tool
from feature_runs import RunError
from ppm_png import Picture

# It draws one small picture and one of the firmware in the frames that the file "draws" has.
EMULATOR = """#!{python}
import sys
from pathlib import Path
arguments, folder = sys.argv[1:], Path("{folder}")
frames = (folder / "draws").read_text().split()
state = Path(arguments[arguments.index("--save-state") + 1])
step = arguments[arguments.index("--save-state") + 2]
assert ("--nand-changes" in arguments) != ("--load-state" in arguments)
if "--load-state" in arguments:
    assert Path(arguments[arguments.index("--load-state") + 1]).read_text() == "state"
    at = arguments.index("--draw-pictures")
    pictures, frame = Path(arguments[at + 1]), arguments[at + 2]
    assert int(step) == int(frame) * 3703700 == int(arguments[4])
    pictures.mkdir()
    for number, name in enumerate(frames):
        if name == frame:
            color = bytes([number, 0, 0])
            (pictures / f"draw-{{2 * number:05}}.ppm").write_bytes(b"P6\\n512 272\\n255\\n" + bytes(512 * 272 * 3))
            (pictures / f"draw-{{2 * number + 1:05}}.ppm").write_bytes(b"P6\\n64 272\\n255\\n" + color * 64 * 272)
state.write_text("state")
print("1 steps, the CPU is at 0x1")
"""


FIRST, PAUSE = 800, 5


class CollectTest(unittest.TestCase):
    def setUp(self):
        self.folder = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.folder)
        self.program = self.folder / "psp"
        self.program.write_text(EMULATOR.format(python=sys.executable, folder=self.folder))
        self.program.chmod(0o755)

    def collect(self, frames):
        (self.folder / "draws").write_text(" ".join(map(str, frames)))
        command = [self.program, "--boot", "rom", "nand", "keys"]
        return tool.collect(command, ["--nand-changes", "file"], [], self.folder / "work", None,
                            range(FIRST, FIRST + 20), PAUSE)

    def test_gives_the_draws_of_the_program_in_their_sequence(self):
        first = FIRST + 3
        tiles = self.collect([first, first, first + PAUSE])
        self.assertEqual(tiles, [Picture(64, 64, bytes([number, 0, 0]) * 64 * 64)
                                 for number in range(3)])

    def test_stops_after_a_long_pause(self):
        first = FIRST + 1
        self.assertEqual(len(self.collect([first, first + PAUSE + 1])), 1)

    def test_a_program_without_a_draw_is_an_error(self):
        with self.assertRaises(RunError):
            self.collect([])


if __name__ == "__main__":
    unittest.main()
