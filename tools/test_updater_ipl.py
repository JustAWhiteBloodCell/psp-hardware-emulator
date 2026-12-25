#!/usr/bin/env python3
"""Tests for updater_ipl.py. All keys and modules are invented."""
import contextlib
import io
import os
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pbp
import psp_crypto as crypto
import test_decrypt_psp as modules
import updater_ipl as tool

KEYS = modules.KEYS
CODE = 0xF60 - 16


def ipl_block(number, entry=0):
    """Make an input of KIRK command 1, with 16 bytes before the data."""
    plain = struct.pack("<4I", 0x040F0000 + number * CODE, CODE, entry, 0) + bytes([number]) * CODE
    info = struct.pack("<IB11x2I", 1, 0, len(plain), 16).ljust(0x30, b"\0")
    signed = info + bytes(16) + crypto.aes_cbc(modules.AES, plain, encrypt=True)
    header = crypto.aes_cbc(modules.MASTER, modules.AES + modules.CMAC, encrypt=True)
    header += crypto.cmac(modules.CMAC, info) + crypto.cmac(modules.CMAC, signed)
    return (header.ljust(0x60, b"\0") + signed).ljust(0x1000, b"\0")


BLOCKS = [ipl_block(0), ipl_block(1), ipl_block(2, entry=0x040F0000)]


def named_module(name, program):
    size = 0x150 + len(program) + -len(program) % 16
    front = struct.pack("<4s6x28s6xI", b"~PSP", name, size).ljust(0x80, b"\0")
    return modules.make_module(program, front=front)


def updater(blocks=BLOCKS, name=b"IplUpdater"):
    # The first number 1 is not the start of a block.
    code = b"\x7fELF" + struct.pack("<I", 1) * 40 + b"".join(blocks) + b"end"
    program = b"\x7fELF" + named_module(b"other", b"x") + named_module(name, code)
    sections = [b""] * len(pbp.SECTIONS)
    sections[pbp.SECTIONS.index("DATA.PSP")] = modules.make_module(program)
    return pbp.pack(0x10000, sections)


class ReadTest(unittest.TestCase):
    def refuse(self, data, reason):
        with self.assertRaisesRegex(tool.IplError, reason):
            tool.read_ipl(data, KEYS)

    def test_gives_all_blocks_as_they_are(self):
        self.assertEqual(tool.read_ipl(updater(), KEYS), b"".join(BLOCKS))

    def test_stops_after_the_entry_point(self):
        more = [*BLOCKS, ipl_block(3)]
        self.assertEqual(tool.read_ipl(updater(more), KEYS), b"".join(BLOCKS))

    def test_refuses_an_updater_with_no_ipl(self):
        self.refuse(updater(name=b"Different"), "no module IplUpdater")
        self.refuse(updater([]), "no IPL block")

    def test_refuses_an_ipl_that_is_not_complete(self):
        self.refuse(updater(BLOCKS[:2]), "block 2 is not correct")
        changed = bytearray(BLOCKS[1])
        changed[0x200] ^= 1
        self.refuse(updater([BLOCKS[0], bytes(changed), BLOCKS[2]]), "block 1 is not correct")


class CommandTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.dir = Path(folder.name)
        self.root = self.dir / "firmware"
        self.root.mkdir()
        (self.root / "keys.txt").write_text(
            "".join(f"{name} = {key.hex()}\n" for name, key in KEYS.items()))
        environment = mock.patch.dict(os.environ, {"PSP_FIRMWARE_DIR": str(self.root)})
        environment.start()
        self.addCleanup(environment.stop)

    def run_tool(self, data, out):
        file = self.dir / "a.PBP"
        file.write_bytes(data)
        self.text = io.StringIO()
        with contextlib.redirect_stdout(self.text), contextlib.redirect_stderr(self.text):
            return tool.main([str(file), str(out)])

    def test_writes_the_blocks(self):
        self.assertEqual(self.run_tool(updater(), self.root / "ipl.bin"), 0)
        self.assertEqual((self.root / "ipl.bin").read_bytes(), b"".join(BLOCKS))
        self.assertIn("3 blocks", self.text.getvalue())

    def test_writes_only_a_new_file_in_the_firmware_folder(self):
        self.assertEqual(self.run_tool(updater(), self.dir / "ipl.bin"), 1)
        (self.root / "ipl.bin").write_bytes(b"old")
        self.assertEqual(self.run_tool(updater(), self.root / "ipl.bin"), 1)
        self.assertEqual((self.root / "ipl.bin").read_bytes(), b"old")

    def test_reports_a_file_that_is_not_an_updater(self):
        self.assertEqual(self.run_tool(b"different", self.root / "ipl.bin"), 1)
        self.assertIn("updater_ipl:", self.text.getvalue())


if __name__ == "__main__":
    unittest.main()
