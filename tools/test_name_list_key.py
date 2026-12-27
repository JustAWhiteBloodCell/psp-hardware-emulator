#!/usr/bin/env python3
"""Tests for name_list_key.py. The updater, the program and all keys are invented."""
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
import decrypt_psp
import name_list_key as tool
import param_sfo
import pbp
import test_decrypt_psp as modules
import test_psar as archives

KEYS = archives.KEYS
KEY = archives.NAMES_KEY
OTHER = bytes(range(0x31, 0x41))
LUI, ORI, ADDIU = 0x0F, 0x0D, 0x09
V0, A2, A3, S0 = 2, 6, 7, 16
SEGMENT_AT = 0x80
START_AT = 0x9A30  # The low half is negative, so the code has a high half of 1.


def code(kind, source, target, value):
    return struct.pack("<I", kind << 26 | source << 21 | target << 16 | value & 0xFFFF)


def set_number(register, number):
    return code(LUI, 0, register, number >> 16) + code(ORI, register, register, number)


def function(key, start_at=START_AT):
    """The start of the function of the updater. See docs/formats/psar.md#key-of-the-name-lists."""
    high, low = struct.unpack(">2I", key[:8])
    other = bytes(8)
    return (set_number(A2, low) + set_number(A3, high) + other
            + code(LUI, 0, V0, start_at + 0x8000 >> 16) + other + code(ADDIU, V0, S0, start_at))


def program(*functions, start=KEY[8:]):
    segment = b"".join(functions).ljust(START_AT, b"\0") + start + bytes(8)
    header = struct.pack("<16sHHIIIIIHHHHHH", b"\x7fELF", 0xFFA0, 8, 1, 0, 52, 0, 0, 52, 32, 1, 0, 0, 0)
    header += struct.pack("<8I", 1, SEGMENT_AT, 0, 0, len(segment), len(segment), 7, 64)
    return header.ljust(SEGMENT_AT, b"\0") + segment


def updater(elf, version="9.99", files=None):
    sections = [b""] * len(pbp.SECTIONS)
    files = files or [archives.name_list(archives.ROWS), *archives.NUMBERED]
    for name, data in (("PARAM.SFO", param_sfo.make({"UPDATER_VER": version})),
                       ("DATA.PSP", modules.make_module(elf)),
                       ("DATA.PSAR", archives.archive(3, files))):
        sections[pbp.SECTIONS.index(name)] = data
    return pbp.pack(0x10000, sections)


class NameListKeyTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.dir = Path(folder.name)
        self.keys = self.dir / "keys.txt"
        self.old = "".join(f"{name} = {key.hex()}\n" for name, key in KEYS.items())
        self.keys.write_text(self.old)
        environment = mock.patch.dict(os.environ, {"PSP_FIRMWARE_DIR": str(self.dir)})
        environment.start()
        self.addCleanup(environment.stop)

    def run_tool(self, data):
        file = self.dir / "a.PBP"
        file.write_bytes(data)
        self.text = io.StringIO()
        with contextlib.redirect_stdout(self.text), contextlib.redirect_stderr(self.text):
            return tool.main([str(file)])

    def refuse(self, data, reason):
        self.assertEqual(self.run_tool(data), 1)
        self.assertRegex(self.text.getvalue(), reason)
        self.assertEqual(self.keys.read_text(), self.old)

    def test_adds_the_key_with_the_version_of_the_updater(self):
        self.assertEqual(self.run_tool(updater(program(function(KEY)))), 0)
        keys = decrypt_psp.read_keys(self.keys.read_text())
        self.assertEqual(keys, {**KEYS, "psar-names-999": KEY})

    def test_uses_only_a_key_that_opens_the_list(self):
        self.assertEqual(self.run_tool(updater(program(function(OTHER), function(KEY)))), 0)
        keys = decrypt_psp.read_keys(self.keys.read_text())
        self.assertEqual(keys["psar-names-999"], KEY)
        self.keys.write_text(self.old)
        self.refuse(updater(program(function(OTHER))), "no key that opens the list")

    def test_ignores_a_start_value_outside_the_program(self):
        functions = function(OTHER, 0x7FFF0000), function(KEY)
        self.assertEqual(self.run_tool(updater(program(*functions))), 0)

    def test_does_not_show_the_key(self):
        self.run_tool(updater(program(function(KEY))))
        shown = self.text.getvalue().lower()
        for part in (KEY[:8], KEY[8:], KEY[:4], KEY[4:8]):
            self.assertNotIn(part.hex(), shown)
        self.assertIn("psar-names-999", shown)

    def test_an_old_line_stays(self):
        self.old += f"psar-names-999 = {OTHER.hex()}\n"
        self.keys.write_text(self.old)
        self.assertEqual(self.run_tool(updater(program(function(KEY)))), 0)
        self.assertEqual(self.keys.read_text(), self.old)

    def test_refuses_an_updater_with_paths(self):
        self.refuse(updater(program(function(KEY)), files=archives.FILES), "has no name list")

    def test_refuses_a_different_file(self):
        self.refuse(b"different", "PBP")
        self.refuse(updater(b"no program"), "no key that opens the list")


if __name__ == "__main__":
    unittest.main()
