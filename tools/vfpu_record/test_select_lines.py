#!/usr/bin/env python3
"""Tests for select_lines.py. All results here are invented."""
import unittest

import select_lines as tool
from recording import CASE, RANDOM, SPREAD, Section

ORDER = 0xE4
ONE, NAN, INFINITY, SMALL = 0x3F800000, 0x7F800001, 0x7F800000, 0x00000001


def section(name, kind, values, inputs=1, prefixes=(ORDER, ORDER, 0), cases=(), base=0, mask=0, word=7):
    outputs = 4 if inputs == 4 else 1
    return Section(name, word, kind, base, mask, len(values) // outputs, inputs, outputs, prefixes,
                   0, cases, values)


class Fixed(Section):
    """The operands of a pair are in `cases`, so a test can select them."""

    def operands(self, index):
        return self.cases[index]


def pairs(name, operands, values):
    return Fixed(name, 7, RANDOM, 0, 0, len(values), 2, 1, (ORDER, ORDER, 0), 0, operands, values)


def indices(*sections):
    return [line.index for line in tool.select(sections)]


class SelectTest(unittest.TestCase):
    def test_takes_the_edge_values_and_not_the_sections_for_the_tables(self):
        cases = section("vrcp.s", CASE, [1, 2, 3], cases=[0, 0x3E800000, NAN])
        self.assertEqual(indices(cases, section("vrcp.s", SPREAD, [4])), [0, 2])

    def test_takes_one_random_line_of_a_function(self):
        self.assertEqual(indices(section("vrcp.s", RANDOM, [4, 5])), [0])

    def test_takes_one_line_of_each_class_of_two_operands(self):
        operands = [(ONE, ONE)] * 5 + [(NAN, ONE), (SMALL, ONE), (0x7F7FFFFF, 0x7F7FFFFF),
                    (ONE, 0x33000001), (ONE, ONE)]
        values = [0x40000000] * 5 + [NAN, ONE, INFINITY, 0x3F800001, 0x40000000]
        self.assertEqual(indices(pairs("vadd.s", operands, values)), [0, 1, 2, 3, 5, 6, 7, 8])

    def test_finds_a_result_that_became_zero(self):
        operands = [(ONE, ONE), (0x00800000, 0x00800000)]
        self.assertEqual(indices(pairs("vmul.s", operands, [ONE, 0])), [0, 1])

    def test_takes_a_line_in_which_the_prefix_changes_the_result(self):
        plain = section("vmov.q", RANDOM, [1, 2, 3, 4, 5, 6, 7, 8], 4)
        other = section("vmov.q", RANDOM, [1, 2, 3, 4, 5, 6, 7, 9], 4, (ORDER, 0x1B, 0))
        same = section("vmov.q", RANDOM, [1, 2, 3, 4, 5, 6, 7, 8], 4, (ORDER, 0x200E4, 0))
        self.assertEqual(indices(plain, other, same), [0, 1, 0])

    def test_the_prefix_t_of_two_instructions_is_the_last_group(self):
        lines = tool.select([section("vcrsp.t", RANDOM, [1], 20, (ORDER, 0x1B, 0)),
                             section("vlgb.s", RANDOM, [1])])
        self.assertEqual([line.group for line in lines], ["vlgb", "prefix-t"])


class TextTest(unittest.TestCase):
    def test_a_group_has_its_lines_and_one_function_for_equal_instructions(self):
        sections = [section("vrcp.s", CASE, [1, 2], cases=[0, NAN], word=0xD0100008),
                    section("vrcp.s", RANDOM, [5], base=0x38000000, mask=0x87FFFFFF, word=0xD0100008)]
        text = tool.text(tool.select(sections))
        self.assertEqual(text.count("\nRUN("), 1)
        self.assertIn("GROUP(\"vrcp\", 0, 3)\n", text)
        self.assertIn("LINE(0, 0x7F800001, 0x00000000, 0, 1, 0x00000002)\n", text)
        self.assertIn("LINE(0, 0x38000000, 0x87FFFFFF, 0, 1, 0x00000005)\n", text)


if __name__ == "__main__":
    unittest.main()
