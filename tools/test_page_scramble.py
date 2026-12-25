#!/usr/bin/env python3
"""Tests for page_scramble.py. The seeds and the pages are invented."""
import struct
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import page_scramble as tool

SEED = 0x00200000
PAGE = struct.pack("<128I", *range(1, 129))


def words(data):
    return struct.unpack("<128I", data)


class ScrambleTest(unittest.TestCase):
    def test_the_first_words_agree_with_a_calculation_by_hand(self):
        # The turned seed is 1, and page 1 has no offset. Page 1 turned by 17 bits is 0x8000.
        # Thus the first sum is 0x8000 ^ 7 = 0x8007.
        found = words(tool.scramble(PAGE, SEED, 1))
        self.assertEqual(found[0], 0x8007 + 1)
        self.assertEqual(found[1], 0x8008 + 2)
        self.assertEqual(found[2], (0x8008 ^ 2) + 3)
        self.assertEqual(found[3], (0x800A - 3) + 4)
        # Then the sum is 0x8007 + 4 + 1 = 0x800C, with its bits in the reverse sequence.
        self.assertEqual(found[4], 0x30010000 + 5)

    def test_the_page_number_moves_the_start(self):
        found = words(tool.scramble(PAGE, SEED, 0))
        self.assertEqual(found[4], 7 + 1)
        found = words(tool.scramble(PAGE, SEED, 30))
        self.assertEqual(found[31 * 4], ((30 << 15) ^ 7) + 1)

    def test_the_seed_0_changes_nothing(self):
        self.assertEqual(tool.scramble(PAGE, 0, 5), PAGE)
        self.assertEqual(tool.descramble(PAGE, 0, 5), PAGE)

    def test_the_reverse_gives_the_page_back(self):
        for seed, page in ((SEED, 0), (0xFFFFFFFF, 0xFFFF), (0x89ABCDEF, 0x860)):
            hidden = tool.scramble(PAGE, seed, page)
            self.assertNotEqual(hidden, PAGE)
            self.assertEqual(tool.descramble(hidden, seed, page), PAGE)


class SeedTest(unittest.TestCase):
    def test_the_first_block_has_a_different_seed(self):
        self.assertEqual(tool.page_seed(0, 0), 0x56788888)
        self.assertEqual(tool.page_seed(0, 1), tool.page_seed(0, 0x5FE))
        self.assertNotEqual(tool.page_seed(0, 0), tool.page_seed(0, 1))

    def test_each_partition_has_its_own_seeds(self):
        # The high word of the fuse ID is 0x1234. It turns left by 4 or 6, or right by 6.
        self.assertEqual(tool.page_seed(2, 0), 0x56789ABC ^ 0x12340)
        self.assertEqual(tool.page_seed(3, 0), 0x56789ABC ^ 0x48D00)
        self.assertEqual(tool.page_seed(2, 1), 0x56789ABC ^ 0xD0000048 ^ 0x556D81FE)
        self.assertEqual(tool.page_seed(3, 1), 0x3C22812A)

    def test_flash1_has_no_seed(self):
        self.assertEqual((tool.page_seed(1, 0), tool.page_seed(1, 1)), (0, 0))

    def test_the_fuse_id_is_that_of_the_emulator(self):
        source = Path(__file__).resolve().parent.parent / "crates/psp-core/src/system_registers.rs"
        text = source.read_text().replace("_", "")
        self.assertIn(f"ARTIFICIALFUSEID: u64 = 0x{tool.FUSE_ID:016X};", text)


class VersionTest(unittest.TestCase):
    def test_only_files_from_3_00_need_it(self):
        for version, expected in (("1.50", False), ("2.50", False), ("2.82", False),
                                  ("3.00", True), ("6.61", True)):
            files = {"vsh/etc/version.txt": f"release:{version}:".encode()}
            self.assertEqual(tool.is_necessary(files), expected, version)
        self.assertFalse(tool.is_necessary({"kd/a.prx": b""}))


if __name__ == "__main__":
    unittest.main()
