"""Tests for depths.py, and for the run "depths" with models of the graphics memory."""

import contextlib
import io
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import depths
import measurement

HERE = Path(__file__).resolve().parent
SOURCES = ["test_depths_ge.c", "depths.c", "order.c", "list.c", "file.c"]
ALL_READS, TIME_IS_OVER, GE_STOPPED, WIDTH_IS_WRONG = range(4)
# The first call, five widths, the usual width and the first call of the restore.
RESTORE_CALL = 1 + 5 + 1
RULE, SIMPLE_DEPTHS, SIMPLE_RANGES, SIMPLE_PALETTE = range(4)
ALL_LISTS = 5 * 2 + 2 + 8 + 4 + 4
FILE_SIZE = 434_960


def is_accepted(data):
    with contextlib.redirect_stdout(io.StringIO()):
        return depths.report(measurement.read(data))


def outcome(data):
    return depths.words(measurement.read(data), "RESULT")[0]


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

    def assert_outcome(self, result, expected):
        """The model stops with 2 if the outcome does not agree with the width of the console."""
        self.assertEqual((result.returncode, result.stderr), (0, b""))
        self.assertTrue(measurement.read(result.stdout).is_complete)
        self.assertEqual(outcome(result.stdout), expected)

    def test_a_ge_that_stops_gives_the_complete_reads_and_the_old_width(self):
        missing = {0: "PLACES", 5: "PLACES", 11: "FORMAT", 13: "COPY", ALL_LISTS - 1: "PALETTE"}
        for lists, section in missing.items():
            with self.subTest(lists):
                result = self.run_model(RULE, lists)
                self.assert_outcome(result, GE_STOPPED)
                changed, not_measured = different(result.stdout)
                self.assertEqual(changed, set())
                self.assertIn(section, not_measured)
                self.assertFalse(is_accepted(result.stdout))

    def test_no_draw_starts_after_the_time_limit(self):
        result = self.run_model(RULE, -1, 1_100_000)
        self.assert_outcome(result, TIME_IS_OVER)
        found = measurement.read(result.stdout)
        self.assertEqual(depths.words(found, "RESULT")[1], 19 * 1_100_000)
        self.assertEqual(len(depths.words(found, "COPY")), 7 * depths.PARTS)
        self.assertEqual(depths.words(found, "TEXTURE"), [])
        self.assertEqual(different(result.stdout)[0], set())

    def test_the_run_has_so_many_lists(self):
        self.assert_outcome(self.run_model(RULE, ALL_LISTS), ALL_READS)
        self.assert_outcome(self.run_model(RULE, ALL_LISTS - 1), GE_STOPPED)

    def test_the_program_restores_the_width_again_if_it_fails(self):
        cases = {1: ALL_READS, 2: WIDTH_IS_WRONG}
        for refused, expected in cases.items():
            with self.subTest(refused):
                result = self.run_model(RULE, -1, 1000, RESTORE_CALL, refused)
                self.assert_outcome(result, expected)
                self.assertEqual(different(result.stdout), (set(), set()))

    def test_a_ge_that_stops_can_also_refuse_the_old_width(self):
        """The restart of the console is the more important message."""
        result = self.run_model(RULE, 0, 1000, 2, 2)
        self.assert_outcome(result, WIDTH_IS_WRONG)

    def test_a_refused_width_ends_the_measurement(self):
        for call in (0, 3):
            with self.subTest(call):
                self.assert_outcome(self.run_model(RULE, -1, 1000, call, 1), GE_STOPPED)

    def test_the_command_of_the_owner_reads_the_file(self):
        """The option -I removes the folder of the program from the search path."""
        reader = Path(__file__).resolve().parent / "depths.py"
        with tempfile.NamedTemporaryFile() as file:
            file.write(self.rule.stdout)
            file.flush()
            result = subprocess.run([sys.executable, "-I", reader, file.name], capture_output=True)
        self.assertEqual((result.returncode, result.stderr), (0, b""))
        self.assertTrue(result.stdout.endswith(b"\ncomplete\n"))

    def test_the_reader_tells_each_outcome(self):
        texts = {(-1, 1000): "all reads", (-1, 1_100_000): "TIME WAS OVER", (3, 1000): "GE STOPPED",
                 (-1, 1000, RESTORE_CALL, 2): "Restart the console"}
        for arguments, text in texts.items():
            result = self.run_model(RULE, *arguments)
            self.assertIn(text, depths.describe_result(measurement.read(result.stdout)))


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
