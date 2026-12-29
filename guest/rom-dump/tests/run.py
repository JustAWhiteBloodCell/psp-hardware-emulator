#!/usr/bin/env python3
"""Start the dump in the emulator, from a NAND image with an invented key. See docs/rom-dump.md#tests."""
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
BUILD = HERE.parent / "build"
sys.path[:0] = [str(HERE), str(REPO / "tools")]
import ipl_blocks
import ipl_image
import rom_dump_stick as tool
import stick_changes
import stick_files

BOOT_ROM = REPO / "bootrom/build/bootrom.bin"
FORM = (BUILD / "ipl.bin").read_bytes()
FIRST_PART, LAST_PART = FORM[:tool.PROGRAM_SIZE], FORM[tool.PROGRAM_SIZE:]
AT = tool.PROGRAM_ADDRESS
RESET_ADDRESS = 0x84070000
# The dump needs less than 2 million steps, and the wait for an absent stick 70 million.
STEPS, STEPS_WITHOUT_STICK = 10_000_000, 100_000_000
DUMP = "TM/ROMDUMP/dump.bin"


def blocks(program, load, entry, second=b"", second_load=0):
    with mock.patch.object(ipl_blocks, "TABLES_ADDRESS", second_load):
        return ipl_blocks.make_blocks(program, load, entry, second)


# See docs/rom-dump.md#form-of-the-program
ENTRIES = {
    "offset 0": blocks(FORM, AT, AT),
    "offset 0x3000": blocks(FORM, AT, AT + 0x3000),
    "the last part at 0x040F0000": blocks(LAST_PART, 0x040F0000, 0x040F0000, FIRST_PART, AT),
    "a different address": blocks(FORM, 0x04000000, 0x04000000),
}


class DumpTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(dir=BUILD)
        self.addCleanup(temporary.cleanup)
        self.top = Path(temporary.name)
        self.stick, self.changes = self.top / "stick.img", self.top / "stick.changes"
        self.make_stick(tool.empty_dump())

    def make_stick(self, dump):
        stick_files.make_stick(self.stick, FORM, dump, stick_files.CORRECT_CLUSTERS)

    def start(self, ipl=ENTRIES["offset 0"], has_stick=True, code=0):
        """Give the text of the emulator."""
        nand, keys = self.top / "nand.bin", self.top / "keys.txt"
        nand.write_bytes(ipl_image.make_image(ipl))
        keys.write_text(ipl_blocks.key_file())
        command = [PROGRAM, "--boot", BOOT_ROM, nand, keys,
                   str(STEPS if has_stick else STEPS_WITHOUT_STICK)]
        if has_stick:
            command += ["--memory-stick", self.stick, "--memory-stick-changes", self.changes]
        result = subprocess.run(command, capture_output=True, text=True, check=False)
        self.assertEqual(result.returncode, code, result.stdout + result.stderr)
        return result.stdout + result.stderr

    def files(self):
        data = stick_changes.apply(self.stick.read_bytes(), self.changes.read_bytes())
        return stick_changes.read_files(data)

    def assert_no_changes(self):
        if self.changes.exists():
            self.assertEqual(self.changes.read_bytes()[0x24:0x28], bytes(4))

    def test_the_dump_is_equal_to_our_boot_rom_for_each_entry(self):
        before = stick_changes.read_files(self.stick.read_bytes())
        for name, ipl in ENTRIES.items():
            with self.subTest(name):
                self.changes.unlink(missing_ok=True)
                self.assertIn("ROM dump: complete", self.start(ipl))
                after = self.files()
                self.assertEqual(tool.read_sectors(after[DUMP]), (BOOT_ROM.read_bytes(), 1))
                self.assertEqual(after | {DUMP: before[DUMP]}, before)

    def test_a_second_run_has_a_new_number(self):
        self.start()
        self.start()
        self.assertEqual(tool.read_sectors(self.files()[DUMP]), (BOOT_ROM.read_bytes(), 2))

    def test_no_stick_is_an_error(self):
        self.assertIn("ROM dump: ERROR 2, no Memory Stick answers", self.start(has_stick=False))

    def test_a_stick_with_no_correct_file_does_not_change(self):
        for dump in (None, bytes(len(tool.empty_dump()))):
            self.make_stick(dump)
            self.changes.unlink(missing_ok=True)
            self.assertIn("ROM dump: ERROR 3, the file for the dump", self.start())
            self.assert_no_changes()

    def test_a_reset_before_the_start_gives_error_6(self):
        ipl = blocks(FORM, AT, RESET_ADDRESS, (BUILD / "reset.bin").read_bytes(), RESET_ADDRESS)
        text = self.start(ipl, code=1)
        # The emulator stops, because nothing is at this address after the reset.
        self.assertIn("0x1fd00000", text.lower())
        self.assertNotIn("ROM dump", text)
        dump = self.files()[DUMP]
        self.assertEqual(dump[tool.SECTOR:], tool.empty_dump()[tool.SECTOR:])
        with self.assertRaisesRegex(tool.DumpError, "Error 6: the boot ROM is not visible"):
            tool.read_sectors(dump)


if __name__ == "__main__":
    PROGRAM = Path(sys.argv.pop(1)).resolve()
    unittest.main()
