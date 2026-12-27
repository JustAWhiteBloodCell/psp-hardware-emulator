#!/usr/bin/env python3
"""Tests for console_layer.py. The keys and all files are invented."""
import gzip
import struct
import sys
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import console_layer as tool
from decrypt_psp import ModuleError
from psp_crypto import aes_cbc

KEYS = {"module-console-1": bytes(range(16)), "module-console-2": bytes(range(16, 32))}
MODULE = b"~PSP" + bytes(index * 7 & 0xFF for index in range(0x200))
VERSION = "vsh/etc/version.txt"
LIST = b"#comment $/kd/none.prx\n$/kd/a.prx\n@$%/kd/b.prx 1\n%/kd/plain.prx\n/kd/other.prx\n"


def binary_list(entries, magic=0x0F803001):
    """See docs/formats/psp-module.md#binary-list."""
    names, table = b"", b""
    for path, flags in entries:
        table += struct.pack("<4I16x", len(names), 0, flags, 0)
        names += path + b"\0"
    header = bytearray(0x40)
    struct.pack_into("<I", header, 0, magic)
    struct.pack_into("<2I", header, 0x20, 0x50, len(entries))
    struct.pack_into("<I", header, 0x30, 0x50 + len(table))
    return bytes(header) + bytes(0x10) + table + names


def repeat_xor(data, constant):
    return bytes(byte ^ constant[index % 16] for index, byte in enumerate(data))


def remove_layer(module):
    """Do the steps of docs/formats/psp-module.md#layer-of-the-console."""
    hidden = repeat_xor(module[0x80:0x150], KEYS["module-console-1"])
    plain = repeat_xor(aes_cbc(tool.CONSOLE_KEY, hidden), KEYS["module-console-2"])
    return module[:0x80] + plain[0x40:] + plain[:0x40] + module[0x150:]


class LayerTest(unittest.TestCase):
    def setUp(self):
        patch = mock.patch.object(tool, "decrypt_module", return_value=LIST)
        self.decrypt = patch.start()
        self.addCleanup(patch.stop)

    def files(self, version):
        return {VERSION: f"release:{version}:\nbuild:1".encode(), "kd/pspbtcnf.txt": MODULE,
                **{f"kd/{name}.prx": MODULE for name in ("a", "b", "plain", "other", "absent")}}

    def test_the_key_is_the_one_of_the_emulator(self):
        keys = Path(__file__).resolve().parent.parent / "crates/psp-core/src/kirk/keys.rs"
        self.assertIn(f'CONSOLE: Block = *b"{tool.CONSOLE_KEY.decode()}"', keys.read_text())

    def test_the_modules_that_the_list_marks_get_the_layer(self):
        for version in ("2.00", "2.50", "10.00"):
            files = self.files(version)
            changed = tool.add_to_files(files, lambda: KEYS)
            self.assertEqual(changed.keys(), files.keys())
            different = {name for name in files if changed[name] != files[name]}
            self.assertEqual(different, {"kd/pspbtcnf.txt", "kd/a.prx", "kd/b.prx"})
            for name in ("kd/a.prx", "kd/b.prx"):
                self.assertEqual(remove_layer(changed[name]), MODULE)

    def test_each_list_has_the_layer_and_can_be_compressed(self):
        files = self.files("2.50")
        names = {"kd/pspbtcnf.txt", "kd/pspbtcnf_game.txt", "kd/pspcnf_tbl.txt", "kd/a.prx"}
        files = {**files, **dict.fromkeys(names, MODULE)}
        self.decrypt.return_value = gzip.compress(LIST)
        changed = tool.add_to_files(files, lambda: KEYS)
        for name in names:
            self.assertEqual(remove_layer(changed[name]), MODULE)

    def test_reads_a_binary_list(self):
        files = self.files("6.60")
        files["kd/pspbtcnf.bin"] = files.pop("kd/pspbtcnf.txt")
        entries = [(b"/kd/a.prx", 0x800100EF), (b"/kd/plain.prx", 0x00020001),
                   (b"/kd/b.prx", 0x80020001), (b"/kd/none.prx", 0x80010001)]
        self.decrypt.return_value = binary_list(entries)
        changed = tool.add_to_files(files, lambda: KEYS)
        different = {name for name in files if changed[name] != files[name]}
        self.assertEqual(different, {"kd/pspbtcnf.bin", "kd/a.prx", "kd/b.prx"})

    def test_refuses_an_incorrect_binary_list(self):
        files = self.files("6.60")
        files["kd/pspbtcnf.bin"] = files.pop("kd/pspbtcnf.txt")
        good = binary_list([(b"/kd/a.prx", 0x80010001)])
        for content in (binary_list([], magic=1), good[:0x20], good[:0x60], good[:-1]):
            self.decrypt.return_value = content
            with self.assertRaisesRegex(ModuleError, "binary list"):
                tool.add_to_files(files, lambda: KEYS)

    def test_refuses_files_without_a_list(self):
        files = self.files("6.60")
        del files["kd/pspbtcnf.txt"]
        with self.assertRaisesRegex(ModuleError, "pspbtcnf"):
            tool.add_to_files(files, lambda: KEYS)

    def files_of_6_61(self):
        self.decrypt.side_effect = AssertionError("this needs a key")
        page = tool.PAGES[(6, 61)].read_text()
        paths = [line for line in page.splitlines() if line.startswith(("kd/", "vsh/"))]
        self.assertEqual(len(set(paths)), 73)
        return paths, {**self.files("6.61"), **dict.fromkeys(paths, MODULE)}

    def test_the_paths_of_6_61_come_from_the_page_and_need_no_key(self):
        paths, files = self.files_of_6_61()
        changed = tool.add_to_files(files, lambda: KEYS)
        self.assertEqual({name for name in files if changed[name] != files[name]}, set(paths))
        self.assertIn("kd/pspbtcnf.bin", paths)

    def test_an_absent_file_of_6_61_is_an_error(self):
        _, files = self.files_of_6_61()
        del files["kd/sysmem.prx"]
        with self.assertRaisesRegex(ModuleError, "kd/sysmem.prx"):
            tool.add_to_files(files, lambda: KEYS)

    def test_files_before_2_00_stay_and_need_no_keys(self):
        for version in ("1.00", "1.50", "1.52"):
            files = self.files(version)
            self.assertEqual(tool.add_to_files(files, self.fail), files)

    def test_files_without_a_version_stay(self):
        files = {"kd/a.prx": MODULE}
        self.assertEqual(tool.add_to_files(files, self.fail), files)

    def test_refuses_an_unknown_version(self):
        for text in (b"", b"release:next:", b"build:2.50:"):
            with self.assertRaisesRegex(ModuleError, "version.txt"):
                tool.add_to_files({VERSION: text}, self.fail)

    def test_refuses_an_absent_key_and_a_short_module(self):
        with self.assertRaisesRegex(ModuleError, "module-console-1"):
            tool.add_to_files(self.files("2.50"), dict)
        files = {**self.files("2.50"), "kd/a.prx": MODULE[:0x14F]}
        with self.assertRaisesRegex(ModuleError, "kd/a.prx"):
            tool.add_to_files(files, lambda: KEYS)


if __name__ == "__main__":
    unittest.main()
