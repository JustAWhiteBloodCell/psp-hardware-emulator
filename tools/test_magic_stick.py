#!/usr/bin/env python3
"""Tests for magic_stick.py. All sticks and loaders are invented images."""
import contextlib
import io
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import invented_magic_stick
import magic_stick as tool
import stick_changes
from test_disk_target import disk, part
from test_partition_table import head

SECTOR, FIRST = 512, 63
TOTAL = 400
ROOM = (FIRST - 16) * SECTOR


def pattern(size, start=1):
    return bytes((start + at * 7 + at // 251) % 256 for at in range(size))


def block(size=0xF00, offset=0, mode=1):
    data = bytearray(pattern(tool.BLOCK))
    struct.pack_into("<I", data, 0x60, mode)
    struct.pack_into("<2I", data, 0x70, size, offset)
    return bytes(data)


def stick(first=FIRST, total=TOTAL):
    """All sectors have data, so each incorrect write is visible."""
    table = head((0x80, 0x0C, first, total - first))[:SECTOR]
    return table + pattern((total - 1) * SECTOR)


class StickTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.top = Path(temporary.name)
        self.image, self.loader, self.saved = (self.top / name for name in ("stick.img", "loader", "saved"))
        self.old = stick()
        self.image.write_bytes(self.old)
        self.loader.write_bytes(block())
        self.answers = ["stick.img"]
        self.questions = 0

    def ask(self, _):
        self.questions += 1
        if not self.answers:
            raise EOFError
        return self.answers.pop(0)

    def run_tool(self, *words, code=0):
        """Give the text of the script."""
        text = io.StringIO()
        with contextlib.redirect_stdout(text), contextlib.redirect_stderr(text):
            found = tool.main([str(word) for word in words], self.ask)
        self.assertEqual(found, code, text.getvalue())
        return text.getvalue()

    def add(self, *options, code=0):
        return self.run_tool("add", self.image, self.loader, self.saved, *options, code=code)

    def undo(self, *options, code=0):
        return self.run_tool("undo", self.image, self.saved, *options, code=code)

    def refuse(self, text, work=None, old=None):
        """Nothing changes on the stick, and there is no new save file."""
        had_save = self.saved.exists()
        self.assertIn(text, (work or self.add)(code=1))
        self.assertEqual(self.image.read_bytes(), old or self.old)
        self.assertEqual(self.saved.exists(), had_save)


class AddTest(StickTest):
    def test_writes_only_the_sectors_of_the_loader(self):
        for size in (0x1000, 0x1001, 0x3000, ROOM):
            with self.subTest(size):
                self.image.write_bytes(self.old)
                self.saved.unlink(missing_ok=True)
                self.answers = ["stick.img"]
                loader = block() + pattern(size - 0x1000, 9)
                self.loader.write_bytes(loader)
                self.add()
                full = loader + bytes(-size % SECTOR)
                start = 16 * SECTOR
                self.assertEqual(self.image.read_bytes(),
                                 self.old[:start] + full + self.old[start + len(full):])

    def test_refuses_a_loader_that_is_too_large(self):
        self.loader.write_bytes(block() + bytes(ROOM - 0x1000 + 1))
        self.refuse("the loader needs 48 sectors, and the space has 47")
        self.assertEqual(self.questions, 0)

    def test_refuses_a_stick_with_no_space(self):
        for first in (1, 16):
            old = stick(first)
            self.image.write_bytes(old)
            self.refuse("the space has 0", old=old)

    def test_saves_all_sectors_before_the_partition(self):
        self.add()
        self.assertEqual(self.saved.read_bytes(), self.old[:FIRST * SECTOR])

    def test_never_replaces_a_save_file(self):
        self.saved.write_bytes(b"old")
        self.refuse("already there")
        self.assertEqual(self.saved.read_bytes(), b"old")

    def test_an_error_of_the_save_file_stops_the_write(self):
        with mock.patch.object(tool, "write_new", side_effect=OSError("disk full")):
            self.refuse("disk full")

    def test_needs_the_name_of_the_disk(self):
        for answer in ("", "y", "yes", "STICK.IMG", "stick", None):
            self.answers = [] if answer is None else [answer]
            self.refuse("no confirmation")

    def test_shows_the_disk_and_the_sectors_before_the_question(self):
        self.answers = []
        text = self.add(code=1)
        for part_of_text in ("stick.img, image file, 204800 bytes", "sectors 63 to 399", "sectors 16 to 62",
                             "The script writes sectors 16 to 23 (4096 bytes)"):
            self.assertIn(part_of_text, text)

    def test_refuses_a_file_that_is_not_a_loader(self):
        for data in (b"", bytes(0x3000), pattern(0x3000), block()[:-1], block(mode=2), block(size=0),
                     block(size=0xF71), block(size=0xF00, offset=0x80), bytes(32) + block()[32:]):
            self.loader.write_bytes(data)
            self.refuse("not a loader")

    def test_refuses_a_very_large_file_before_it_reads_it(self):
        with self.loader.open("wb") as file:
            file.truncate((1 << 25) + 1)
        self.refuse("too large for a loader")

    def test_refuses_an_incorrect_table(self):
        for sector in (bytes(SECTOR), head((0, 0xEE, 1, 399))[:SECTOR], head((0, 0x83, 63, 100))[:SECTOR]):
            old = sector + self.old[SECTOR:]
            self.image.write_bytes(old)
            self.refuse("magic_stick:", old=old)
            self.assertEqual(self.questions, 0)

    def test_reads_the_sectors_again_after_the_write(self):
        """A bad stick loses the write, and the file for the old sectors stays."""
        with mock.patch.object(tool.os, "pwrite", side_effect=lambda _, data, at: len(data)):
            text = self.add(code=1)
        self.assertIn("different data after the write", text)
        self.assertIn(f"{self.saved} has its old sectors", text)
        self.assertEqual(self.saved.read_bytes(), self.old[:FIRST * SECTOR])

    def test_finds_a_write_that_also_changed_a_different_sector(self):
        real = tool.os.pwrite

        def bad(descriptor, data, at):
            real(descriptor, b"bad", 5 * SECTOR)
            return real(descriptor, data, at)
        with mock.patch.object(tool.os, "pwrite", bad):
            self.assertIn("different data after the write", self.add(code=1))

    def test_continues_after_a_write_of_a_part(self):
        real = tool.os.pwrite
        with mock.patch.object(tool.os, "pwrite", lambda file, data, at: real(file, data[:700], at)):
            self.add()
        self.assertEqual(self.image.read_bytes()[16 * SECTOR:24 * SECTOR], block())


class DiskTest(StickTest):
    """The image takes the place of a disk."""

    def with_facts(self, facts):
        target = tool.find_target(self.image)[0]._replace(name=facts["kname"])
        patch = mock.patch.object(tool, "find_target", return_value=(target, facts))
        patch.start()
        self.addCleanup(patch.stop)
        self.answers = ["sdb"]

    def test_add_and_undo_examine_the_disk(self):
        self.saved.write_bytes(bytes(FIRST * SECTOR))
        for facts, text in ((disk(rm=False, tran="sata"), "not a removable"),
                            (disk(part(mountpoints=["/media/ana/PSP"])), "Unmount it first"),
                            (disk(part(mountpoints=["/"])), "the system uses")):
            self.with_facts(facts)
            self.refuse(text)
            self.refuse(text, self.undo)
            self.assertEqual(self.questions, 0)

    def test_a_fixed_reader_needs_the_option(self):
        self.with_facts(disk(rm=False))
        self.refuse("--fixed-reader")
        self.add("--fixed-reader")

    def test_show_and_save_operate_with_a_mounted_stick(self):
        self.with_facts(disk(part(mountpoints=["/media/ana/PSP"])))
        self.run_tool("show", self.image)
        self.run_tool("save", self.image, self.saved)

    def test_a_write_opens_the_disk_for_a_write(self):
        self.with_facts(disk())
        with mock.patch.object(tool, "open_target", wraps=tool.open_target) as opened:
            self.add()
            self.assertEqual(opened.call_args.kwargs, {"writes": True})
            self.run_tool("show", self.image)
            self.assertEqual(opened.call_args.kwargs, {})


class UndoTest(StickTest):
    def test_gives_the_old_sectors_back(self):
        """A loader can also write to the other sectors before the partition."""
        self.add()
        new = bytearray(self.image.read_bytes())
        for sector in (1, FIRST - 1):
            new[sector * SECTOR:(sector + 1) * SECTOR] = bytes(SECTOR)
        self.image.write_bytes(new)
        self.answers = ["stick.img"]
        self.undo()
        self.assertEqual(self.image.read_bytes(), self.old)

    def test_keeps_the_files_that_are_newer_than_the_save(self):
        self.add()
        new = bytearray(self.image.read_bytes())
        new[FIRST * SECTOR:] = pattern((TOTAL - FIRST) * SECTOR, 99)
        self.image.write_bytes(new)
        self.answers = ["stick.img"]
        self.undo()
        self.assertEqual(self.image.read_bytes(), self.old[:FIRST * SECTOR] + new[FIRST * SECTOR:])

    def test_refuses_the_save_file_of_a_different_stick(self):
        for data in (b"", self.old[:62 * SECTOR], self.old[:64 * SECTOR], stick(63, 399)[:63 * SECTOR]):
            self.saved.write_bytes(data)
            self.refuse("is not from this stick", self.undo)

    def test_needs_the_name_of_the_disk(self):
        self.add()
        changed = self.image.read_bytes()
        self.answers = ["yes"]
        self.refuse("no confirmation", self.undo, old=changed)

    def test_does_not_write_equal_sectors(self):
        self.saved.write_bytes(self.old[:FIRST * SECTOR])
        self.refuse("already has these sectors", self.undo)


class ReadTest(StickTest):
    def test_show_tells_the_space_and_the_loader(self):
        text = self.run_tool("show", self.image)
        self.assertIn("Partition 1: type 0x0C, sectors 63 to 399", text)
        self.assertIn("Space for a loader: sectors 16 to 62 (24064 bytes)", text)
        self.assertIn("Loader: none", text)
        self.loader.write_bytes(block() * 2 + bytes(100))
        self.add()
        self.assertIn("Blocks in sequence: 2", self.run_tool("show", self.image))

    def test_show_of_a_stick_with_no_space(self):
        self.image.write_bytes(stick(16))
        self.assertIn("Space for a loader: none", self.run_tool("show", self.image))

    def test_the_space_before_a_usual_new_partition(self):
        self.image.write_bytes(stick(2048, 2100))
        self.assertIn("sectors 16 to 2047 (1040384 bytes)", self.run_tool("show", self.image))

    def test_save_only_reads(self):
        self.run_tool("save", self.image, self.saved)
        self.assertEqual(self.saved.read_bytes(), self.old[:FIRST * SECTOR])
        self.refuse("File exists", lambda code: self.run_tool("save", self.image, self.saved, code=code))

    def test_tells_that_a_disk_needs_more_rights(self):
        with mock.patch.object(tool, "open_target", side_effect=PermissionError("Permission denied")):
            self.assertIn("rights of the administrator", self.run_tool("show", self.image, code=1))

    def test_refuses_a_very_large_space(self):
        with self.image.open("wb") as file:
            file.write(head((0, 0x0C, 65_537, 100)))
            file.truncate(65_637 * SECTOR)
        self.assertIn("not usual", self.run_tool("show", self.image, code=1))


class WriteLimitTest(StickTest):
    """These tests call the only function that writes, without the checks of the commands."""

    def test_refuses_sector_0_and_the_partition(self):
        with self.image.open("r+b") as file:
            start = tool.Start(file.fileno(), TOTAL)
            for first, size in ((0, 512), (-1, 512), (62, 1024), (63, 512), (1, 63 * 512), (16, 100)):
                with self.assertRaisesRegex(tool.StickError, "refused a write"):
                    start.write(first, bytes(size))
        self.assertEqual(self.image.read_bytes(), self.old)


class ImageTest(unittest.TestCase):
    def test_a_stick_with_real_files_keeps_them(self):
        for first in (63, 2048):
            with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()):
                top = Path(folder)
                invented_magic_stick.make_magic_stick(top, first)
                image = (top / "stick.img").read_bytes()
                found = stick_changes.read_files(image)
                self.assertEqual(found, {"TM/config.txt": b'L = "NAND";\n',
                                         "an invented file.bin": bytes(range(256)) * 40})
                self.assertEqual(tool.count_blocks(image[16 * SECTOR:]), 3)


if __name__ == "__main__":
    unittest.main()
