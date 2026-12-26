#!/usr/bin/env python3
"""Tests for doc_pictures.py."""
import contextlib
import io
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import doc_pictures as tool
from ppm_png import Picture

REPO = Path(__file__).resolve().parent.parent
FOLDER = REPO / "docs/pictures"


class PlanTest(unittest.TestCase):
    def test_each_file_of_the_script_exists(self):
        """tools/check_docs.py finds a file that no page uses."""
        files = {path.name for path in FOLDER.iterdir()}
        self.assertLessEqual({f"{name}.png" for name in tool.PICTURES}, files)

    def test_the_filters_are_the_last_two_checks(self):
        """Each check clears the area and then draws, so its picture is after two draws."""
        tiles = [Picture(64, 64, bytes([number, 0, 0]) * 64 * 64) for number in range(6)]
        both = tool.filters_of(tiles)
        side = 16 * tool.SCALE
        self.assertEqual((both.width, both.height), (2 * side + tool.GAP, side))
        self.assertEqual((both.rgb[0], both.rgb[3 * (both.width - 1)]), (3, 5))

    def test_absent_draws_are_an_error(self):
        with self.assertRaises(tool.RunError):
            tool.filters_of([])


class ConsoleTest(unittest.TestCase):
    def test_the_pictures_without_firmware_need_no_console(self):
        args = tool.arguments(["--only", "test-picture", "--only", "menu-bar"])
        self.assertIsNone(args.console)

    def test_the_other_pictures_need_a_console(self):
        for argv in ([], ["--only", "test-picture", "--only", "colors"]):
            errors = io.StringIO()
            with self.assertRaises(SystemExit), contextlib.redirect_stderr(errors):
                tool.arguments(argv)
            self.assertIn("--console is necessary for colors", errors.getvalue())


if __name__ == "__main__":
    unittest.main()
