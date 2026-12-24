#!/usr/bin/env python3
"""Tests for pbp.py. They use invented files only."""
import contextlib
import io
import struct
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pbp


def package(sections, version=0x10000):
    """Build a PBP without the tool, so that the tests do not trust it."""
    offsets, at = [], 40
    for data in sections:
        offsets.append(at)
        at += len(data)
    return b"\0PBP" + struct.pack("<9I", version, *offsets) + b"".join(sections)


SECTIONS = [b"sfo", b"", b"", b"pic", b"", b"", b"~PSP program", b"PSAR archive"]


class PbpTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.dir = Path(folder.name)
        self.file = self.dir / "in.PBP"
        self.file.write_bytes(package(SECTIONS, version=0x10001))
        self.out = self.dir / "out"

    def run_tool(self, *args):
        self.text = io.StringIO()
        with contextlib.redirect_stdout(self.text), contextlib.redirect_stderr(self.text):
            return pbp.main([str(a) for a in args])

    def test_list_shows_name_offset_and_size(self):
        self.assertEqual(self.run_tool("list", self.file), 0)
        self.assertRegex(self.text.getvalue(), r"DATA\.PSP\s+0x2e\s+12\b")

    def test_extract_writes_only_sections_with_data(self):
        self.assertEqual(self.run_tool("extract", self.file, self.out), 0)
        names = {p.name for p in self.out.iterdir()}
        self.assertEqual(names, {"PARAM.SFO", "PIC0.PNG", "DATA.PSP", "DATA.PSAR", "pbp.json"})
        self.assertEqual((self.out / "DATA.PSAR").read_bytes(), b"PSAR archive")

    def test_extract_then_build_gives_the_same_bytes(self):
        self.run_tool("extract", self.file, self.out)
        self.assertEqual(self.run_tool("build", self.out, self.dir / "new.PBP"), 0)
        self.assertEqual((self.dir / "new.PBP").read_bytes(), self.file.read_bytes())

    def test_build_uses_a_changed_section(self):
        self.run_tool("extract", self.file, self.out)
        (self.out / "PIC0.PNG").write_bytes(b"longer picture")
        self.run_tool("build", self.out, self.dir / "new.PBP")
        changed = [*SECTIONS[:3], b"longer picture", *SECTIONS[4:]]
        self.assertEqual((self.dir / "new.PBP").read_bytes(), package(changed, version=0x10001))

    def test_build_refuses_a_file_that_it_does_not_know(self):
        self.run_tool("extract", self.file, self.out)
        (self.out / "PICO.PNG").write_bytes(b"wrong name")
        self.assertEqual(self.run_tool("build", self.out, self.dir / "new.PBP"), 1)
        self.assertIn("PICO.PNG", self.text.getvalue())

    def test_existing_files_are_safe(self):
        self.run_tool("extract", self.file, self.out)
        self.assertEqual(self.run_tool("extract", self.file, self.out), 1)
        before = self.file.read_bytes()
        self.assertEqual(self.run_tool("build", self.out, self.file), 1)
        self.assertEqual(self.file.read_bytes(), before)

    def test_verify_accepts_a_good_file(self):
        self.assertEqual(self.run_tool("verify", self.file), 0)

    def test_verify_continues_after_a_bad_file(self):
        bad = self.dir / "bad.PBP"
        bad.write_bytes(b"not a package" * 9)
        self.assertEqual(self.run_tool("verify", bad, self.file), 1)
        self.assertRegex(self.text.getvalue(), r"BAD .*bad\.PBP(.|\n)*OK .*in\.PBP")

    def test_verify_continues_after_a_missing_file(self):
        self.assertEqual(self.run_tool("verify", self.dir / "missing.PBP", self.file), 1)
        self.assertRegex(self.text.getvalue(), r"BAD .*missing\.PBP(.|\n)*OK .*in\.PBP")

    def test_build_refuses_a_bad_version_file(self):
        self.run_tool("extract", self.file, self.out)
        for text in ("{", "{}", "[]", '{"version": "1"}', '{"version": -1}'):
            with self.subTest(text):
                (self.out / "pbp.json").write_text(text)
                self.assertEqual(self.run_tool("build", self.out, self.dir / "new.PBP"), 1)
                self.assertIn("pbp.json", self.text.getvalue())

    def test_damaged_tables_are_errors(self):
        good = package(SECTIONS)
        cases = {
            "short header": good[:39],
            "truncated file": good[:50],
            "sections not in sequence": good[:8] + struct.pack("<I", 60) + good[12:],
            "gap after the header": good[:8] + struct.pack("<I", 41) + good[12:],
        }
        for name, data in cases.items():
            with self.subTest(name):
                self.file.write_bytes(data)
                self.assertEqual(self.run_tool("verify", self.file), 1)


if __name__ == "__main__":
    unittest.main()
