"""Tests for find_tables.py. All tables here are invented."""

import struct
import unittest

import find_tables
import recording
from recording import FIXED, RANDOM, SPREAD

ROW = (9000000, -30000, -60)


def bits(number):
    return struct.unpack("<I", struct.pack("<f", number))[0]


def result(row, offset):
    start, slope, curve = row
    return ((start + (curve * find_tables.bend(offset) >> 9) << 15) + slope * offset) >> 17


def section(kind, values, base=0x3F800000):
    return recording.Section("vrcp.s", 0, kind, base, 1, len(values), 1, 1, (), 0, [], values)


class PositionTest(unittest.TestCase):
    def test_a_fraction_is_from_1_to_2(self):
        numbers = [0.75, 1.0, 1.5, 2.0]
        positions = [find_tables.fraction(bits(number)) for number in numbers]
        self.assertEqual(positions, [None, 0, 1 << 22, None])

    def test_a_root_has_one_table_from_1_to_4_and_loses_a_bit(self):
        numbers = [0.5, 1.0, 2.0, 3.0, 4.0]
        positions = [find_tables.root(bits(number)) for number in numbers]
        self.assertEqual(positions, [None, 0, 1 << 22, 3 << 21, None])
        self.assertEqual(find_tables.root(0x3F800001), 0)

    def test_a_sine_starts_at_one_quarter_of_a_circle(self):
        self.assertEqual(find_tables.steps(bits(0.25)), 1 << 21)
        self.assertEqual(find_tables.steps_to_one(bits(0.25)), 3 << 21)
        self.assertIsNone(find_tables.steps_to_one(0))


class SegmentTest(unittest.TestCase):
    def test_the_operands_for_the_test_are_not_in_a_segment(self):
        sections = [section(SPREAD, [bits(1.0)]), section(RANDOM, [bits(1.0)] * 9)]
        found = find_tables.segments(sections, find_tables.fraction)
        self.assertEqual(sum(map(len, found)), 1)

    def test_the_unit_is_the_last_bit_that_a_result_uses(self):
        points = [(0, 0xC00000, -23), (1, 0xA00000, -24), (2, 0, -150)]
        self.assertEqual(find_tables.in_units(points), (-3, [(0, 12), (1, 5), (2, 0)]))


class SolutionTest(unittest.TestCase):
    def test_one_operand_of_each_16_gives_exactly_one_row(self):
        points = [(offset, result(ROW, offset)) for offset in range(3, 1 << 16, 16)]
        self.assertEqual(find_tables.solve(points), [ROW])

    def test_a_wrong_result_gives_no_row(self):
        points = [(offset, result(ROW, offset)) for offset in range(3, 1 << 16, 16)]
        points[1000] = (points[1000][0], points[1000][1] + 2)
        self.assertEqual(find_tables.solve(points), [])

    def test_a_table_with_two_solutions_is_an_error(self):
        spread = section(FIXED, [bits(1.0)] * 3, base=0)
        original = find_tables.solve
        find_tables.solve = lambda points: [ROW, ROW]
        self.addCleanup(setattr, find_tables, "solve", original)
        with self.assertRaisesRegex(find_tables.NoTable, "segment 0 has 2 solutions"):
            find_tables.table([spread], find_tables.steps)


class RustTest(unittest.TestCase):
    def test_each_row_is_one_line(self):
        text = find_tables.rust("vrcp", [(1, -2, 3, -22)])
        self.assertIn("//! `vrcp`.", text)
        self.assertIn("\n    segment(1, -2, 3, -22),\n];\n", text)


if __name__ == "__main__":
    unittest.main()
