#!/usr/bin/env python3
"""Tests for partition_table.py. All tables are invented."""
import struct
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import partition_table as tool

TOTAL = 10_000


def head(*entries, second=b""):
    """Each entry has the active mark, the type, the first sector and the number of sectors."""
    table = b"".join(struct.pack("<B3xB3xII", *entry) for entry in entries).ljust(64, b"\0")
    return bytes(0x1BE) + table + b"\x55\xaa" + second.ljust(512, b"\0")


class TableTest(unittest.TestCase):
    def refuse(self, data, text):
        with self.assertRaisesRegex(tool.TableError, text):
            tool.read_table(data, TOTAL)

    def test_gives_the_partitions_in_the_sequence_of_their_sectors(self):
        found = tool.read_table(head((0, 0x0B, 5000, 5000), (0x80, 0x0C, 63, 4937)), TOTAL)
        self.assertEqual(found, [(0x0C, 63, 4937), (0x0B, 5000, 5000)])

    def test_refuses_a_disk_without_a_table(self):
        self.refuse(bytes(1024), "no partition table")
        self.refuse(head((0, 0x0C, 63, 100))[:512], "no partition table")
        self.refuse(head(), "not correct")

    def test_refuses_a_gpt_disk(self):
        self.refuse(head((0, 0xEE, 1, 9999)), "GPT")
        self.refuse(head((0, 0x0C, 63, 100), (0, 0xEE, 1, 62)), "GPT")
        self.refuse(head((0, 0x0C, 63, 100), second=b"EFI PART"), "GPT")

    def test_refuses_a_file_system_at_sector_0(self):
        for at, mark in ((0x36, b"FAT16   "), (0x52, b"FAT32   ")):
            data = bytearray(head((0, 0x0C, 63, 100)))
            data[at:at + len(mark)] = mark
            self.refuse(bytes(data), "starts at sector 0")

    def test_refuses_an_incorrect_table(self):
        for entries in ([(0, 0x0C, 0, 100)], [(0, 0x0C, 63, 0)], [(0, 0x0C, 63, TOTAL)],
                        [(1, 0x0C, 63, 100)], [(0, 0x0C, 63, 100), (0, 0x0C, 162, 100)]):
            self.refuse(head(*entries), "not correct")

    def test_refuses_a_partition_that_no_stick_has(self):
        for kind in (0x00, 0x07, 0x82, 0x83, 0x8E):
            self.refuse(head((0, 0x0C, 63, 100), (0, kind, 200, 100)), "not a FAT one")


if __name__ == "__main__":
    unittest.main()
