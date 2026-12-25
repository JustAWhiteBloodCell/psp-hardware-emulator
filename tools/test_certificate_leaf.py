#!/usr/bin/env python3
"""Tests for certificate_leaf.py."""
import struct
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import certificate_leaf as tool


class LeafTest(unittest.TestCase):
    def test_makes_the_leaf_and_its_backup(self):
        leaves = tool.make_leaves()
        self.assertEqual(list(leaves), [0x100, 0x120])
        self.assertEqual(len(leaves[0x100]), 512)
        self.assertEqual(leaves[0x100], leaves[0x120])

    def test_tells_a_psp_1000_for_north_america(self):
        self.assertEqual(struct.unpack_from(">HHH", tool.make_leaves()[0x100], 0x38 + 2), (1, 4, 1))

    def test_has_no_other_data(self):
        """There is no serial number, no key and no signature."""
        leaf = tool.make_leaves()[0x100]
        self.assertEqual(leaf[:0x3A] + leaf[0x40:], bytes(512 - 6))


if __name__ == "__main__":
    unittest.main()
