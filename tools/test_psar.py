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


NAMES_KEY = bytes(range(1, 17))
NAMED_KEYS = {**KEYS, "psar-names-100": bytes(16), "psar-names-999": NAMES_KEY}


def name_list(rows, end="\r\n"):
    """The list of the PSP-1000 with invented names."""
    text = "".join(f"{number},{name}{end}" for number, name in rows).encode()
    return "00001", crypto.des_cbc(NAMES_KEY[:8], NAMES_KEY[8:], modules.make_module(text), True)


ROWS = [("00007", "flash0:/kd/a.prx"), ("00008", "flash1:/dic"), ("00009", "ipl:/nandipl_01g.bin")]
NUMBERED = [("00007", b"first"), ("00008", None), ("00009", b"blocks"), ("00010", b"other model")]


class NamesTest(unittest.TestCase):
    def test_des_agrees_with_the_example_of_the_standard(self):
        """FIPS 81, table B1. Its three blocks have the same key."""
        key, text = bytes.fromhex("0123456789abcdef"), b"Now is the time for all "
        sealed = crypto.des_cbc(key, bytes.fromhex("1234567890abcdef"), text, True)
        self.assertEqual(sealed.hex(), "e5c7cdde872bf27c43e934008c389c0f683788499a7c05f6")
        self.assertEqual(crypto.des_cbc(key, bytes.fromhex("1234567890abcdef"), sealed), text)

    def refuse(self, files, reason, keys=NAMED_KEYS):
        with self.assertRaisesRegex(tool.PsarError, reason):
            tool.give_names(files, keys)

    def test_gives_each_number_its_name(self):
        files, unnamed = tool.give_names([name_list(ROWS), *NUMBERED], NAMED_KEYS)
        self.assertEqual(files, [("flash0:/kd/a.prx", b"first"), ("flash1:/dic", None),
                                 ("ipl:/nandipl_01g.bin", b"blocks")])
        self.assertEqual(unnamed, ["00001", "00010"])

    def test_an_archive_with_paths_does_not_change(self):
        self.assertEqual(tool.give_names(FILES, KEYS), (FILES, []))

    def test_needs_the_correct_key(self):
        self.refuse([name_list(ROWS), *NUMBERED], "no key for the name list", KEYS)
        wrong = {**KEYS, "psar-names-100": bytes(16)}
        self.refuse([name_list(ROWS), *NUMBERED], "no key for the name list", wrong)

    def test_refuses_an_incorrect_list(self):
        for rows in ([*ROWS, ("00011", "flash0:/b")], [*ROWS, ("00010", ROWS[0][1])],
                     [*ROWS, ("00007", "flash0:/b")]):
            with self.subTest(rows=rows):
                self.refuse([name_list(rows), *NUMBERED], "name list")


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

    def add_names(self, rows=ROWS):
        with (self.root / "keys.txt").open("a") as file:
            file.write(f"psar-names-999 = {NAMES_KEY.hex()}\n")
        self.file.write_bytes(archive(3, [name_list(rows), *NUMBERED]))

    def test_extract_uses_the_names_of_the_list(self):
        self.add_names()
        self.assertEqual(self.run_tool("extract", self.file, self.root / "out"), 0)
        files = {path.relative_to(self.root / "out").as_posix(): path.read_bytes()
                 for path in (self.root / "out").rglob("*") if path.is_file()}
        self.assertEqual(files, {"flash0/kd/a.prx": b"first", "ipl/nandipl_01g.bin": b"blocks"})
        self.assertIn("2 entries have no name for the PSP-1000: 00001 00010", self.text.getvalue())

    def test_extract_refuses_an_unsafe_name_in_the_list(self):
        self.add_names([("00007", "flash0:/../../x")])
        self.assertEqual(self.run_tool("extract", self.file, self.root / "out"), 1)
        self.assertFalse((self.root / "out").exists())

    def test_list_shows_the_numbers_without_a_key(self):
        self.file.write_bytes(archive(3, [name_list(ROWS), *NUMBERED]))
        self.assertEqual(self.run_tool("list", self.file), 0)
        self.assertRegex(self.text.getvalue(), r"\b5 00007")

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
