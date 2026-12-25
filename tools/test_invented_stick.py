#!/usr/bin/env python3
"""Tests for invented_stick.py. All files are invented."""
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import invented_stick as tool
import pbp
from fat_read import read_volume

FIRST_SECTOR = 2048


class InventedStickTest(unittest.TestCase):
    def test_the_stick_has_a_package_with_a_title_and_no_program(self):
        with tempfile.TemporaryDirectory() as folder:
            out = Path(folder, "stick.img")
            tool.make_image(Path(folder, "files"), out, "Invented title")
            files = read_volume(memoryview(out.read_bytes())[FIRST_SECTOR * 512:])
        self.assertEqual(list(files), ["PSP/GAME/INVENTED/EBOOT.PBP"])
        _, sections = pbp.parse(*files.values())
        (_, parameters), *others = sections
        self.assertIn(b"Invented title\0", parameters)
        self.assertEqual([data for _, data in others], [b""] * 7)


if __name__ == "__main__":
    unittest.main()
