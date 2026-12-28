#!/usr/bin/env python3
"""Examines the files that `make stick` writes. See docs/guest-programs.md#form-for-150"""
import struct
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import pbp

GUEST = Path(__file__).resolve().parent
TITLES = {"colors": b"Invented colors\0", "tones": b"Invented tones\0",
          "suite/threads": b"Suite: threads\0", "suite/module": b"Suite: module\0",
          "suite/files-stick": b"Suite: files-stick\0", "suite/files-disc": b"Suite: files-disc\0",
          "suite/graphics": b"Suite: graphics\0",
          "suite/memory": b"Suite: memory\0",
          "suite/sound": b"Suite: sound\0",
          "suite/save-data": b"Suite: save-data\0",
          "suite/clock": b"Suite: clock\0",
          "suite/exit": b"Suite: exit\0",
          "suite/sleep": b"Suite: sleep\0",
          "suite/vfpu": b"Suite: vfpu\0",
          "suite/display": b"Suite: display\0",
          "suite/buttons": b"Suite: buttons\0",
          "suite/shading": b"Suite: shading\0",
          "suite/vertices": b"Suite: vertices\0",
          "suite/texels": b"Suite: texels\0",
          "suite/dialogs": b"Suite: dialogs\0", "suite/buffers": b"Suite: buffers\0"}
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


def read(folder, suffix=""):
    """Read a file of the program. The description has `%` as its suffix."""
    name = Path(folder).name.upper()
    path = GUEST / folder / "build/stick/PSP/GAME" / (name + suffix) / "EBOOT.PBP"
    return path.read_bytes()


class StickTest(unittest.TestCase):
    def programs(self):
        for folder in TITLES:
            with self.subTest(folder):
                yield Program(read(folder))

    def test_the_program_is_an_elf_file_with_fixed_addresses(self):
        for program in self.programs():
            self.assertEqual(program.ident[:4], b"\x7fELF")
            self.assertEqual((program.type, program.machine), (EXECUTABLE, MIPS))

    def test_the_program_exports_nothing(self):
        for program in self.programs():
            start, end, _, _ = program.tables()
            self.assertEqual(start, end)

    def test_the_import_table_has_only_complete_entries(self):
        for program in self.programs():
            _, _, start, end = program.tables()
            self.assertGreater(end, start)
            self.assertEqual((end - start) % IMPORT_SIZE, 0)

    def test_the_description_has_a_title_and_no_program(self):
        for folder, title in TITLES.items():
            with self.subTest(folder):
                _, sections = pbp.parse(read(folder, "%"))
                used = [name for name, (_, data) in zip(pbp.SECTIONS, sections) if data]
                self.assertEqual(used, ["PARAM.SFO"])
                self.assertIn(title, sections[0][1])


if __name__ == "__main__":
    unittest.main()
