#!/usr/bin/env python3
"""Start our own IPL in the emulator, with our boot ROM and an invented key.

See docs/own-ipl.md#tests.
"""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
BUILD = HERE.parent / "build"
sys.path.insert(0, str(REPO / "tools"))
import ipl_image

STEPS = 20_000_000


def start(image, steps=STEPS):
    """Give the lines of the debug text."""
    with tempfile.TemporaryDirectory(dir=BUILD) as folder:
        nand = Path(folder) / "nand.bin"
        nand.write_bytes(image)
        command = [PROGRAM, "--boot", REPO / "bootrom/build/bootrom.bin", nand,
                   BUILD / "keys.txt", str(steps)]
        result = subprocess.run(command, capture_output=True, text=True, check=False)
    if result.returncode:
        raise AssertionError(result.stdout + result.stderr)
    return result.stdout.splitlines()


class StartTest(unittest.TestCase):
    def test_the_ipl_starts_the_main_memory(self):
        lines = start(ipl_image.make_image((BUILD / "ipl.blocks").read_bytes()))
        self.assertEqual(lines[:3], ["own IPL", "main memory: ok", "end"])


if __name__ == "__main__":
    PROGRAM = Path(sys.argv.pop(1)).resolve()
    unittest.main()
