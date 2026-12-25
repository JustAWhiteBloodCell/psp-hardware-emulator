#!/usr/bin/env python3
"""Tests for region_leaves.py."""
import struct
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import region_leaves as tool
from ipl_image import ImageError

TABLE = 0x8C


def read_table(leaves):
    """Read the pairs with the calculation of the 1.50 driver."""
    data = b"".join(leaves[number] for number in range(0x102, 0x107))
    count, = struct.unpack_from("<I", data, TABLE)
    pairs = [struct.unpack_from("<II", data, TABLE + 36 + at * 8) for at in range(count * 5 // 6)]
    size = 52 + count * 20
    return pairs, data[TABLE + 36 + len(pairs) * 8:TABLE + size], data[TABLE + size:]


class LeavesTest(unittest.TestCase):
    def test_makes_the_five_leaves_and_their_backups(self):
        leaves = tool.make_leaves([0x0F])
        self.assertEqual(list(leaves), [*range(0x102, 0x107), *range(0x122, 0x127)])
        self.assertEqual({len(leaf) for leaf in leaves.values()}, {512})
        for number in range(0x102, 0x107):
            self.assertEqual(leaves[number], leaves[number + 0x20])

    def test_the_table_has_each_code_and_the_last_pair(self):
        pairs, values, rest = read_table(tool.make_leaves([0x0F, 0x1000001F]))
        self.assertEqual(pairs, [(0, 0), (0x0F, 1 << 31), (0x1000001F, 1 << 31), (1, 0), (0, 0)])
        self.assertEqual(values, bytes(5 * 16 + 16))
        self.assertEqual(rest, bytes(len(rest)))

    def test_the_table_continues_in_the_next_leaf(self):
        codes = list(range(2, 60))
        pairs, _, _ = read_table(tool.make_leaves(codes))
        self.assertEqual(pairs[1:60], [*((code, 1 << 31) for code in codes), (1, 0)])
        self.assertEqual(len(pairs) % 5, 0)

    def test_the_bytes_before_the_table_are_not_a_certificate(self):
        self.assertEqual(tool.make_leaves([0x0F])[0x102][:TABLE], bytes(TABLE))

    def test_the_usual_codes_have_the_sixteen_codes_of_three_groups(self):
        self.assertEqual(len(tool.CODES), 16)
        self.assertEqual({code >> 28 for code in tool.CODES}, {0, 1, 2})

    def test_refuses_codes_that_do_not_go_into_a_table(self):
        for codes in ([], [0], [1], [1 << 32], [-1], [2, 2]):
            with self.assertRaisesRegex(ImageError, "region code"):
                tool.make_leaves(codes)
        with self.assertRaisesRegex(ImageError, "too many"):
            tool.make_leaves(list(range(2, 200)))


if __name__ == "__main__":
    unittest.main()
