#!/usr/bin/env python3
"""Tests for page_scramble.py. The seeds and the pages are invented."""
import struct
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import page_scramble as tool
from ipl_image import ImageError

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


def files_of(version):
    return {"vsh/etc/version.txt": f"release:{version}:".encode()}


def seed(version, partition, block):
    return tool.page_seed(tool.rule_for(files_of(version)), partition, block)


class SeedTest(unittest.TestCase):
    def test_the_first_block_has_the_same_seed_in_each_version(self):
        # The high word of the fuse ID is 0x1234. It turns left by 0, 4 or 6.
        for version in ("3.00", "3.52", "5.50", "6.61"):
            self.assertEqual(seed(version, 0, 0), 0x56789ABC ^ 0x1234)
            self.assertEqual(seed(version, 2, 0), 0x56789ABC ^ 0x12340)
            self.assertEqual(seed(version, 3, 0), 0x56789ABC ^ 0x48D00)

    def test_all_other_blocks_have_one_seed(self):
        self.assertEqual(seed("6.61", 0, 1), seed("6.61", 0, 0x5FE))
        self.assertNotEqual(seed("6.61", 0, 0), seed("6.61", 0, 1))

    def test_each_version_has_the_constant_of_its_driver(self):
        """With the constant of 6.61, 3.52 could not read flash0 and stopped."""
        for versions, constant in (
                (("3.00", "3.03"), 0xFBFC21B8), (("3.10", "3.11"), 0xFE4E483D),
                (("3.30", "3.40"), 0x9B9D2561), (("3.50", "3.51", "3.52"), 0xDF6238BA),
                (("5.50",), 0x9232CA96), (("6.00", "6.10", "6.20"), 0xCCB8E98B), (("6.60", "6.61"), 0x556D81FE)):
            for version in versions:
                self.assertEqual(seed(version, 0, 1), 0x56788888 ^ constant, version)

    def test_the_fuse_id_turns_left_then_right_by_2_and_then_right_by_3(self):
        self.assertEqual(seed("3.52", 2, 1), 0x56789ABC ^ 0x12340 ^ 0xDF6238BA)
        self.assertEqual(seed("5.50", 2, 1), 0x56789ABC ^ 0x40000123 ^ 0x9232CA96)
        self.assertEqual(seed("6.61", 2, 1), 0x56789ABC ^ 0xD0000048 ^ 0x556D81FE)

    def test_flash3_has_its_own_constant_from_3_50(self):
        self.assertEqual(seed("3.40", 3, 1), 0x56789ABC ^ 0x48D00 ^ 0x9B9D2561)
        for version in ("3.50", "5.50", "6.20", "6.61"):
            self.assertEqual(seed(version, 3, 1), 0x3C22812A)

    def test_flash1_has_no_seed(self):
        self.assertEqual((seed("6.61", 1, 0), seed("6.61", 1, 1)), (0, 0))

    def test_the_fuse_id_is_that_of_the_emulator(self):
        source = Path(__file__).resolve().parent.parent / "crates/psp-core/src/system_registers.rs"
        text = source.read_text().replace("_", "")
        self.assertIn(f"ARTIFICIALFUSEID: u64 = 0x{tool.FUSE_ID:016X};", text)


class VersionTest(unittest.TestCase):
    def test_files_before_3_00_have_no_rule(self):
        for files in (files_of("1.50"), files_of("2.50"), files_of("2.82"), {"kd/a.prx": b""}):
            self.assertIsNone(tool.rule_for(files))

    def test_refuses_a_version_with_an_unknown_rule(self):
        for version in ("3.20", "3.71", "5.03", "5.51", "6.39", "6.70"):
            with self.assertRaisesRegex(ImageError, version):
                tool.rule_for(files_of(version))


if __name__ == "__main__":
    unittest.main()
