"""Tests for depths.py, and for the run "depths" with models of the graphics memory."""

import contextlib
import io
import subprocess
import tempfile
import unittest
from pathlib import Path

import depths
import measurement

HERE = Path(__file__).resolve().parent
SOURCES = ["test_depths_ge.c", "depths.c", "order.c", "list.c", "file.c"]
RULE, SIMPLE_DEPTHS, SIMPLE_RANGES, SIMPLE_PALETTE = range(4)
ALL_LISTS = 5 * 2 + 2 + 8 + 4 + 4
FILE_SIZE = 434_924


def is_accepted(data):
    with contextlib.redirect_stdout(io.StringIO()):
        return depths.report(measurement.read(data))


def different(data):
    """The sections with a difference, and those with a missing read."""
    results = list(depths.compare(measurement.read(data)))
    changed = {read.section for read, count in results if count}
    return changed, {read.section for read, count in results if count is None}


class ModelTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.folder = tempfile.TemporaryDirectory()
        cls.program = Path(cls.folder.name) / "model"
        flags = ["-no-pie", "-O2", "-Wall", "-Wextra", "-Werror", f"-I{HERE}"]
        sources = [HERE / name for name in SOURCES]
        subprocess.run(["cc", *flags, *sources, "-lm", "-o", cls.program], check=True)
        cls.rule = cls.run_model(RULE)

    @classmethod
    def tearDownClass(cls):
        cls.folder.cleanup()

    @classmethod
    def run_model(cls, *arguments):
        words = [str(argument) for argument in arguments]
        return subprocess.run([cls.program, *words], capture_output=True, timeout=60)

    def test_the_model_with_the_rule_is_accepted(self):
        self.assertEqual((self.rule.returncode, self.rule.stderr), (0, b""))
        self.assertEqual(len(self.rule.stdout), FILE_SIZE)
        self.assertEqual(different(self.rule.stdout), (set(), set()))
        self.assertTrue(is_accepted(self.rule.stdout))

    def test_a_model_without_a_special_sequence_is_refused(self):
        cases = {
            SIMPLE_DEPTHS: {"PLACES", "RANGES", "FORMAT"},
            SIMPLE_RANGES: {"RANGES", "COPY", "TEXTURE", "PALETTE"},
            SIMPLE_PALETTE: {"PALETTE"},
        }
        for model, sections in cases.items():
            with self.subTest(model):
                result = self.run_model(model)
                self.assertEqual((result.returncode, result.stderr), (0, b""))
                self.assertEqual(different(result.stdout), (sections, set()))
                self.assertFalse(is_accepted(result.stdout))

    def test_a_ge_that_stops_gives_the_complete_reads_and_the_old_width(self):
        """The model stops with 2 if the console does not have its old width."""
        missing = {0: "PLACES", 5: "PLACES", 11: "FORMAT", 13: "COPY", ALL_LISTS - 1: "PALETTE"}
        for lists, section in missing.items():
            with self.subTest(lists):
                result = self.run_model(RULE, lists)
                self.assertEqual((result.returncode, result.stderr), (1, b""))
                changed, not_measured = different(result.stdout)
                self.assertEqual(changed, set())
                self.assertIn(section, not_measured)
                self.assertFalse(is_accepted(result.stdout))

    def test_no_draw_starts_after_the_time_limit(self):
        result = self.run_model(RULE, -1, 100_000)
        self.assertEqual((result.returncode, result.stderr), (1, b""))
        sections = {s.name: len(s.records) for s in measurement.read(result.stdout).sections}
        self.assertEqual(sections["PLACES"], 8 * depths.PARTS)
        self.assertEqual(sections["FORMAT"], 0)

    def test_the_run_has_so_many_lists(self):
        self.assertEqual(self.run_model(RULE, ALL_LISTS).returncode, 0)
        self.assertEqual(self.run_model(RULE, ALL_LISTS - 1).returncode, 1)


class RuleTest(unittest.TestCase):
    """The values are in docs/hardware/graphics-memory.md."""

    def test_the_places_of_the_page(self):
        offsets = [0, 0x20, 0x40, 0x200, 0x400]
        cases = {
            (1, 0): [0x600, 0x620, 0x640, 0x400, 0x200],
            (3, 0): [0x600, 0x620, 0x640, 0x200, 0x400],
            (1, 0x400): [0x2040, 0x2060, 0x2000, 0x2240, 0x2440],
            (3, 0x400): [0x2040, 0x2000, 0x20C0, 0x2060, 0x2440],
        }
        for (number, width), expected in cases.items():
            found = [depths.place(number, at, width) for at in offsets]
            self.assertEqual(found, expected)

    def test_the_formats_have_different_sequences(self):
        """If they were equal, the section FORMAT could not show a difference."""
        passes = depths.predicted_passes().records
        self.assertEqual(set(passes), {0, 0xFFFF})


if __name__ == "__main__":
    unittest.main()
