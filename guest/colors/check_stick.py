#!/usr/bin/env python3
"""Examines the two files that `make stick` writes. See docs/guest-programs.md#form-for-150"""
import struct
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools"))
import pbp

GAME = Path(__file__).resolve().parent / "build/stick/PSP/GAME"
ELF_HEADER, SECTION, IMPORT_SIZE = "<16sHHIIIIIHHHHHH", "<10I", 20
EXECUTABLE, MIPS = 2, 8
MODULE_INFO = ".rodata.sceModuleInfo"


class Program:
    def __init__(self, data):
        self.data = data
        (self.ident, self.type, self.machine, _, self.entry, _, table, *_, count,
         names) = struct.unpack_from(ELF_HEADER, data)
        sections = [struct.unpack_from(SECTION, data, table + 40 * i) for i in range(count)]
        start = sections[names][4]
        self.sections = {self.text(start + section[0]): section for section in sections}

    def text(self, at):
        return self.data[at:self.data.index(b"\0", at)].decode("ascii")

    def tables(self):
        """Give the limits of the export table and of the import table."""
        offset = self.sections[MODULE_INFO][4]
        return struct.unpack_from("<4I", self.data, offset + 36)


class StickTest(unittest.TestCase):
    def setUp(self):
        self.program = Program((GAME / "COLORS/EBOOT.PBP").read_bytes())

    def test_the_program_is_an_elf_file_with_fixed_addresses(self):
        self.assertEqual(self.program.ident[:4], b"\x7fELF")
        self.assertEqual((self.program.type, self.program.machine), (EXECUTABLE, MIPS))

    def test_the_program_exports_nothing(self):
        start, end, _, _ = self.program.tables()
        self.assertEqual(start, end)

    def test_the_import_table_has_only_complete_entries(self):
        _, _, start, end = self.program.tables()
        self.assertGreater(end, start)
        self.assertEqual((end - start) % IMPORT_SIZE, 0)

    def test_the_description_has_a_title_and_no_program(self):
        _, sections = pbp.parse((GAME / "COLORS%/EBOOT.PBP").read_bytes())
        used = [name for name, (_, data) in zip(pbp.SECTIONS, sections) if data]
        self.assertEqual(used, ["PARAM.SFO"])
        self.assertIn(b"Invented colors\0", sections[0][1])


if __name__ == "__main__":
    unittest.main()
