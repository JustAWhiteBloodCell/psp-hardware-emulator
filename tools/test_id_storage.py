#!/usr/bin/env python3
"""Tests for id_storage.py. All leaves are invented."""
import struct
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import id_storage as tool
from ipl_image import ImageError, page_ecc, spare_ecc

RAW_PAGE = 528
FIRST_PAGE = 1536


def leaf(number):
    return struct.pack("<H", number + 1) * 256


def dump(sectors):
    """A dump of 320 sectors. An absent leaf repeats the sector before it."""
    content, found = bytes(512), []
    for number in range(320):
        content = sectors.get(number, content)
        found.append(content)
    return b"".join(found)


def empty_image():
    return bytearray(b"\xff" * (2048 * 32 * RAW_PAGE))


def page(image, number):
    at = (FIRST_PAGE + number) * RAW_PAGE
    return bytes(image[at:at + 512]), bytes(image[at + 512:at + RAW_PAGE])


class DumpTest(unittest.TestCase):
    def test_the_sector_number_is_the_leaf_number(self):
        leaves = {4: leaf(4), 5: leaf(5), 0x100: leaf(0x100)}
        self.assertEqual(tool.read_dump(dump(leaves)), leaves)

    def test_a_leaf_of_zeros_after_data_is_a_leaf(self):
        leaves = {4: leaf(4), 9: bytes(512)}
        self.assertEqual(tool.read_dump(dump(leaves)), leaves)

    def test_refuses_an_incorrect_size_and_a_dump_with_no_leaf(self):
        for data in (b"", bytes(319 * 512), bytes(320 * 512 + 1)):
            with self.assertRaisesRegex(ImageError, "163840"):
                tool.read_dump(data)
        with self.assertRaisesRegex(ImageError, "no leaves"):
            tool.read_dump(bytes(320 * 512))


class StorageTest(unittest.TestCase):
    def setUp(self):
        self.leaves = {number: leaf(number) for number in (4, 5, 6, *range(0x100, 0x13F))}
        self.image = empty_image()
        tool.add_storage(self.image, self.leaves)

    def test_the_first_two_pages_are_the_index(self):
        index = page(self.image, 0)[0] + page(self.image, 1)[0]
        numbers = struct.unpack("<512H", index)
        self.assertEqual(numbers[:32], (0xFFF5,) * 32)
        self.assertEqual(numbers[32:32 + len(self.leaves)], tuple(self.leaves))
        self.assertEqual(set(numbers[32 + len(self.leaves):]), {0xFFFF})

    def test_the_index_pages_have_the_mark_and_a_correct_ecc(self):
        for number in (0, 1):
            spare = page(self.image, number)[1]
            self.assertEqual(spare[4:12], bytes.fromhex("ffff73010101ffff"))
            self.assertEqual(struct.unpack_from("<H", spare, 12)[0],
                             0xF000 | spare_ecc(spare[4:12]))

    def test_the_index_gives_the_page_of_each_leaf(self):
        for at, (number, content) in enumerate(self.leaves.items(), 32):
            data, spare = page(self.image, at)
            self.assertEqual(data, content, number)
            self.assertEqual(spare, page_ecc(data) + b"\xff" * 8 + b"\x00\xf0\xff\xff")

    def test_all_other_pages_stay_empty(self):
        used = {FIRST_PAGE, FIRST_PAGE + 1}
        used |= {FIRST_PAGE + 32 + at for at in range(len(self.leaves))}
        for number in range(2048 * 32):
            if number not in used:
                at = number * RAW_PAGE
                self.assertEqual(self.image[at:at + RAW_PAGE], b"\xff" * RAW_PAGE)

    def test_reads_the_leaves_back(self):
        self.assertEqual(tool.read_storage(self.image), self.leaves)
        self.assertEqual(tool.read_storage(empty_image()), {})

    def test_the_index_can_have_each_page_ecc(self):
        for ecc in (b"\xff" * 4, b"\1\2\3\0"):
            at = FIRST_PAGE * RAW_PAGE + 512
            self.image[at:at + 4] = ecc
            self.assertEqual(tool.read_storage(self.image), self.leaves)

    def test_an_incorrect_mark_is_an_error(self):
        self.image[FIRST_PAGE * RAW_PAGE + 512 + 6] = 0
        with self.assertRaisesRegex(ImageError, "index"):
            tool.read_storage(self.image)

    def test_refuses_more_leaves_than_pages(self):
        tool.add_storage(empty_image(), {number: leaf(number) for number in range(480)})
        with self.assertRaisesRegex(ImageError, "480"):
            tool.add_storage(empty_image(), {number: leaf(number) for number in range(481)})


if __name__ == "__main__":
    unittest.main()
