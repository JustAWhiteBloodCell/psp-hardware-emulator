#!/usr/bin/env python3
"""Tests the dump on the host, with an invented boot ROM and stick. See docs/rom-dump.md#tests."""
import struct
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
BUILD = HERE.parent / "build"
sys.path[:0] = [str(HERE), str(HERE.parents[2] / "tools")]
import rom_dump_stick as tool
import stick_files
from stick_files import FIRST, SECTOR

ROM = bytes((at * 5 + at // 256) % 256 for at in range(0x1000))
COPIES = list(range(1, 33))
# The first report has error 6 for the case that the console stops in the test of the ROM.
START = [0, 0]
COMPLETE = [0, *START, *COPIES, 0]


class HostTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(dir=BUILD)
        self.addCleanup(temporary.cleanup)
        self.top = Path(temporary.name)
        self.rom, self.stick = self.top / "rom.bin", self.top / "stick.img"
        self.rom.write_bytes(ROM)
        self.make(tool.empty_dump())

    def make(self, dump, **sizes):
        self.form = stick_files.make_stick(self.stick, b"program", dump, **sizes)

    def places(self):
        """Give the sectors of the file, in the sequence of their positions."""
        data = self.stick.read_bytes()
        found = {}
        for at in range(0, len(data), SECTOR):
            if data[at:at + 16] == tool.MAGIC:
                found[struct.unpack_from("<I", data, at + 16)[0]] = at // SECTOR
        return [found[position] for position in sorted(found)]

    def change(self, at, data):
        with self.stick.open("r+b") as file:
            file.seek(at)
            file.write(data)

    def run_dump(self, fault="none"):
        """Give the result, and the position in the file for each write."""
        places = self.places()
        command = [BUILD / "host_dump", fault, self.rom, self.stick]
        result = subprocess.run(command, capture_output=True, text=True, check=True, timeout=60)
        self.assertNotIn("FAULT", result.stdout)
        first, *writes = result.stdout.split()
        return [int(first)] + [places.index(int(at, 16)) for at in writes]

    def read(self):
        data = self.stick.read_bytes()
        return tool.read_sectors(b"".join(data[at * SECTOR:(at + 1) * SECTOR]
                                          for at in self.places()))

    def assert_error(self, run, error):
        with self.assertRaisesRegex(tool.DumpError, f"run {run} is not complete. Error {error}:"):
            self.read()


class DumpTest(HostTest):
    def test_the_file_has_the_boot_rom_and_no_other_sector_changes(self):
        before, places = self.stick.read_bytes(), self.places()
        self.assertEqual(self.run_dump(), COMPLETE)
        self.assertEqual(self.read(), (ROM, 1))
        after = self.stick.read_bytes()
        changed = {at // SECTOR for at in range(0, len(before), SECTOR)
                   if before[at:at + SECTOR] != after[at:at + SECTOR]}
        self.assertEqual(changed, set(places))

    def test_each_size_of_a_cluster(self):
        for sectors in (2, 8, 64):
            self.make(tool.empty_dump(), clusters=100, cluster_sectors=sectors)
            self.assertEqual(self.run_dump(), COMPLETE, sectors)

    def test_a_file_in_many_parts(self):
        places = self.places()
        start = self.form.hidden + self.form.data_start - 2
        for first, second in ((1, 5), (7, 30), (31, 32)):
            stick_files.divide_file(self.stick, self.form, places[first] - start,
                                    places[second] - start)
        self.assertNotEqual(self.places(), places)
        self.assertEqual(self.run_dump(), COMPLETE)
        self.assertEqual(self.read(), (ROM, 1))

    def test_a_sector_number_with_32_bits(self):
        self.assertEqual(self.run_dump("high"), COMPLETE)

    def test_a_second_run_has_a_new_number(self):
        self.run_dump()
        self.rom.write_bytes(ROM[::-1])
        self.assertEqual(self.run_dump(), COMPLETE)
        self.assertEqual(self.read(), (ROM[::-1], 2))

    def test_no_answer_of_the_stick_writes_nothing(self):
        for fault in ("silent", "crc", "never-ready"):
            self.assertEqual(self.run_dump(fault), [2], fault)

    def test_a_refused_sector_is_an_error(self):
        self.assertEqual(self.run_dump("no-read"), [4])
        self.assertEqual(self.run_dump("protected"), [4])
        self.assertEqual(self.run_dump("no-end"), [4, 0])

    def test_a_failure_makes_an_old_dump_not_complete(self):
        self.run_dump()
        self.assertEqual(self.run_dump("no-write"), [4, *START, *COPIES[:4], 0])
        self.assert_error(2, 4)

    def test_different_data_after_a_write_is_an_error(self):
        self.assertEqual(self.run_dump("wrong-write"), [5, *START, *COPIES[:9], 0])
        self.assert_error(1, 5)


class WrongRomTest(HostTest):
    """The file gets the number of the error, and no part of a copy."""

    def assert_refused(self, fault, error):
        self.make(tool.empty_dump())
        self.assertEqual(self.run_dump(fault), [error, 0, 0], fault)
        self.assert_error(1, error)

    def test_two_different_reads(self):
        self.assert_refused("rom-changes", 1)

    def test_the_shared_ram_in_place_of_the_rom(self):
        for fault in ("moved", "mirror", "no-ram"):
            self.assert_refused(fault, 6)

    def test_a_console_that_stops_in_the_test_leaves_error_6(self):
        self.assertEqual(self.run_dump("stops"), [9, 0])
        self.assert_error(1, 6)

    def test_an_old_dump_is_not_complete_after_an_error(self):
        self.run_dump()
        self.assertEqual(self.run_dump("moved"), [6, 0, 0])
        self.assert_error(2, 6)

    def test_a_rom_with_equal_words(self):
        for word in (bytes(4), b"\xff" * 4, b"\x01\x02\x03\x04"):
            self.rom.write_bytes(word * 0x400)
            self.assert_refused("none", 6)


class FileTest(HostTest):
    def test_no_file_writes_nothing(self):
        self.make(None)
        self.assertEqual(self.run_dump(), [3])

    def test_a_file_with_other_data_writes_nothing(self):
        good = tool.empty_dump()
        for wrong in (bytes(len(good)), good[:-1] + b"x", good[SECTOR:] + good[:SECTOR],
                      good[:40] + b"x" + good[41:], good[:-SECTOR], good + bytes(SECTOR), b""):
            self.make(wrong)
            self.assertEqual(self.run_dump(), [3])

    def test_a_folder_with_the_name_of_the_file_writes_nothing(self):
        data = self.stick.read_bytes()
        self.change(data.index(b"DUMP    BIN") + 11, b"\x10")
        self.assertEqual(self.run_dump(), [3])

    def test_a_deleted_file_writes_nothing(self):
        data = self.stick.read_bytes()
        self.change(data.index(b"DUMP    BIN"), b"\xe5")
        self.assertEqual(self.run_dump(), [3])

    def test_a_chain_with_an_error_writes_nothing(self):
        cluster = self.places()[0] - self.form.hidden - self.form.data_start + 2
        entry = (self.form.hidden + self.form.reserved) * SECTOR + cluster * 4
        for number in (0, 1, cluster, 0x0FFFFFF7, 0x0FFFFFFF, 5000):
            self.setUp()
            self.change(entry, struct.pack("<I", number))
            self.assertEqual(self.run_dump(), [3], hex(number))

    def test_a_folder_that_never_ends_writes_nothing(self):
        self.make(None)
        root = (self.form.hidden + self.form.data_start) * SECTOR
        fat = (self.form.hidden + self.form.reserved) * SECTOR
        self.change(root, (b"OTHER   BIN" + bytes(21)) * 16)
        self.change(fat + 8, struct.pack("<I", 2))
        self.assertEqual(self.run_dump(), [3])

    def test_a_different_file_system_writes_nothing(self):
        boot = FIRST * SECTOR
        for at, data in ((510, b"\0\0"), (450, b"\x06"), (450, b"\0"), (boot + 510, b"\0\0"),
                         (boot + 11, b"\0\x08"), (boot + 13, b"\0"), (boot + 22, b"\x01\0")):
            self.setUp()
            self.change(at, data)
            self.assertEqual(self.run_dump(), [3], (at, data))


if __name__ == "__main__":
    unittest.main()
