#!/usr/bin/env python3
"""Tests for psar.py. All keys and archives are invented."""
import contextlib
import io
import itertools
import os
import struct
import sys
import tempfile
import unittest
import zlib
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import psar as tool
import psp_crypto as crypto
import test_decrypt_psp as modules

MANGLE = bytes([5]) * 16
KEYS = {**modules.KEYS, "kirk7-55": MANGLE}
FILES = [("flash0:/kd/a.prx", b"first" * 9), ("flash0:/vsh/etc/b.txt", b"second")]


def block(data, version):
    sealed = modules.make_module(data)
    if version == 1:
        return sealed
    return sealed[:0x20] + crypto.aes_cbc(MANGLE, sealed[0x20:0x150], encrypt=True) + sealed[0x150:]


def entry(name, content, version, last, size=None):
    size = len(content) if size is None else size
    packed = block(zlib.compress(content), version)
    mark = 0xFF if last else 1
    head = struct.pack("<I252s4I", mark, name.encode(), 0, len(packed), size, 0x01010001)
    return block(head, version) + packed


def folder_entry(name, version, last, packed_size=0):
    mark = 0xFF if last else 1
    return block(struct.pack("<I252s4I", mark, name.encode(), 0, packed_size, 0, 0x01000010), version)


def archive(version=2, files=FILES, count=None, extra=b""):
    count = len(files) + 1 if count is None else count
    info = struct.pack("<4I", 0, 0, count, 0).ljust(0x110, b"\0")
    if version == 1:
        info = struct.pack("<4I", 0, 106, count, 0).ljust(0x110, b"\0")
    body = block(info, version)
    if version >= 2:
        body += block(b"unknown data", version)
    for number, (name, content) in enumerate(files, 1):
        last = number == len(files)
        body += (folder_entry(name, version, last) if content is None
                 else entry(name, content, version, last))
    return struct.pack("<4s3I", b"PSAR", version, len(body), 1) + body + extra


class ReadTest(unittest.TestCase):
    def refuse(self, data, reason, keys=KEYS):
        with self.assertRaisesRegex(tool.PsarError, reason):
            list(tool.read_archive(data, keys))

    def test_reads_the_three_versions(self):
        for version in (1, 2, 3):
            with self.subTest(version):
                self.assertEqual(list(tool.read_archive(archive(version), KEYS)), FILES)

    def test_a_folder_has_no_content(self):
        files = [FILES[0], ("flash1:/dic", None)]
        self.assertEqual(list(tool.read_archive(archive(3, files), KEYS)), files)

    def test_refuses_a_folder_with_a_content_block(self):
        data = archive(3, [FILES[0]], count=3) + folder_entry("flash1:/dic", 3, True, 16)
        data = data[:8] + struct.pack("<I", len(data) - 16) + data[12:]
        self.refuse(data, "block at")

    def test_ignores_data_after_the_archive(self):
        self.assertEqual(list(tool.read_archive(archive(extra=bytes(16)), KEYS)), FILES)

    def test_refuses_a_different_file_or_version(self):
        self.refuse(b"PSAX" + bytes(100), "not a PSAR")
        self.refuse(b"PSAR", "not a PSAR")
        self.refuse(archive()[:4] + b"\4" + archive()[5:], "version 4")

    def test_refuses_a_truncated_archive(self):
        self.refuse(archive()[:-16], "truncated")

    def test_refuses_an_incorrect_number_of_files(self):
        self.refuse(archive(count=9), "2 files, not 8")

    def test_refuses_a_changed_block(self):
        data = bytearray(archive())
        data[-1] ^= 1
        self.refuse(bytes(data), "data CMAC")

    def test_refuses_an_incorrect_size(self):
        files = [("flash0:/a", b"abc")]
        data = archive(1, files)
        wrong = struct.pack("<4s3I", b"PSAR", 1, len(data) - 0x10, 1)
        body = data[0x10:0x10 + 0x260] + entry("flash0:/a", b"abc", 1, True, 4)
        self.refuse(wrong + body, "flash0:/a")


class CommandTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.dir = Path(folder.name)
        self.root = self.dir / "firmware"
        self.root.mkdir()
        (self.root / "keys.txt").write_text(
            "".join(f"{name} = {key.hex()}\n" for name, key in KEYS.items()))
        self.file = self.dir / "DATA.PSAR"
        self.file.write_bytes(archive())
        environment = mock.patch.dict(os.environ, {"PSP_FIRMWARE_DIR": str(self.root)})
        environment.start()
        self.addCleanup(environment.stop)

    def run_tool(self, *args):
        self.text = io.StringIO()
        with contextlib.redirect_stdout(self.text), contextlib.redirect_stderr(self.text):
            return tool.main([str(a) for a in args])

    def test_list_shows_names_and_sizes(self):
        self.assertEqual(self.run_tool("list", self.file), 0)
        self.assertRegex(self.text.getvalue(), r"\b45 flash0:/kd/a\.prx")

    def test_extract_makes_the_folders(self):
        self.assertEqual(self.run_tool("extract", self.file, self.root / "out"), 0)
        self.assertEqual((self.root / "out/flash0/kd/a.prx").read_bytes(), FILES[0][1])
        self.assertEqual((self.root / "out/flash0/vsh/etc/b.txt").read_bytes(), FILES[1][1])

    def test_extract_writes_the_ipl_and_the_folders_of_version_3(self):
        files = [("ipl:/psp_ipl.bin", b"blocks"), ("flash1:/dic", None), *FILES]
        self.file.write_bytes(archive(3, files))
        self.assertEqual(self.run_tool("list", self.file), 0)
        self.assertRegex(self.text.getvalue(), r"folder flash1:/dic")
        self.assertEqual(self.run_tool("extract", self.file, self.root / "out"), 0)
        self.assertEqual((self.root / "out/ipl/psp_ipl.bin").read_bytes(), b"blocks")
        self.assertTrue((self.root / "out/flash1/dic").is_dir())

    def test_extract_does_not_use_an_old_folder(self):
        (self.root / "out").mkdir()
        self.assertEqual(self.run_tool("extract", self.file, self.root / "out"), 1)

    def test_extract_stays_in_the_firmware_folder(self):
        self.assertEqual(self.run_tool("extract", self.file, self.dir / "out"), 1)
        self.assertFalse((self.dir / "out").exists())

    def test_an_unsafe_name_writes_nothing(self):
        names = ("flash0:/../../x", "flash0://x", "/x", "x", "flash0:/", "flash0:/a\\..\\b",
                 "ipl:/../x", "ms0:/x", "host0:/x", "00001")
        for name, content in itertools.product(names, (b"data", None)):
            with self.subTest(name, content=content):
                self.file.write_bytes(archive(3, [FILES[0], (name, content)]))
                self.assertEqual(self.run_tool("extract", self.file, self.root / "out"), 1)
                self.assertFalse((self.root / "out").exists())


if __name__ == "__main__":
    unittest.main()
