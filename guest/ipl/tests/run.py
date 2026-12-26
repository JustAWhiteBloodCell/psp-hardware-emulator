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
import nand_image

STEPS = 100_000_000
FILES = {"kd/pspbtcnf.txt": b"/kd/sysmem.prx\n", "kd/sysmem.prx": bytes(range(256)) * 200,
         "kd/loadcore.prx": b"\x5a" * 16385}


def sum_of(data):
    total = 0
    for byte in data:
        total = (total * 31 + byte) & 0xFFFFFFFF
    return total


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
    def test_the_boot_rom_starts_the_ipl_and_it_writes_its_name(self):
        lines = start(ipl_image.make_image((BUILD / "ipl.blocks").read_bytes()))
        self.assertEqual(lines[:3], ["own IPL", "main memory: ok", "logical blocks: 00000000"])
        self.assertIn("flash0: ERROR", lines)

    def test_the_ipl_reads_the_kernel_files_of_flash0(self):
        blocks = (BUILD / "ipl.blocks").read_bytes()
        lines = start(nand_image.make_image(blocks, FILES))
        self.assertIn("logical blocks: 00000780", lines)
        for name, data in FILES.items():
            self.assertIn(f"{name}: size {len(data):08x}, sum {sum_of(data):08x}", lines)
        self.assertIn("end", lines)

    def test_an_absent_file_is_visible(self):
        blocks = (BUILD / "ipl.blocks").read_bytes()
        lines = start(nand_image.make_image(blocks, {"kd/loadcore.prx": b"\x01"}))
        self.assertIn("kd/sysmem.prx: ERROR", lines)
        self.assertIn("kd/loadcore.prx: size 00000001, sum 00000001", lines)


if __name__ == "__main__":
    PROGRAM = Path(sys.argv.pop(1)).resolve()
    unittest.main()
