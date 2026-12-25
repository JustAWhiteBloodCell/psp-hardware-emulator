#!/usr/bin/env python3
"""Tests for console_layer.py. The keys and all files are invented."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import console_layer as tool
from decrypt_psp import ModuleError
from psp_crypto import aes_cbc

KEYS = {"module-console-1": bytes(range(16)), "module-console-2": bytes(range(16, 32))}
MODULE = b"~PSP" + bytes(index * 7 & 0xFF for index in range(0x200))
VERSION = "vsh/etc/version.txt"


def repeat_xor(data, constant):
    return bytes(byte ^ constant[index % 16] for index, byte in enumerate(data))


def remove_layer(module):
    """Do the steps of docs/formats/psp-module.md#layer-of-the-console."""
    hidden = repeat_xor(module[0x80:0x150], KEYS["module-console-1"])
    plain = repeat_xor(aes_cbc(tool.CONSOLE_KEY, hidden), KEYS["module-console-2"])
    return module[:0x80] + plain[0x40:] + plain[:0x40] + module[0x150:]


class LayerTest(unittest.TestCase):
    def files(self, version):
        return {VERSION: f"release:{version}:\nbuild:1".encode(), "kd/a.prx": MODULE,
                "kd/list.txt": b"list"}

    def test_the_key_is_the_one_of_the_emulator(self):
        keys = Path(__file__).resolve().parent.parent / "crates/psp-core/src/kirk/keys.rs"
        self.assertIn(f'CONSOLE: Block = *b"{tool.CONSOLE_KEY.decode()}"', keys.read_text())

    def test_the_modules_of_2_00_and_later_get_the_layer(self):
        for version in ("2.00", "2.50", "6.61"):
            files = self.files(version)
            changed = tool.add_to_files(files, lambda: KEYS)
            self.assertEqual(changed.keys(), files.keys())
            self.assertNotEqual(changed["kd/a.prx"], MODULE)
            self.assertEqual(remove_layer(changed["kd/a.prx"]), MODULE)
            for name in (VERSION, "kd/list.txt"):
                self.assertEqual(changed[name], files[name])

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
        files = {**self.files("2.50"), "kd/short.prx": MODULE[:0x14F]}
        with self.assertRaisesRegex(ModuleError, "kd/short.prx"):
            tool.add_to_files(files, lambda: KEYS)


if __name__ == "__main__":
    unittest.main()
