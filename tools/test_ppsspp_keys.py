#!/usr/bin/env python3
"""Tests for ppsspp_keys.py. The source folder and its keys are invented."""
import contextlib
import io
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import decrypt_psp
import psp_crypto
import ppsspp_keys as tool


def c_bytes(value, count=16):
    return "{" + ", ".join([f"0x{value:02X}"] * count) + "}"


ENGINE = f"""
static const unsigned char keyvault[0x80][0x10] = {{
{"".join(f"    {c_bytes(n)}, // slot{chr(10)}" for n in range(0x80))}}};
static const u8 kirk1_key[]  = {c_bytes(0xAA)};
static const u8 ec_p[20] = {c_bytes(1, 20)};
static const u8 ec_a[20] = {c_bytes(2, 20)}; // mon
static const u8 ec_N1[21] = {c_bytes(3, 21)};
static const u8 Gx1[20] = {c_bytes(4, 20)};
static const u8 Gy1[20] = {c_bytes(5, 20)};
static const u8 Px1[20] = {c_bytes(6, 20)};
static const u8 Py1[20] = {c_bytes(7, 20)};
static const u8 ec_N2[21] = {c_bytes(8, 21)};
static const u8 Gx2[20] = {c_bytes(9, 20)};
static const u8 Gy2[20] = {c_bytes(10, 20)};
"""
DECRYPTER = f"""
static const u8 g_signcheckKeys0[0x10] = {c_bytes(0xB2)};
static const u8 g_signcheckKeys1[0x10] = {{
	{c_bytes(0xB1)[1:-1]}
}};
static const u32 g_first[] = {{ {"0x01020304, " * 36} }};
static const u32 g_second[] = {{ {"0x05060708, " * 36} }};
static const TAG_INFO g_tagInfo[] =
{{
	{{ 0x0A00000b, g_first, 0x21 }},
	{{ 0x0a00000B, g_second, 0x22, 0x22 }},
	{{ 0x0C000000, g_second, 0x23, 0x00, true }},
}};
"""


class KeysTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.source = Path(folder.name) / "ppsspp"
        self.root = Path(folder.name) / "firmware"
        self.root.mkdir()
        self.out = self.root / "keys.txt"
        self.write("ext/libkirk/kirk_engine.c", ENGINE)
        self.write("Core/ELF/PrxDecrypter.cpp", DECRYPTER)
        environment = mock.patch.dict(os.environ, {"PSP_FIRMWARE_DIR": str(self.root)})
        environment.start()
        self.addCleanup(environment.stop)

    def write(self, name, text):
        path = self.source / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def run_tool(self):
        self.text = io.StringIO()
        with contextlib.redirect_stdout(self.text), contextlib.redirect_stderr(self.text):
            return tool.main([str(self.source)])

    def test_the_decrypter_can_read_the_result(self):
        self.assertEqual(self.run_tool(), 0)
        keys = decrypt_psp.read_keys(self.out.read_text())
        self.assertEqual(keys["kirk1"], b"\xaa" * 16)
        numbers = [bytes([n]) * 20 for n in range(1, 8)]
        numbers[2] += b"\3"
        self.assertEqual(keys["kirk1-ecdsa"], b"".join(n.rjust(21, b"\0") for n in numbers))
        self.assertEqual(keys["kirk7-00"], bytes(16))
        self.assertEqual(keys["kirk7-7f"], b"\x7f" * 16)
        self.assertEqual(keys["module-0a00000b-21"], b"\x04\x03\x02\x01" * 36)

    def test_the_curve_of_command_17_has_its_own_order_and_base_point(self):
        self.run_tool()
        keys = decrypt_psp.read_keys(self.out.read_text())
        numbers = [bytes([n]) * (21 if n == 8 else 20) for n in (1, 2, 8, 9, 10)]
        self.assertEqual(keys["kirk17-curve"], b"".join(n.rjust(21, b"\0") for n in numbers))

    def test_writes_the_two_constants_of_the_layer_of_the_console(self):
        self.run_tool()
        keys = decrypt_psp.read_keys(self.out.read_text())
        self.assertEqual(keys["module-console-1"], b"\xb1" * 16)
        self.assertEqual(keys["module-console-2"], b"\xb2" * 16)

    def test_uses_the_first_of_two_equal_tags(self):
        self.run_tool()
        self.assertNotIn("module-0a00000b-22", self.out.read_text())

    def test_decrypts_a_raw_table_with_its_slot_key(self):
        self.run_tool()
        keys = decrypt_psp.read_keys(self.out.read_text())
        raw = b"\x08\x07\x06\x05" * 36
        self.assertEqual(keys["module-0c000000-23"], psp_crypto.aes_cbc(b"\x23" * 16, raw))

    def test_does_not_show_keys(self):
        self.run_tool()
        self.assertNotIn("aaaa", self.text.getvalue().lower())

    def test_does_not_write_over_a_file(self):
        self.out.write_text("old")
        self.assertEqual(self.run_tool(), 1)
        self.assertEqual(self.out.read_text(), "old")

    def test_writes_nothing_if_the_source_has_a_different_layout(self):
        for name, text in (("ext/libkirk/kirk_engine.c", ENGINE.replace("kirk1_key", "other")),
                           ("ext/libkirk/kirk_engine.c", ENGINE.replace("{0x05, ", "{", 1)),
                           ("ext/libkirk/kirk_engine.c", ENGINE.replace("keyvault", "other")),
                           ("ext/libkirk/kirk_engine.c", ENGINE.replace("ec_N2", "other")),
                           ("Core/ELF/PrxDecrypter.cpp", DECRYPTER.replace("g_first[]", "other[]")),
                           ("Core/ELF/PrxDecrypter.cpp", DECRYPTER.replace("Keys1", "Other")),
                           ("Core/ELF/PrxDecrypter.cpp", "")):
            with self.subTest(name):
                self.write("ext/libkirk/kirk_engine.c", ENGINE)
                self.write("Core/ELF/PrxDecrypter.cpp", DECRYPTER)
                self.write(name, text)
                self.assertEqual(self.run_tool(), 1)
                self.assertFalse(self.out.exists())


if __name__ == "__main__":
    unittest.main()
