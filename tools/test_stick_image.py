#!/usr/bin/env python3
"""Tests for stick_image.py. All files are invented."""
import contextlib
import io
import mmap
import os
import struct
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stick_image as tool
from fat_names import FatError
from fat_read import Volume, read_volume

MEGABYTE = 1 << 20


class StickTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.top = Path(temporary.name)
        self.folder = self.top / "stick"
        self.folder.mkdir()
        self.out = self.top / "stick.img"

    def write(self, files):
        for name, content in files.items():
            path = self.folder / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(content)

    @contextlib.contextmanager
    def image(self, megabytes=None):
        """Give the bytes of the image. The file is sparse, so do not copy all of it."""
        tool.make_image(self.folder, self.out, megabytes)
        with self.out.open("rb") as file:
            with mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as data:
                with memoryview(data) as view:
                    yield view


def partition(image):
    """Give the active mark, type, first sector and number of sectors."""
    active, kind, first, count = struct.unpack_from("<B3xB3xII", image, 0x1BE)
    return active, kind, first, count


@contextlib.contextmanager
def volume(image):
    _, _, first, count = partition(image)
    with image[first * 512:(first + count) * 512] as view:
        yield view


class FilesTest(StickTest):
    def test_all_files_are_in_the_image(self):
        files = {"PSP/GAME/TEST/EBOOT.PBP": bytes(range(256)) * 700, "MUSIC/a.mp3": b"abc",
                 "empty.txt": b"", "PSP/SAVEDATA/X/b.bin": b"x" * 32768}
        self.write(files)
        with self.image() as image, volume(image) as data:
            self.assertEqual(read_volume(data), files)

    def test_an_empty_folder_is_in_the_image(self):
        (self.folder / "PSP").mkdir()
        with self.image() as image, volume(image) as data:
            root = bytes(Volume(data).root_entries())
            self.assertEqual(root[:12], b"PSP        \x10")
            self.assertEqual(root[32:64], bytes(32))

    def test_names_can_have_spaces_and_other_characters(self):
        files = {"MUSIC/My Song (1).mp3": b"1", "MUSIC/été.mp3": b"2", "a+b.txt": b"3",
                 "\U0001f3ae game.txt": b"4", ".hidden": b"5"}
        self.write(files)
        with self.image() as image, volume(image) as data:
            self.assertEqual(read_volume(data), files)

    def test_equal_folders_give_equal_images(self):
        self.write({"a.txt": b"a", "b/c.txt": b"c"})
        with self.image() as image:
            first = bytes(image[:4 * MEGABYTE])
        os.utime(self.folder / "a.txt", (1, 1))
        self.out = self.top / "second.img"
        with self.image() as image:
            self.assertEqual(bytes(image[:4 * MEGABYTE]), first)


