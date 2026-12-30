#!/usr/bin/env python3
"""Tests for ipl_image.py. All IPL blocks are invented."""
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
import ipl_image as tool

IMAGE_SIZE = 34_603_008
RAW_PAGE = 528
# Calculated by hand from the table in docs/hardware/nand.md#ecc.
IPL_SPARE = bytes.fromhex("ffffffff 384ac66d 89fd ffff")


def ipl(count):
    """Each block has mode 1, and each page has different data."""
    blocks = b""
    for number in range(count):
        pages = [struct.pack("<HH", number, page) * 128 for page in range(8)]
        block = bytearray(b"".join(pages))
        block[0x60:0x64] = struct.pack("<I", 1)
        blocks += block
    return blocks


def page(image, number):
    raw = image[number * RAW_PAGE:(number + 1) * RAW_PAGE]
    return raw[:512], raw[512:]


class EccTest(unittest.TestCase):
    def test_one_bit_gives_its_index_and_the_complement(self):
        for bit, ecc in ((0, 0x03F), (5, 0x17A), (63, 0xFC0)):
            with self.subTest(bit):
                self.assertEqual(tool.spare_ecc((1 << bit).to_bytes(8, "little")), ecc)

    def test_equal_bits_give_zero(self):
        self.assertEqual(tool.spare_ecc(bytes(8)), 0)
        self.assertEqual(tool.spare_ecc(b"\xff" * 8), 0)


class PageEccTest(unittest.TestCase):
    """The values are calculated by hand from the table in docs/hardware/nand.md#ecc."""

    def test_one_bit_gives_its_index_and_the_complement(self):
        for bit, ecc in ((0, 0x555555), (1, 0x595555), (2, 0x655555), (4, 0x955555),
                         (8, 0x555556), (32, 0x555565), (2048, 0x565555), (4095, 0xAAAAAA)):
            with self.subTest(bit):
                data = (1 << bit).to_bytes(512, "little")
                self.assertEqual(tool.page_ecc(data), struct.pack("<I", ecc))

    def test_two_bits_change_the_ecc_two_times(self):
        data = (1 << 4095 | 1).to_bytes(512, "little")
        self.assertEqual(tool.page_ecc(data), b"\xff\xff\xff\0")

    def test_equal_bytes_give_zero(self):
        self.assertEqual(tool.page_ecc(bytes(512)), bytes(4))
        self.assertEqual(tool.page_ecc(b"\xff" * 512), bytes(4))


class ImageTest(unittest.TestCase):
    def test_has_the_size_of_a_dump(self):
        self.assertEqual(len(tool.make_image(ipl(1))), IMAGE_SIZE)

    def test_page_128_is_the_block_table(self):
        data, spare = page(tool.make_image(ipl(5)), 128)
        self.assertEqual(struct.unpack("<256H", data), (5, 6) + (0xFFFF,) * 254)
        self.assertEqual(spare, tool.page_ecc(data) + IPL_SPARE)

    def test_the_table_leads_to_each_ipl_page(self):
        source = ipl(6)
        image = tool.make_image(source)
        table = struct.unpack("<256H", page(image, 128)[0])
        found = b""
        for block in range(6):
            for number in range(8):
                data, spare = page(image, table[block // 4] * 32 + block % 4 * 8 + number)
                self.assertEqual(spare, tool.page_ecc(data) + IPL_SPARE)
                found += data
        self.assertEqual(found, source)

    def test_all_other_pages_are_empty(self):
        image = tool.make_image(ipl(5))
        used = {128, *range(160, 200)}
        for number in range(65536):
            if number not in used:
                self.assertEqual(page(image, number), (b"\xff" * 512, b"\xff" * 16))

    def test_refuses_an_ipl_that_is_not_complete_blocks(self):
        for data in (b"", ipl(1)[:-1]):
            with self.assertRaisesRegex(tool.ImageError, "4096"):
                tool.make_image(data)

    def test_refuses_blocks_that_are_not_for_kirk(self):
        with self.assertRaisesRegex(tool.ImageError, "block 1"):
            tool.make_image(ipl(1) + bytes(4096))

    def test_the_ipl_stays_before_the_id_storage(self):
        tool.make_image(ipl(43 * 4))
        with self.assertRaisesRegex(tool.ImageError, "172"):
            tool.make_image(ipl(43 * 4 + 1))


class CommandTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.dir = Path(folder.name)
        self.root = self.dir / "firmware"
        self.root.mkdir()
        self.file = self.dir / "ipl.bin"
        self.file.write_bytes(ipl(2))
        environment = mock.patch.dict(os.environ, {"PSP_FIRMWARE_DIR": str(self.root)})
        environment.start()
        self.addCleanup(environment.stop)

    def run_tool(self, out):
        self.text = io.StringIO()
        with contextlib.redirect_stdout(self.text), contextlib.redirect_stderr(self.text):
            return tool.main([str(self.file), str(out)])

    def test_writes_the_image_to_the_nand_folder(self):
        out = self.root / "nand/ipl.bin"
        self.assertEqual(self.run_tool(out), 0)
        self.assertEqual(out.read_bytes(), tool.make_image(ipl(2)))

    def test_writes_the_image_to_the_folder_of_a_console(self):
        out = self.root / "consoles/my-psp/nand.bin"
        self.assertEqual(self.run_tool(out), 0)
        self.assertEqual(out.read_bytes(), tool.make_image(ipl(2)))

    def test_does_not_write_over_a_file(self):
        out = self.root / "nand/old.bin"
        out.parent.mkdir()
        out.write_bytes(b"old")
        self.assertEqual(self.run_tool(out), 1)
        self.assertEqual(out.read_bytes(), b"old")

    def test_does_not_write_outside_the_folders_for_images(self):
        for out in (self.root / "ipl.bin", self.root / "consoles/ipl.bin",
                    self.root / "nand/../ipl.bin", self.dir / "x"):
            with self.subTest(out):
                self.assertEqual(self.run_tool(out), 1)
                self.assertFalse(out.exists())

    def test_an_incorrect_ipl_writes_nothing(self):
        self.file.write_bytes(b"short")
        self.assertEqual(self.run_tool(self.root / "nand/a.bin"), 1)
        self.assertFalse((self.root / "nand/a.bin").exists())


if __name__ == "__main__":
    unittest.main()
