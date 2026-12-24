#!/usr/bin/env python3
"""Tests for fat_image.py. All files are invented."""
import struct
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fat_image as tool
from fat_read import read_volume

SECTORS = 49_120
CLUSTER = 16 * 1024
ROOT = 96 * 512
DATA = 128 * 512


def fat_entry(volume, cluster):
    pair, = struct.unpack_from("<H", volume, 32 * 512 + cluster * 3 // 2)
    return pair >> 4 if cluster % 2 else pair & 0xFFF


def entries(volume, at):
    """Give the entries of 32 bytes before the first empty one."""
    found = []
    while volume[at]:
        found.append(volume[at:at + 32])
        at += 32
    return found


def first_cluster(entry):
    return struct.unpack_from("<H", entry, 26)[0]


class BootSectorTest(unittest.TestCase):
    def test_has_the_values_of_the_firmware_format(self):
        volume = tool.make_volume({}, SECTORS, 96)
        self.assertEqual(len(volume), SECTORS * 512)
        self.assertEqual(volume[3:11], b"FATFMT-0")
        fields = struct.unpack_from("<HBHBHHBHHHII", volume, 11)
        self.assertEqual(fields, (512, 32, 32, 2, 512, SECTORS, 0xF8, 32, 32, 64, 96, 0))
        self.assertEqual(volume[38:62], b"\x29\0\0\0\0NO NAME    FAT12   ")
        self.assertEqual(volume[510:512], b"\x55\xaa")

    def test_the_two_fats_are_equal_and_start_with_the_media_byte(self):
        volume = tool.make_volume({"A": b"x"}, SECTORS)
        self.assertEqual(volume[32 * 512:64 * 512], volume[64 * 512:96 * 512])
        self.assertEqual([fat_entry(volume, n) for n in range(4)], [0xFF8, 0xFFF, 0xFFF, 0])


class FileTest(unittest.TestCase):
    def test_a_short_upper_case_name_has_one_entry(self):
        volume = tool.make_volume({"BOOT.TXT": b"hello"}, SECTORS)
        entry, = entries(volume, ROOT)
        self.assertEqual(entry[:12], b"BOOT    TXT\x20")
        self.assertEqual(struct.unpack_from("<HI", entry, 26), (2, 5))
        self.assertEqual(volume[DATA:DATA + 6], b"hello\0")

    def test_a_lower_case_name_has_a_long_name_also(self):
        volume = tool.make_volume({"boot.txt": b""}, SECTORS)
        long, short = entries(volume, ROOT)
        self.assertEqual(short[:11], b"BOOT    TXT")
        self.assertEqual((long[0], long[11], long[12]), (0x41, 0x0F, 0))
        text = (long[1:11] + long[14:26] + long[28:32]).decode("utf-16-le")
        self.assertEqual(text, "boot.txt\0" + "\uffff" * 4)
        self.assertEqual(long[13], checksum_by_definition(b"BOOT    TXT"))

    def test_long_names_get_different_short_names(self):
        names = ("pspbtcnf.txt", "pspbtcnf_game.txt", "pspbtcnf_updater.txt")
        volume = tool.make_volume({name: b"" for name in names}, SECTORS)
        short = [entry[:11] for entry in entries(volume, ROOT) if entry[11] != 0x0F]
        self.assertEqual(short, [b"PSPBTCNFTXT", b"PSPBTC~1TXT", b"PSPBTC~2TXT"])

    def test_the_parts_of_a_long_name_are_in_reverse_sequence(self):
        volume = tool.make_volume({"video_plugin_videotoolbar.rco": b""}, SECTORS)
        self.assertEqual([entry[0] for entry in entries(volume, ROOT)][:3], [0x43, 2, 1])

    def test_a_chain_connects_the_clusters_of_a_file(self):
        volume = tool.make_volume({"A": b"x" * (2 * CLUSTER + 1), "B": b"y"}, SECTORS)
        self.assertEqual([fat_entry(volume, n) for n in range(2, 7)], [3, 4, 0xFFF, 0xFFF, 0])

    def test_an_empty_file_has_no_cluster(self):
        volume = tool.make_volume({"A": b""}, SECTORS)
        self.assertEqual(first_cluster(entries(volume, ROOT)[0]), 0)

    def test_a_folder_refers_to_itself_and_to_its_parent(self):
        volume = tool.make_volume({"KD/RES/A": b"a"}, SECTORS)
        folder, = entries(volume, ROOT)
        self.assertEqual((folder[11], first_cluster(folder), folder[28:]), (0x10, 2, bytes(4)))
        for number, parent in ((2, 0), (3, 2)):
            dot, dots, _ = entries(volume, DATA + (number - 2) * CLUSTER)
            self.assertEqual((dot[:12], first_cluster(dot)), (b".          \x10", number))
            self.assertEqual((dots[:12], first_cluster(dots)), (b"..         \x10", parent))


def checksum_by_definition(name):
    value = 0
    for byte in name:
        value = ((value & 1) * 128 + value // 2 + byte) % 256
    return value


class LimitTest(unittest.TestCase):
    def refuses(self, files, text, sectors=SECTORS):
        with self.assertRaisesRegex(tool.FatError, text):
            tool.make_volume(files, sectors)

    def test_refuses_too_much_data(self):
        self.refuses({"A": bytes(3 * CLUSTER)}, "full", 128 + 2 * 32)
        tool.make_volume({"A": bytes(2 * CLUSTER)}, 128 + 2 * 32)

    def test_refuses_too_many_entries_in_the_root(self):
        tool.make_volume({f"F{n}": b"" for n in range(512)}, SECTORS)
        self.refuses({f"F{n}": b"" for n in range(513)}, "root")

    def test_refuses_names_that_are_not_safe(self):
        for name in ("", "a//b", "../a", "a b", "é", "a:b", "/a", "x" * 256):
            with self.subTest(name):
                self.refuses({name: b""}, "name")

    def test_refuses_names_that_are_different_only_in_case(self):
        self.refuses({"kd/a.prx": b"", "kd/A.prx": b""}, "case")

    def test_refuses_a_file_that_is_also_a_folder(self):
        self.refuses({"a": b"", "a/b": b""}, "folder")

    def test_refuses_a_size_that_is_not_fat12(self):
        self.refuses({}, "FAT12", 128 + 4085 * 32)


class ReadTest(unittest.TestCase):
    def setUp(self):
        many = {f"kd/module_number_{n}.prx": bytes([n % 256]) * n for n in range(300)}
        self.files = {"a.txt": b"", "B": b"x" * CLUSTER, **many, "vsh/etc/version.txt": b"1"}
        self.volume = bytearray(tool.make_volume(self.files, SECTORS))

    def test_reads_all_files_back(self):
        self.assertEqual(read_volume(self.volume), self.files)

    def test_a_changed_byte_is_visible(self):
        self.volume[DATA] ^= 1
        self.assertNotEqual(read_volume(self.volume), self.files)

    def test_a_loop_in_a_chain_is_an_error(self):
        volume = bytearray(tool.make_volume({"A": bytes(2 * CLUSTER)}, SECTORS))
        volume[32 * 512 + 3:32 * 512 + 6] = b"\x03\x20\x00"
        with self.assertRaisesRegex(tool.FatError, "chain"):
            read_volume(volume)

    def test_an_incorrect_long_name_checksum_is_an_error(self):
        self.volume[ROOT + 32 + 13] ^= 1
        with self.assertRaisesRegex(tool.FatError, "long name"):
            read_volume(self.volume)


if __name__ == "__main__":
    unittest.main()
