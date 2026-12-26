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
import ipl_blocks
import ipl_image
import nand_image
import test_decrypt_psp as invented

STEPS = 100_000_000
LOAD = 0x84000000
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
        nand, keys = Path(folder) / "nand.bin", Path(folder) / "keys.txt"
        keys.write_text(ipl_blocks.key_file() + f"kirk7-21 = {invented.SLOT.hex()}\n")
        nand.write_bytes(image)
        command = [PROGRAM, "--boot", REPO / "bootrom/build/bootrom.bin", nand,
                   keys, str(steps)]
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



class ModuleTest(unittest.TestCase):
    PATH = "kd/sysmem.prx"
    PROGRAM = bytes((at * 13 + at // 256) % 256 for at in range(20_005))

    def start(self, module, has_table=True):
        program = (BUILD / "ipl.bin").read_bytes()
        tables = ipl_blocks.make_tables(invented.KEYS, [invented.TAG]) if has_table else b""
        blocks = ipl_blocks.make_blocks(program, LOAD, LOAD, tables)
        return start(nand_image.make_image(blocks, {self.PATH: module}))

    def test_the_ipl_decrypts_a_module(self):
        lines = self.start(invented.make_module(self.PROGRAM))
        size, total = len(self.PROGRAM), sum_of(self.PROGRAM)
        self.assertIn(f"{self.PATH}: program {size:08x}, sum {total:08x}", lines)

    def test_an_absent_table_is_a_clear_error(self):
        lines = self.start(invented.make_module(self.PROGRAM), has_table=False)
        self.assertIn(f"{self.PATH}: NO TABLE for this tag. See docs/own-ipl.md#tables", lines)

    def test_a_change_of_the_module_is_an_error(self):
        for place, error in ((0x10, "in the header"), (-1, "in the data")):
            module = bytearray(invented.make_module(self.PROGRAM))
            module[place] ^= 1
            self.assertIn(f"{self.PATH}: ERROR {error}", self.start(bytes(module)))


if __name__ == "__main__":
    PROGRAM = Path(sys.argv.pop(1)).resolve()
    unittest.main()
