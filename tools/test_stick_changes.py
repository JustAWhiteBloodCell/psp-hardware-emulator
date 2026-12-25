#!/usr/bin/env python3
"""Tests for stick_changes.py. All data is invented."""
import hashlib
import struct
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stick_changes as tool
import stick_image

SECTOR = 512
IMAGE = bytes(range(256)) * 2 + bytes([7]) * SECTOR * 3


def changes(image, sectors, count=None, version=1):
    """Write the format of the page, without the code of the tool."""
    old = image[:SECTOR] + b"".join(image[at * SECTOR:(at + 1) * SECTOR] for at in sectors)
    data = b"PSPMSCHG" + struct.pack("<II", version, count or len(image) // SECTOR)
    data += hashlib.sha1(old).digest() + struct.pack("<I", len(sectors))
    data += b"".join(struct.pack("<I", at) + new for at, new in sectors.items())
    return data + hashlib.sha1(data).digest()


class ApplyTest(unittest.TestCase):
    def test_replaces_only_the_changed_sectors(self):
        new = {1: b"a" * SECTOR, 3: b"b" * SECTOR}
        expected = IMAGE[:SECTOR] + new[1] + IMAGE[2 * SECTOR:3 * SECTOR] + new[3]
        self.assertEqual(tool.apply(IMAGE, changes(IMAGE, new)), expected)

    def test_refuses_a_different_image_and_a_damaged_file(self):
        good = changes(IMAGE, {1: b"a" * SECTOR})
        other = IMAGE[:SECTOR] + bytes(3 * SECTOR)
        outside = changes(IMAGE, {9: b"a" * SECTOR})
        for image, data in [(other, good), (IMAGE, good[:-1]), (IMAGE, good[:-21] + b"x" + good[-20:]),
                            (IMAGE, b""), (IMAGE, changes(IMAGE, {}, count=5)), (IMAGE, outside),
                            (IMAGE, changes(IMAGE, {}, version=2))]:
            with self.assertRaises(tool.ChangesError):
                tool.apply(image, data)


class FilesTest(unittest.TestCase):
    def test_reads_the_files_of_an_image(self):
        with tempfile.TemporaryDirectory() as folder:
            root, image = Path(folder, "root"), Path(folder, "stick")
            (root / "SUITE").mkdir(parents=True)
            (root / "SUITE/threads-disc.TXT").write_bytes(b"PASS\n")
            stick_image.make_image(root, image)
            self.assertEqual(tool.read_files(image.read_bytes()), {"SUITE/threads-disc.TXT": b"PASS\n"})

    def test_refuses_data_with_no_partition(self):
        for data in [b"", IMAGE]:
            with self.assertRaises(tool.ChangesError):
                tool.read_files(data)


if __name__ == "__main__":
    unittest.main()
