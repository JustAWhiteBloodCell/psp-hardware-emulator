#!/usr/bin/env python3
"""Tests the code for the flash memory on the host. All images are invented."""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
BUILD = HERE.parent / "build"
sys.path.insert(0, str(HERE.parents[2] / "tools"))
import nand_image
from ipl_image import KIRK_MODE, spare_data

IPL = bytes(KIRK_MODE) + b"\x01" + bytes(4096 - KIRK_MODE - 1)
NO_VOLUME, NO_FILE, NO_DATA = 2, 3, 4
CLUSTER = nand_image.BLOCK
FIRST_LOGICAL = nand_image.FLASH0[0] + 1
FIRST_DATA = FIRST_LOGICAL + 4
ALL_BLOCKS = nand_image.AREA_BLOCKS


def pattern(size, seed):
    return bytes((at * seed + at // 251) % 256 for at in range(size))


FILES = {"kd/list.txt": b"one line\n", "kd/interruptman.prx": pattern(3 * CLUSTER + 700, 7),
         "kd/resource/Mixed_Name.dat": pattern(512, 5), "kd/EMPTY.BIN": b"",
         "TOP.BIN": pattern(CLUSTER, 11)}
# One folder has entries in more than one sector.
FILES |= {f"many/a_file_with_a_long_name_{number:03}.bin": pattern(30, number + 1)
          for number in range(700)}
IMAGE = nand_image.make_image(IPL, FILES)


def raw(logical):
    return nand_image.physical_block(logical) * nand_image.RAW_BLOCK


class FlashTest(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(dir=BUILD)
        self.addCleanup(self.temporary.cleanup)

    def read(self, path, image=IMAGE):
        """Give the exit code, the data, and the number of logical blocks."""
        file = Path(self.temporary.name) / "nand.bin"
        file.write_bytes(image)
        result = subprocess.run([BUILD / "host_read", file, path], capture_output=True,
                                timeout=20)
        return result.returncode, result.stdout, int(result.stderr or b"-1")

    def test_reads_each_file(self):
        for path in [*list(FILES)[:5], *list(FILES)[5::233]]:
            self.assertEqual(self.read(path), (0, FILES[path], ALL_BLOCKS), path)

    def test_a_short_name_operates_with_small_letters(self):
        self.assertEqual(self.read("top.bin")[1], FILES["TOP.BIN"])

    def test_a_long_name_needs_the_same_letters(self):
        for path in ("kd/InterruptMan.prx", "kd/interruptman.pr", "kd/interruptman.prxx"):
            self.assertEqual(self.read(path)[0], NO_FILE, path)

    def test_an_absent_file_or_a_folder_is_not_a_file(self):
        for path in ("kd", "absent/list.txt", "kd/absent", "kd/list.txt/one", "", "kd/"):
            self.assertEqual(self.read(path)[0], NO_FILE, path)

    def test_the_place_of_a_block_comes_from_its_spare_data(self):
        image = bytearray(IMAGE)
        first, second = raw(FIRST_DATA + 1), raw(FIRST_DATA + 3)
        size = nand_image.RAW_BLOCK
        image[first:first + size], image[second:second + size] = (
            image[second:second + size], image[first:first + size])
        for path in list(FILES)[:5]:
            self.assertEqual(self.read(path, image), (0, FILES[path], ALL_BLOCKS), path)

    def test_the_newer_copy_of_a_block_is_the_correct_one(self):
        """The old copy has the text OLD, in a free block before or after the new one."""
        old = raw(FIRST_LOGICAL)
        free = (nand_image.FLASH_BLOCK + nand_image.LOGICAL_BLOCKS) * nand_image.RAW_BLOCK
        for old_place, new_place in ((old, free), (free, old)):
            image = bytearray(IMAGE)
            block = image[old:old + nand_image.RAW_BLOCK]
            image[new_place:new_place + len(block)] = block
            wrong = bytearray(len(block))
            for at in range(nand_image.PAGE, len(block), nand_image.RAW_PAGE):
                wrong[at:at + 16] = block[at:at + 16]
                wrong[at + 14] &= ~(1 << 4)
            image[old_place:old_place + len(block)] = wrong
            self.assertEqual(self.read("TOP.BIN", image), (0, FILES["TOP.BIN"], ALL_BLOCKS))

    def test_ignores_a_block_with_a_mark_or_an_incorrect_ecc(self):
        good = nand_image.flash_spare(0)
        mark = spare_data(b"\0\0" + good[6:12])
        not_valid = good[:14] + b"\x7f" + good[15:]
        wrong_ecc = good[:12] + bytes([good[12] ^ 1]) + good[13:]
        for spare in (mark, not_valid, wrong_ecc):
            image = bytearray(IMAGE)
            for page in range(nand_image.PAGES_PER_BLOCK):
                at = raw(0) + page * nand_image.RAW_PAGE + nand_image.PAGE
                image[at:at + len(spare)] = spare
            code, _, blocks = self.read("TOP.BIN", image)
            self.assertEqual((code, blocks), (NO_VOLUME, ALL_BLOCKS - 1))

    def test_follows_the_chain_of_the_clusters(self):
        """The second cluster of the file goes to the last cluster of the volume."""
        path, content = "kd/interruptman.prx", FILES["kd/interruptman.prx"]
        image = bytearray(IMAGE)
        start = next(number for number in range(FIRST_DATA, ALL_BLOCKS)
                     if self.data(image, number)[:64] == content[:64])
        old, new = start + 1, nand_image.FLASH0[0] + nand_image.FLASH0[1]
        self.put(image, new, self.data(image, old))
        self.put(image, old, bytes(CLUSTER))
        cluster = {number: number - FIRST_DATA + 2 for number in (start, old, start + 2, new)}
        self.link(image, cluster[start], cluster[new])
        self.link(image, cluster[new], cluster[start + 2])
        self.assertEqual(self.read(path, image)[:2], (0, content))
        self.link(image, cluster[new], 0)
        self.assertEqual(self.read(path, image)[0], NO_DATA)

    def test_a_long_name_with_an_incorrect_number_is_not_used(self):
        path = "kd/resource/Mixed_Name.dat"
        folder = self.find_folder(b"M\0i\0x\0")
        for number, wrong in ((0x42, 0x40), (0x01, 0x00), (0x42, 0x02), (0x01, 0x03)):
            image, content = bytearray(IMAGE), bytearray(self.data(IMAGE, folder))
            at = next(at for at in range(0, CLUSTER, 32)
                      if content[at] == number and content[at + 11] == 0x0F)
            content[at] = wrong
            self.put(image, folder, content)
            self.assertEqual(self.read(path, image)[0], NO_FILE, (number, wrong))

    def test_a_folder_with_a_loop_ends(self):
        folder = self.find_folder("a_file".encode("utf-16-le")[:10])
        image, content = bytearray(IMAGE), self.data(IMAGE, folder)
        cluster = int.from_bytes(content[26:28], "little")
        self.link(image, cluster, cluster)
        self.assertEqual(self.read("many/absent", image)[0], NO_FILE)

    def find_folder(self, text):
        """Give the first logical block of the folder that has this text."""
        return next(number for number in range(FIRST_DATA, ALL_BLOCKS)
                    if (content := self.data(IMAGE, number)).startswith(b".          ")
                    and text in content)

    @staticmethod
    def data(image, logical):
        return nand_image.block_data(image, nand_image.physical_block(logical))

    @staticmethod
    def put(image, logical, content):
        for page in range(nand_image.PAGES_PER_BLOCK):
            at = raw(logical) + page * nand_image.RAW_PAGE
            image[at:at + 512] = content[page * 512:(page + 1) * 512]

    def link(self, image, cluster, following):
        """Change an entry of 12 bits in the first table."""
        table = bytearray(self.data(image, FIRST_LOGICAL + 1))
        at, shift = cluster * 3 // 2, 4 * (cluster % 2)
        pair = int.from_bytes(table[at:at + 2], "little")
        pair = pair & ~(0xFFF << shift) | following << shift
        table[at:at + 2] = pair.to_bytes(2, "little")
        self.put(image, FIRST_LOGICAL + 1, table)


if __name__ == "__main__":
    unittest.main()
