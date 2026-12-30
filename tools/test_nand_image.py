#!/usr/bin/env python3
"""Tests for nand_image.py. The IPL and all files are invented."""
import contextlib
import functools
import io
import os
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import id_storage
import certificate_leaf
import fat_read
import region_leaves
import ipl_image
import nand_image as tool

RAW_PAGE = 528
RAW_BLOCK = 32 * RAW_PAGE
IPL = (bytes(0x60) + struct.pack("<I", 1) + bytes(4096 - 0x64)) * 5
FILES = {"kd/pspbtcnf.txt": b"list", "kd/invented_module.prx": bytes(range(256)) * 100}


def sector(image, number):
    """Read a logical sector. The flash area has 480 of 496 blocks in each segment."""
    block, page = divmod(number, 32)
    at = (64 + block // 480 * 496 + block % 480) * RAW_BLOCK + page * RAW_PAGE
    return image[at:at + 512]


def partition(table, number):
    kind, first, count = struct.unpack_from("<4xB3xII", table, 0x1BE + number * 16)
    return kind, first, count


class ImageTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.image = tool.make_image(IPL, FILES)

    def test_the_blocks_before_the_flash_area_are_from_the_ipl_tool(self):
        only_ipl = ipl_image.make_image(IPL)
        self.assertEqual(len(self.image), len(only_ipl))
        self.assertEqual(self.image[:64 * RAW_BLOCK], only_ipl[:64 * RAW_BLOCK])

    def test_each_page_has_the_logical_number_of_its_block(self):
        for block, number in ((64, 0), (64 + 479, 479), (64 + 496, 480), (64 + 3 * 496 + 479, 1919)):
            for page in (0, 31):
                at = block * RAW_BLOCK + page * RAW_PAGE + 512
                spare = self.image[at:at + 16]
                self.assertEqual(spare[:4], ipl_image.page_ecc(self.image[at - 512:at]))
                self.assertEqual(spare[4:12], b"\0\xff" + struct.pack(">H", number) + bytes(4))
                ecc, = struct.unpack_from("<H", spare, 12)
                self.assertEqual(ecc, 0xF000 | ipl_image.spare_ecc(spare[4:12]))
                self.assertEqual(spare[14:], b"\xff\xff")

    def test_the_last_16_blocks_of_each_segment_are_empty(self):
        for segment in range(4):
            start = (64 + segment * 496 + 480) * RAW_BLOCK
            self.assertEqual(self.image[start:start + 16 * RAW_BLOCK], b"\xff" * (16 * RAW_BLOCK))

    def test_the_partition_table_leads_to_flash0_and_flash1(self):
        table = sector(self.image, 0)
        self.assertEqual(table[510:], b"\x55\xaa")
        self.assertEqual(partition(table, 0), (5, 2 * 32, 0x77E * 32))
        self.assertEqual(partition(table, 1), (0, 0, 0))
        first = sector(self.image, 2 * 32)
        self.assertEqual(first[510:], b"\x55\xaa")
        self.assertEqual(partition(first, 0), (1, 32, 0x5FF * 32))
        self.assertEqual(partition(first, 1), (5, 0x600 * 32, 0x100 * 32))
        second = sector(self.image, 0x602 * 32)
        self.assertEqual(second[510:], b"\x55\xaa")
        self.assertEqual(partition(second, 0), (1, 32, 0xFF * 32))
        self.assertEqual(partition(second, 1), (0, 0, 0))

    def test_flash0_and_flash1_are_fat_partitions(self):
        for start, sectors in ((3 * 32, 0x5FF * 32), (0x603 * 32, 0xFF * 32)):
            boot = sector(self.image, start)
            self.assertEqual(boot[54:62], b"FAT12   ")
            self.assertEqual(struct.unpack_from("<I", boot, 28), (start,))
            self.assertEqual(struct.unpack_from("<H", boot, 19), (sectors,))

    def test_flash1_has_no_files(self):
        area = tool.read_area(self.image)
        first, size = tool.partitions(area)[1]
        self.assertEqual(tool.read_volume(area[first * 512:(first + size) * 512]), {})


def mark(data, seed, page):
    """A quick invented scramble. It shows the seed and the page number."""
    number = int.from_bytes(struct.pack("<II", seed, page) * 64, "little")
    return (int.from_bytes(data, "little") ^ number).to_bytes(512, "little")


class ScrambleTest(unittest.TestCase):
    def test_only_flash1_of_a_new_version_has_plain_pages(self):
        files = {**FILES, "vsh/etc/version.txt": b"release:6.61:"}
        plain = {**FILES, "vsh/etc/version.txt": b"release:2.50:"}
        rule = tool.page_scramble.rule_for(files)
        with mock.patch.multiple(tool.page_scramble, scramble=mark, descramble=mark):
            image = tool.make_image(IPL, files)
            self.assertEqual(tool.read_image(image, len(IPL), rule), (IPL, files))
            old = tool.make_image(IPL, plain)
        self.assertEqual(tool.read_image(old, len(IPL)), (IPL, plain))
        for number in (0, 2 * 32, 0x603 * 32):
            self.assertEqual(sector(image, number), sector(old, number))
        seed = functools.partial(tool.page_scramble.page_seed, rule, 0)
        for number, page in ((3 * 32, 0x860), (4 * 32 + 1, 0x881), (0x601 * 32 + 31, 0xCE3F)):
            self.assertEqual(mark(sector(image, number), seed(number // 32 - 3), page),
                             sector(old, number))


class NewPartitionsTest(unittest.TestCase):
    """From version 3.00, the image also has flash2 and flash3."""

    def setUp(self):
        self.files = {**FILES, "vsh/etc/version.txt": b"release:6.61:"}
        self.image = tool.make_image(IPL, self.files)
        self.area = bytearray(tool.read_area(self.image))

    def test_the_partition_table_leads_to_four_partitions(self):
        self.assertEqual(tool.partitions(self.area),
                         [(3 * 32, 0x5FF * 32), (0x603 * 32, 0xFF * 32),
                          (0x703 * 32, 0x3F * 32), (0x743 * 32, 0x3D * 32)])
        third = sector(self.image, 0x602 * 32)
        self.assertEqual(partition(third, 1), (5, 0x700 * 32, 0x40 * 32))

    def test_flash2_and_flash3_are_scrambled_fat_partitions_with_no_files(self):
        for first, size in tool.partitions(self.area)[2:]:
            self.assertNotEqual(self.area[first * 512 + 54:][:8], b"FAT12   ")
        tool.change_pages(self.area, tool.page_scramble.descramble,
                          tool.page_scramble.rule_for(self.files))
        for first, size in tool.partitions(self.area)[2:]:
            volume = self.area[first * 512:(first + size) * 512]
            self.assertEqual(volume[54:62], b"FAT12   ")
            self.assertEqual(struct.unpack_from("<I", volume, 28), (first,))
            self.assertEqual(tool.read_volume(volume), {})

    def test_an_older_version_has_two_partitions(self):
        for version in (b"release:1.50:", b"release:2.82:"):
            files = {**FILES, "vsh/etc/version.txt": version}
            area = tool.read_area(tool.make_image(IPL, files))
            self.assertEqual(len(tool.partitions(area)), 2)


class Flash1Test(unittest.TestCase):
    def test_flash1_can_have_empty_folders(self):
        image = tool.make_image(IPL, FILES, folders=["net/http", "gps"])
        area = tool.read_area(image)
        first, size = tool.partitions(area)[1]
        volume = fat_read.Volume(area[first * 512:(first + size) * 512])
        names = [entry[0] for entry in fat_read.list_folder(volume.root_entries())]
        self.assertEqual(names, ["gps", "net"])


class ReadTest(unittest.TestCase):
    def setUp(self):
        self.image = bytearray(tool.make_image(IPL, FILES))

    def test_reads_the_ipl_and_the_files_back(self):
        self.assertEqual(tool.read_image(self.image, len(IPL)), (IPL, FILES))

    def test_follows_the_logical_numbers_and_not_the_sequence(self):
        first, last = 64 * RAW_BLOCK, (64 + 495) * RAW_BLOCK
        moved = self.image[first:first + RAW_BLOCK]
        self.image[first:first + RAW_BLOCK] = b"\xff" * RAW_BLOCK
        self.image[last:last + RAW_BLOCK] = moved
        self.assertEqual(tool.read_image(self.image, len(IPL))[1], FILES)

    def test_an_incorrect_spare_ecc_is_an_error(self):
        self.image[64 * RAW_BLOCK + 512 + 12] ^= 1
        with self.assertRaisesRegex(ipl_image.ImageError, "ECC"):
            tool.read_image(self.image, len(IPL))

    def test_each_page_can_have_its_own_page_ecc(self):
        """Our images before the page ECC have 0xFF in the four bytes."""
        for page in range(32):
            at = 64 * RAW_BLOCK + page * RAW_PAGE + 512
            self.image[at:at + 4] = b"\xff" * 4
        self.assertEqual(tool.read_image(self.image, len(IPL)), (IPL, FILES))

    def test_pages_of_different_logical_blocks_are_an_error(self):
        at, other = 64 * RAW_BLOCK + 512, 65 * RAW_BLOCK + 512
        self.image[at:at + 16] = self.image[other:other + 16]
        with self.assertRaisesRegex(ipl_image.ImageError, "block 64"):
            tool.read_image(self.image, len(IPL))

    def test_an_absent_logical_block_is_an_error(self):
        self.image[70 * RAW_BLOCK:71 * RAW_BLOCK] = b"\xff" * RAW_BLOCK
        with self.assertRaisesRegex(ipl_image.ImageError, "logical block 6"):
            tool.read_image(self.image, len(IPL))


class CommandTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.dir = Path(folder.name)
        self.root = self.dir / "firmware"
        self.root.mkdir()
        (self.dir / "ipl.bin").write_bytes(IPL)
        for name, content in FILES.items():
            path = self.dir / "flash0" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(content)
        environment = mock.patch.dict(os.environ, {"PSP_FIRMWARE_DIR": str(self.root)})
        environment.start()
        self.addCleanup(environment.stop)

    def run_tool(self, out, *options):
        self.text = io.StringIO()
        with contextlib.redirect_stdout(self.text), contextlib.redirect_stderr(self.text):
            return tool.main([str(self.dir / "ipl.bin"), str(self.dir / "flash0"), str(out),
                              *options])

    def test_writes_the_image_and_compares_it(self):
        out = self.root / "nand/full.bin"
        self.assertEqual(self.run_tool(out), 0)
        self.assertEqual(out.read_bytes(), tool.make_image(IPL, FILES))
        self.assertIn("compared 2 files", self.text.getvalue())

    def test_a_new_version_gets_the_layer_of_the_console(self):
        module = b"~PSP" + bytes(0x200)
        files = {"vsh/etc/version.txt": b"release:2.50:", "kd/pspbtcnf.txt": module,
                 "kd/a.prx": module}
        for name, content in files.items():
            path = self.dir / "flash0" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(content)
        out = self.root / "nand/new.bin"
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(self.run_tool(out), 1)
        self.assertFalse(out.exists())
        lines = (f"module-console-{number} = {number:032x}\n" for number in (1, 2))
        (self.root / "keys.txt").write_text("".join(lines))
        with mock.patch.object(tool.console_layer, "decrypt_module", return_value=b"$/kd/a.prx"):
            self.assertEqual(self.run_tool(out), 0)
        self.assertIn("layer of the emulated console", self.text.getvalue())
        found = tool.read_image(out.read_bytes(), len(IPL))[1]
        self.assertNotEqual(found["kd/a.prx"], module)
        name = "kd/invented_module.prx"
        self.assertEqual(found[name], FILES[name])

    def test_takes_the_empty_folders_of_flash1(self):
        (self.dir / "flash1/net/http").mkdir(parents=True)
        out = self.root / "nand/folders.bin"
        self.assertEqual(self.run_tool(out, "--flash1", str(self.dir / "flash1")), 0)
        self.assertEqual(out.read_bytes(), tool.make_image(IPL, FILES, folders=["net/http"]))
        (self.dir / "flash1/a.txt").write_bytes(b"a")
        self.assertEqual(self.run_tool(self.root / "nand/b.bin", "--flash1",
                                       str(self.dir / "flash1")), 1)
        self.assertIn("a.txt", self.text.getvalue())

    def test_adds_an_id_storage(self):
        leaves = {7: b"\x5a" * 512}
        dump = self.dir / "ids.bin"
        dump.write_bytes(bytes(7 * 512) + leaves[7] * 313)
        out = self.root / "nand/ids.bin"
        self.assertEqual(self.run_tool(out, "--id-storage", str(dump)), 0)
        image = out.read_bytes()
        self.assertEqual(id_storage.read_storage(image), leaves)
        self.assertEqual(tool.read_image(image, len(IPL)), (IPL, FILES))
        self.assertIn("1 leaf", self.text.getvalue())
        self.assertIn("identifies a console", self.text.getvalue())

    def test_adds_invented_regions(self):
        for name, options, codes in (("all", [], region_leaves.CODES), ("one", ["0x1F"], [0x1F])):
            out = self.root / f"nand/{name}.bin"
            self.assertEqual(self.run_tool(out, "--invented-regions", *options), 0)
            self.assertEqual(id_storage.read_storage(out.read_bytes()),
                             region_leaves.make_leaves(codes))
            self.assertIn("invented", self.text.getvalue())
            self.assertNotIn("identifies a console", self.text.getvalue())

    def test_adds_an_invented_certificate(self):
        out = self.root / "nand/certificate.bin"
        options = ["--invented-regions", "0x1F", "--invented-certificate"]
        self.assertEqual(self.run_tool(out, *options), 0)
        self.assertEqual(id_storage.read_storage(out.read_bytes()),
                         region_leaves.make_leaves([0x1F]) | certificate_leaf.make_leaves())
        self.assertIn("--accept-certificates", self.text.getvalue())

    def test_refuses_an_invented_certificate_without_invented_regions(self):
        for options in ([], ["--id-storage", "x"]):
            with self.assertRaises(SystemExit):
                self.run_tool(self.root / "nand/a.bin", "--invented-certificate", *options)

    def test_refuses_regions_together_with_a_dump(self):
        with self.assertRaises(SystemExit):
            self.run_tool(self.root / "nand/a.bin", "--id-storage", "x", "--invented-regions")

    def test_reports_a_different_leaf_but_not_its_data(self):
        dump = self.dir / "ids.bin"
        dump.write_bytes(bytes(7 * 512) + b"\x5a" * 313 * 512)
        with mock.patch.object(id_storage, "read_storage", return_value={7: b"\x5b" * 512}):
            self.assertEqual(self.run_tool(self.root / "nand/a.bin", "--id-storage", str(dump)), 1)
        self.assertIn("ID storage", self.text.getvalue())
        self.assertNotRegex(self.text.getvalue(), "ZZ|(?i:5a5a|x5a)")

    def test_reports_a_file_that_is_different_after_the_read(self):
        changed = {**FILES, "kd/pspbtcnf.txt": b"lost"}
        with mock.patch.object(tool, "read_image", return_value=(IPL, changed)):
            self.assertEqual(self.run_tool(self.root / "nand/full.bin"), 1)
        self.assertIn("kd/pspbtcnf.txt", self.text.getvalue())

    def test_does_not_write_over_a_file_or_outside_the_nand_folder(self):
        old = self.root / "nand/old.bin"
        old.parent.mkdir()
        old.write_bytes(b"old")
        self.assertEqual(self.run_tool(old), 1)
        self.assertEqual(old.read_bytes(), b"old")
        self.assertEqual(self.run_tool(self.dir / "x.bin"), 1)
        self.assertFalse((self.dir / "x.bin").exists())

    def test_an_absent_or_empty_folder_writes_nothing(self):
        out = self.root / "nand/a.bin"
        (self.dir / "empty").mkdir()
        for folder in ("absent", "empty"):
            with contextlib.redirect_stderr(io.StringIO()):
                arguments = [str(self.dir / "ipl.bin"), str(self.dir / folder), str(out)]
                self.assertEqual(tool.main(arguments), 1)
            self.assertFalse(out.exists())


if __name__ == "__main__":
    unittest.main()
