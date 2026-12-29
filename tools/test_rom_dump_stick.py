#!/usr/bin/env python3
"""Tests for rom_dump_stick.py. All data is invented."""
import contextlib
import io
import os
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rom_dump_stick as tool

PROGRAM = bytes(range(256)) * 9
ROM = bytes((at * 7 + at // 256) % 251 for at in range(0x1000))
LINE = b'L = "/TM/DC8/ipl.bin";'
OUR_LINE = b'R = "/TM/ROMDUMP/ipl.bin";'


def dump(runs=1, state=1, second=ROM):
    return tool.make_dump(runs, state, ROM + second)


class FormTest(unittest.TestCase):
    def test_the_two_entries_go_to_the_program(self):
        form = tool.make_form(PROGRAM)
        self.assertEqual(len(form), 12_296)
        self.assertEqual(form[:len(PROGRAM)], PROGRAM)
        self.assertEqual(set(form[len(PROGRAM):0x3000]), {0})
        jump, nothing = struct.unpack("<II", form[0x3000:])
        # The CPU takes the high 4 bits from the address of the instruction, and these are equal.
        self.assertEqual((jump >> 26, (jump & 0x3FFFFFF) << 2, nothing), (2, 0x040E0000, 0))

    def test_a_program_with_a_wrong_size_is_an_error(self):
        for program in (b"", bytes(3), bytes(0x3004)):
            with self.assertRaisesRegex(tool.DumpError, "size of the program"):
                tool.make_form(program)

    def test_the_file_in_git_has_this_form(self):
        data = tool.PROGRAM_FILE.read_bytes()
        self.assertEqual(data, tool.make_form(data[:0x3000]))


class StickTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.top = Path(temporary.name)
        patch = mock.patch.dict(os.environ, {"PSP_FIRMWARE_DIR": str(self.top / "firmware")})
        patch.start()
        self.addCleanup(patch.stop)
        self.stick = self.top / "stick"
        self.config = self.stick / "TM/config.txt"
        self.config.parent.mkdir(parents=True)
        self.config.write_bytes(LINE)
        self.out = self.top / "firmware/console/rom.bin"

    def add(self, key="R", answer="ADD"):
        text = io.StringIO()
        with contextlib.redirect_stdout(text):
            tool.add(self.stick, key, lambda _: answer)
        return text.getvalue()

    def assert_no_change(self):
        self.assertEqual([path.name for path in self.config.parent.iterdir()], ["config.txt"])


class AddTest(StickTest):
    def test_adds_the_files_and_one_line(self):
        self.add()
        ours = self.stick / "TM/ROMDUMP"
        self.assertEqual((ours / "ipl.bin").read_bytes(), tool.PROGRAM_FILE.read_bytes())
        self.assertEqual((ours / "dump.bin").read_bytes(), tool.empty_dump())
        self.assertEqual((ours / "config.old").read_bytes(), LINE)
        self.assertEqual(self.config.read_bytes(), LINE + b"\n" + OUR_LINE + b"\n")

    def test_the_line_endings_and_the_other_lines_stay(self):
        for old, end in ((LINE + b"\r\n", b"\r\n"), (LINE + b"\n\n", b"\n"),
                         (LINE + b"\r\n" + b'START = "/TM/a.bin";', b"\r\n")):
            new = tool.new_config(old, "R")
            self.assertTrue(new.startswith(old))
            self.assertEqual(new.removeprefix(old).lstrip(b"\r\n"), OUR_LINE + end)
            self.assertNotIn(b";" + OUR_LINE, new)

    def test_shows_the_change_and_needs_a_confirmation(self):
        text = self.add()
        for part in (str(self.stick), LINE.decode(), OUR_LINE.decode(), "TM/ROMDUMP/dump.bin"):
            self.assertIn(part, text)

    def test_a_different_answer_changes_nothing(self):
        for answer in ("", "y", "yes", "add"):
            with self.assertRaisesRegex(tool.DumpError, "no confirmation"):
                self.add(answer=answer)
        self.assert_no_change()

    def test_a_different_key(self):
        self.add("TRIANGLE")
        self.assertIn(b'\nTRIANGLE = "/TM/ROMDUMP/ipl.bin";\n', self.config.read_bytes())

    def test_a_line_that_wins_before_ours_is_an_error(self):
        for line in (b'R = "/TM/a.bin";', b'RTRIGGER = "/TM/a.bin";', b'NOTHING = "/TM/a.bin";',
                     b'  R="/TM/a.bin";'):
            self.config.write_bytes(LINE + b"\n" + line)
            with self.assertRaisesRegex(tool.DumpError, "already uses"):
                self.add()
        self.assert_no_change()

    def test_a_line_with_more_buttons_is_correct(self):
        self.assertIn(OUR_LINE, tool.new_config(b'L+R = "/TM/a.bin";\n', "R"))

    def test_a_configuration_with_an_unknown_form_is_an_error(self):
        for config in (b"", b"\n", b"L /TM/a.bin", b"# text\n" + LINE, b"\xff\xfe" + LINE,
                       LINE + b" " + LINE):
            with self.assertRaisesRegex(tool.DumpError, "unknown form"):
                tool.new_config(config, "R")

    def test_the_loader_reads_only_1024_bytes(self):
        line = b'L = "/' + b"a" * 990 + b'";\n'
        with self.assertRaisesRegex(tool.DumpError, "too long"):
            tool.new_config(line, "R")

    def test_a_folder_without_the_loader_files_is_an_error(self):
        self.config.unlink()
        with self.assertRaisesRegex(tool.DumpError, "no TM/config.txt"):
            self.add()

    def test_an_old_folder_stays(self):
        self.add()
        before = self.config.read_bytes()
        with self.assertRaisesRegex(tool.DumpError, "already there"):
            self.add("START")
        self.assertEqual(self.config.read_bytes(), before)


class ReadTest(StickTest):
    def read(self, data):
        self.config.with_name("ROMDUMP").mkdir(exist_ok=True)
        (self.stick / "TM/ROMDUMP/dump.bin").write_bytes(data)
        return tool.read_dump(self.stick, self.out)

    def test_reads_two_equal_copies(self):
        self.assertEqual(self.read(dump(runs=3)), (ROM, 3))
        self.assertEqual(self.out.read_bytes(), ROM)

    def test_a_dump_that_is_not_complete_is_an_error(self):
        for data, text in ((tool.empty_dump(), "did not write"),
                           (dump(2, 0), "run 2 is not complete. The program stopped"),
                           (tool.make_dump(4, 0, ROM + ROM, 6), "run 4 .* Error 6: the boot ROM is"),
                           (tool.make_dump(4, 0, ROM + ROM, 77), "Error 77: unknown"),
                           (dump(second=ROM[:-1] + b"\xff"), "two copies are different"),
                           (dump()[:-1], "size"), (dump()[:600] + b"xx" + dump()[602:], "damaged"),
                           (dump(1)[:512] + dump(2)[512:], "different runs")):
            with self.assertRaisesRegex(tool.DumpError, text):
                self.read(data)
        self.assertFalse(self.out.exists())

    def test_an_old_dump_stays(self):
        self.read(dump())
        with self.assertRaises(FileExistsError):
            self.read(dump())

    def test_the_output_must_be_in_the_firmware_folder(self):
        self.out = self.top / "rom.bin"
        with self.assertRaisesRegex(tool.DumpError, "must be in"):
            self.read(dump())

    def test_the_warnings_show_no_value(self):
        self.assertEqual(list(tool.warnings(ROM)), [])
        self.assertEqual(len(list(tool.warnings(b"\xff" * 0x1000))), 2)


if __name__ == "__main__":
    unittest.main()
