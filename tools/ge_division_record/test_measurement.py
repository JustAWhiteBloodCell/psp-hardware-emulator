"""Tests for measurement.py, and for the program with a model of the GE. All results are invented."""

import subprocess
import tempfile
import unittest
from pathlib import Path

import measurement
from measurement import DamagedFile, exact_reciprocal

HERE = Path(__file__).resolve().parent
SOURCES = ["test_ge.c", "record.c", "order.c", "list.c", "file.c"]


def differences(section):
    return measurement.differences(section, exact_reciprocal)


class ModelTest(unittest.TestCase):
    """The model draws the lists of the program, so an error in a list gives a difference."""

    @classmethod
    def setUpClass(cls):
        cls.folder = tempfile.TemporaryDirectory()
        cls.program = Path(cls.folder.name) / "model"
        flags = ["-no-pie", "-O2", "-Wall", "-Wextra", "-Werror", f"-I{HERE}"]
        sources = [HERE / name for name in SOURCES]
        subprocess.run(["cc", *flags, *sources, "-lm", "-o", cls.program], check=True)
        cls.short = cls.run_model("short").stdout

    @classmethod
    def tearDownClass(cls):
        cls.folder.cleanup()

    @classmethod
    def run_model(cls, *arguments):
        return subprocess.run([cls.program, *arguments], capture_output=True, timeout=60)

    def sections(self, data):
        return {section.name: section for section in measurement.read(data).sections}

    def assert_equal_to_the_prediction(self, data, sizes):
        self.assertTrue(measurement.read(data).is_complete)
        sections = self.sections(data)
        self.assertTrue(measurement.has_usual_order(sections.pop("ORDER")))
        self.assertEqual({name: len(s.records) for name, s in sections.items()}, sizes)
        for name, section in sections.items():
            with self.subTest(name):
                self.assertEqual(differences(section), {0: sizes[name]})

    def sizes(self, share):
        depths = ["W 2^0", "W 2^1", "W 2^-1", "W 2^7", "W 2^-12", "HALF", "NEGATIVE Z", "CENTER"]
        sizes = dict.fromkeys(depths, 32768 // share)
        sizes["PRODUCT"] = 8192 // share
        sizes.update(dict.fromkeys(["X", "Y", "X CENTER", "Y CENTER"], 2048 // share))
        sizes.update({"NEW CORNER": 1024 // share, "NEGATIVE W": 512 // share})
        return sizes

    def test_the_short_run_gives_the_prediction(self):
        self.assert_equal_to_the_prediction(self.short, self.sizes(16))

    def test_the_full_run_gives_the_prediction(self):
        self.assert_equal_to_the_prediction(self.run_model("full").stdout, self.sizes(1))

    def test_a_ge_that_stops_gives_a_file_that_is_not_complete(self):
        for lists in (0, 1, 9, 12):
            with self.subTest(lists):
                result = self.run_model("short", str(lists))
                self.assertEqual(result.returncode, 1)
                self.assertFalse(measurement.read(result.stdout).is_complete)

    def test_a_short_file_keeps_its_first_sections(self):
        found = measurement.read(self.short[:-100])
        self.assertFalse(found.is_complete)
        self.assertEqual(found.sections[0].name, "ORDER")

    def test_a_changed_byte_is_an_error(self):
        data = bytearray(self.short)
        data[200] ^= 1
        with self.assertRaises(DamagedFile):
            measurement.read(bytes(data))

    def test_a_different_file_is_an_error(self):
        with self.assertRaises(DamagedFile):
            measurement.read(b"VFPUREC\0")

    def test_a_step_changes_the_difference_by_one(self):
        """One more pixel in one of the 16 lines is one step of 1/16 pixel."""
        sections = self.sections(self.short)
        point = list(sections["X"].records[0])
        find = measurement.position_difference
        lines = [point[5 + i // 2] >> i % 2 * 16 & 0xFFFF for i in range(16)]
        # The first line in the next pixel is one step too late.
        moved = lines.index(0x100, lines.index(0x80)) - 1 if 0x80 in lines else 15
        for new, expected in ((lines[moved] << 1, 1), (0, None), (lines[moved] * 3, None)):
            changed = lines[:moved] + [new] + lines[moved + 1:]
            words = [changed[i] | changed[i + 1] << 16 for i in range(0, 16, 2)]
            self.assertEqual(find(point[:5] + words, exact_reciprocal), expected)
        edge = list(sections["NEW CORNER"].records[0])
        longer = edge[:8] + [edge[8] << 1 | 1] + edge[9:]
        self.assertEqual(measurement.edge_difference(longer, exact_reciprocal), 1)
        hole = edge[:8] + [edge[8] & ~2] + edge[9:]
        self.assertIsNone(measurement.edge_difference(hole, exact_reciprocal))


class NumberTest(unittest.TestCase):
    def test_a_number_has_16_bits(self):
        bit = 2.0 ** -15
        self.assertEqual(measurement.shorten(1 + bit * 1.75), 1 + bit)
        self.assertEqual(measurement.shorten(-1 - bit * 1.75), -1 - bit)
        self.assertEqual(measurement.shorten(0.0), 0.0)

    def test_a_sum_has_the_last_bit_of_the_larger_number(self):
        self.assertEqual(measurement.add(2048.0, 15 / 256), 2048.0)
        self.assertEqual(measurement.add(2048.0, -17 / 256), 2048.0 - 1 / 16)

    def test_a_table_has_128_lines(self):
        flat = "ivec2(131072, 0), " * 128
        reciprocal = measurement.table_reciprocal(flat)
        self.assertEqual((reciprocal(1.5), reciprocal(-4.0)), (1.0, -0.25))
        with self.assertRaises(DamagedFile):
            measurement.table_reciprocal("ivec2(1, 2)")


if __name__ == "__main__":
    unittest.main()