class LayoutTest(StickTest):
    def test_the_smallest_image_is_fat16_with_an_mbr(self):
        with self.image() as image:
            self.assertEqual(len(image), 128 * MEGABYTE)
            self.assertEqual(bytes(image[510:512]), b"\x55\xaa")
            self.assertEqual(partition(image), (0x80, 6, 2048, len(image) // 512 - 2048))
            self.assertEqual(bytes(image[0x1CE:0x1FE]), bytes(48))
            with volume(image) as data:
                self.assertEqual((data[0], bytes(data[510:512])), (0xEB, b"\x55\xaa"))
                self.assertEqual(struct.unpack_from("<I", data, 0x1C), (2048,))
                self.assertEqual(bytes(data[54:62]), b"FAT16   ")

    def test_a_large_image_is_fat32(self):
        self.write({"PSP/GAME/A/EBOOT.PBP": b"a" * 100_000, "b.txt": b"b"})
        with self.image(4096) as image:
            self.assertEqual(len(image), 4096 * MEGABYTE)
            self.assertEqual(partition(image)[1], 0x0C)
            with volume(image) as data:
                self.assertEqual(struct.unpack_from("<H", data, 0x16), (0,))
                self.assertEqual(bytes(data[82:90]), b"FAT32   ")
                self.assertEqual(read_volume(data)["PSP/GAME/A/EBOOT.PBP"], b"a" * 100_000)
                self.examine_information(data)

    def examine_information(self, data):
        """Microsoft calls this sector FSInfo. A copy is after the copy of the boot sector."""
        root, sector, backup = struct.unpack_from("<I2H", data, 0x2C)
        self.assertEqual((root, sector, backup), (2, 1, 6))
        for at in (0, 6):
            self.assertEqual(bytes(data[at * 512:at * 512 + 512]), bytes(data[:512]))
            information = data[(at + 1) * 512:(at + 2) * 512]
            self.assertEqual(bytes(information[:4]), b"RRaA")
            self.assertEqual(bytes(information[484:488]), b"rrAa")
            free, following = struct.unpack_from("<II", information, 488)
            self.assertEqual(bytes(information[508:]), b"\0\0\x55\xaa")
            layout = tool.layout_for(4096)
            # The root, 3 folders, 4 clusters for the program and 1 for the text.
            self.assertEqual((free, following), (layout.clusters - 9, 11))

    def test_each_size_has_the_correct_type_and_sufficient_fats(self):
        for megabytes in tool.SIZES:
            with self.subTest(megabytes):
                layout = tool.layout_for(megabytes)
                self.assertEqual(layout.hidden + layout.sectors, megabytes * 2048)
                self.assertGreaterEqual(layout.fat_sectors * 4096, (layout.clusters + 2) * layout.bits)
                if megabytes <= 2048:
                    self.assertEqual(layout.bits, 16)
                    self.assertTrue(4086 <= layout.clusters <= 65_524, layout.clusters)
                else:
                    self.assertEqual(layout.bits, 32)
                    self.assertGreater(layout.clusters, 65_524)

    def test_the_size_grows_with_the_files(self):
        with (self.folder / "large.bin").open("wb") as file:
            file.truncate(200 * MEGABYTE)
        with self.image() as image:
            self.assertEqual(len(image), 256 * MEGABYTE)


class RefuseTest(StickTest):
    def refuses(self, text, error=tool.StickError, megabytes=None):
        with self.assertRaisesRegex(error, text):
            tool.make_image(self.folder, self.out, megabytes)
        self.assertFalse(self.out.exists(), "an incomplete image must not stay")

    def test_refuses_a_size_that_it_does_not_know(self):
        for megabytes in (0, 100, 65_536):
            self.refuses("size", megabytes=megabytes)

    def test_refuses_files_that_do_not_fit(self):
        with (self.folder / "large.bin").open("wb") as file:
            file.truncate(200 * MEGABYTE)
        self.refuses("full", FatError, 128)

    def test_refuses_a_file_that_is_too_large_for_fat(self):
        with (self.folder / "large.bin").open("wb") as file:
            file.truncate(1 << 32)
        self.refuses("large.bin")

    def test_refuses_names_that_fat_cannot_have(self):
        for name in ("a:b", "a?", "end.", "end ", "tab\tname", "x" * 256):
            with self.subTest(name):
                try:
                    self.write({name: b""})
                except OSError:
                    continue  # The computer also refuses this name.
                self.refuses("name", FatError)
                (self.folder / name).unlink()

    def test_refuses_a_link(self):
        """A link could copy files into the image that the user did not expect."""
        (self.folder / "link").symlink_to(self.top)
        self.refuses("link")

    def test_refuses_a_folder_that_does_not_exist(self):
        self.folder = self.top / "absent"
        self.refuses("absent")

    def test_does_not_replace_a_file(self):
        self.out.write_bytes(b"keep")
        with self.assertRaises(FileExistsError):
            tool.make_image(self.folder, self.out)
        self.assertEqual(self.out.read_bytes(), b"keep")


class CommandTest(StickTest):
    def run_tool(self, *options):
        text = io.StringIO()
        with contextlib.redirect_stdout(text), contextlib.redirect_stderr(text):
            code = tool.main([str(self.folder), str(self.out), *options])
        return code, text.getvalue()

    def test_the_command_makes_an_image(self):
        self.write({"a.txt": b"a"})
        code, text = self.run_tool("--megabytes", "256")
        self.assertEqual((code, self.out.stat().st_size), (0, 256 * MEGABYTE))
        self.assertIn("stick.img", text)

    def test_the_command_shows_an_error(self):
        code, text = self.run_tool("--megabytes", "100")
        self.assertEqual(code, 1)
        self.assertRegex(text, "^stick_image: .*size")


if __name__ == "__main__":
    unittest.main()
