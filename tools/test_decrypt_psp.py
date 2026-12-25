#!/usr/bin/env python3
"""Tests for decrypt_psp.py. All keys and modules are invented."""
import contextlib
import hashlib
import io
import os
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import decrypt_psp as tool
import psp_crypto as crypto

TAG = 0x12345678
MASTER, SLOT, AES, CMAC = (bytes([n]) * 16 for n in (1, 2, 3, 4))
TABLE = bytes(range(0x90))
# The public curve secp160r1 from SEC 2, with an invented key pair.
P = 2**160 - 2**31 - 1
ORDER = 0x0100000000000000000001F4C8F927AED3CA752257
BASE = (0x4A96B5688EF573284664698968C38BB913CBFC82, 0x23A628553168947D59DCC912042351377AC5FB32)
PRIVATE = 0xE456055A80F7B153FBBCB2CABA29C498E68BB83C
PUBLIC = (0xF093F5A0E3C706C15DE090FAF445F30EDD0DCEDB, 0x533FC0B195D5F804C11739D3AF885A8FCC6B1436)
CURVE = b"".join(n.to_bytes(21) for n in (P, P - 3, ORDER, *BASE, *PUBLIC))
KEYS = {"kirk1": MASTER, "kirk1-ecdsa": CURVE, "kirk7-21": SLOT, "module-12345678-21": TABLE}
PROGRAM = b"\x7fELF" + b"invented program"
FRONT = struct.pack("<4sHH", b"~PSP", 0, 0).ljust(0x80, b"\x55")


def xor(a, b):
    return bytes(x ^ y for x, y in zip(a, b, strict=True))


def seal(module):
    """Write the SHA-1 of the header."""
    hashed = TABLE[:0x14] + module[0xE8:0x150] + module[0x80:0xD0] + module[:0x80]
    module[0xD4:0xE8] = hashlib.sha1(hashed).digest()
    return bytes(module)


def sign(data):
    """Use a fixed nonce, because the private key is not a secret."""
    nonce = 0x1234567
    r = crypto.multiply(nonce, BASE, P, P - 3)[0] % ORDER
    digest = int.from_bytes(hashlib.sha1(data).digest())
    s = pow(nonce, -1, ORDER) * (digest + r * PRIVATE) % ORDER
    return r.to_bytes(20) + s.to_bytes(20)


def make_module(program=PROGRAM, mode=1, signature=0, size=None, front=FRONT):
    """Do the inverse of each decryption step."""
    padded = program + bytes(-len(program) % 16)
    info = struct.pack("<IB11x", mode, signature)
    size = len(program) if size is None else size
    info += struct.pack("<II", size, 0x80).ljust(0x20, b"\0")
    body = crypto.aes_cbc(AES, padded, encrypt=True)
    if signature:
        header = crypto.aes_cbc(MASTER, AES, encrypt=True) + sign(info) + sign(info + front + body)
    else:
        header = crypto.aes_cbc(MASTER, AES + CMAC, encrypt=True)
        header += crypto.cmac(CMAC, info) + crypto.cmac(CMAC, info + front + body)
    header = header.ljust(0x60, b"\0") + info
    hidden = crypto.aes_cbc(SLOT, xor(header[:0x70], TABLE[0x20:]), encrypt=True)
    block = xor(hidden, TABLE[0x14:0x84]) + header[0x70:]
    module = bytearray(0x150)
    module[:0x80] = front
    module[0x80:0xD0] = block[0x40:]
    module[0xD0:0xD4] = struct.pack("<I", TAG)
    module[0x110:0x150] = block[:0x40]
    return seal(module + body)


def make_type_1(module=None):
    """Encrypt 160 bytes of the header again, and put its fields in the sequence of type 1."""
    module = module or make_module()
    fields = module[0xD4:0x150] + module[0x80:0xD0]
    hidden = crypto.aes_cbc(SLOT, fields[0x0C:0xAC], encrypt=True)
    fields = fields[:0x0C] + hidden + fields[0xAC:]
    return module[:0x80] + fields[0x7C:] + module[0xD0:0xD4] + fields[:0x7C] + module[0x150:]


def make_type_9(program=PROGRAM):
    """Do the inverse of each step in docs/formats/psp-module.md#type-9."""
    info = struct.pack("<I12x", 1) + struct.pack("<II8x", len(program), 0x80) + bytes(0x10)
    body = crypto.aes_cbc(AES, program + bytes(-len(program) % 16), encrypt=True)
    header = crypto.aes_cbc(MASTER, AES + CMAC, encrypt=True)
    header += crypto.cmac(CMAC, info) + crypto.cmac(CMAC, info + FRONT + body)
    hidden = crypto.aes_cbc(SLOT, xor(header, TABLE[0x50:]), encrypt=True)
    hidden = xor(hidden, TABLE[0x10:0x50])
    number, tag, sizes = b"N" * 16, struct.pack("<I", TAG), info[0x10:0x20]
    digest = hashlib.sha1(tag + TABLE[:0x10] + bytes(0x58) + number + hidden + sizes
                          + FRONT).digest()
    fields = number + digest + hidden
    fields = crypto.aes_cbc(SLOT, fields[:0x60], encrypt=True) + fields[0x60:]
    number, digest, hidden = fields[:0x10], fields[0x10:0x24], fields[0x24:]
    return (FRONT + hidden[:0x30] + sizes + hidden[0x30:] + tag + bytes(0x30) + b"S" * 0x28
            + digest + number + body)


class CipherTest(unittest.TestCase):
    def test_aes_agrees_with_fips_197(self):
        key = bytes(range(16))
        plain = bytes.fromhex("00112233445566778899aabbccddeeff")
        cipher = bytes.fromhex("69c4e0d86a7b0430d8cdb78070b4c55a")
        self.assertEqual(crypto.aes_cbc(key, plain, encrypt=True), cipher)
        self.assertEqual(crypto.aes_cbc(key, cipher), plain)

    def test_cmac_agrees_with_rfc_4493(self):
        key = bytes.fromhex("2b7e151628aed2a6abf7158809cf4f3c")
        block = bytes.fromhex("6bc1bee22e409f96e93d7e117393172a")
        self.assertEqual(crypto.cmac(key, block).hex(), "070a16b46b4d4144f79bdd9dd04a287c")

    def test_ecdsa_agrees_with_openssl(self):
        r, s = 0xE2BCC23E27B56D1A8BF6CEC50EC68E9470D66763, 0x35295E6C6D4BC3BC87A0D4750C653DB92A7D3853
        signature = r.to_bytes(20) + s.to_bytes(20)
        self.assertTrue(crypto.ecdsa_is_correct(CURVE, b"invented message", signature))
        self.assertFalse(crypto.ecdsa_is_correct(CURVE, b"other message", signature))
        self.assertFalse(crypto.ecdsa_is_correct(CURVE, b"invented message", bytes(40)))


class KeysTest(unittest.TestCase):
    def test_reads_names_and_ignores_comments(self):
        text = "# comment\n\nkirk1 = " + "01" * 16 + "\nkirk7-21 = " + "02" * 16
        self.assertEqual(tool.read_keys(text), {"kirk1": MASTER, "kirk7-21": SLOT})

    def test_accepts_the_key_of_a_console(self):
        self.assertEqual(tool.read_keys("kirk18 = " + "5a" * 16), {"kirk18": b"Z" * 16})

    def test_accepts_the_key_of_the_name_lists(self):
        self.assertEqual(tool.read_keys("psar-names-661 = " + "5a" * 16),
                         {"psar-names-661": b"Z" * 16})
        for line in ("psar-names-661 = " + "5a" * 8, "psar-names = " + "5a" * 16):
            with self.subTest(line), self.assertRaises(tool.ModuleError):
                tool.read_keys(line)

    def test_accepts_the_curve_of_command_17(self):
        self.assertEqual(tool.read_keys("kirk17-curve = " + "5a" * 105),
                         {"kirk17-curve": b"Z" * 105})
        with self.assertRaisesRegex(tool.ModuleError, "line 1"):
            tool.read_keys("kirk17-curve = " + "5a" * 147)

    def test_error_gives_the_line_but_not_the_key(self):
        for line in ("kirk1 = c0ffeeXY", "kirk1 = c0ffee", "c0ffee", "other = c0ffee"):
            with self.subTest(line), self.assertRaisesRegex(tool.ModuleError, "line 2") as caught:
                tool.read_keys("#\n" + line)
            self.assertNotIn("c0ffee", str(caught.exception))

    def test_reads_a_constant_for_the_layer_of_the_console(self):
        self.assertEqual(tool.read_keys("module-console-2 = " + "ab" * 16),
                         {"module-console-2": b"\xab" * 16})
        with self.assertRaisesRegex(tool.ModuleError, "line 1"):
            tool.read_keys("module-console-2 = " + "ab" * 144)

    def test_refuses_a_key_that_occurs_twice(self):
        with self.assertRaisesRegex(tool.ModuleError, "line 2"):
            tool.read_keys(("kirk1 = " + "01" * 16 + "\n") * 2)


class DecryptTest(unittest.TestCase):
    def test_type_1_gives_the_program(self):
        self.assertEqual(tool.decrypt_module(make_type_1(), KEYS), PROGRAM)

    def test_type_9_gives_the_program(self):
        self.assertEqual(tool.decrypt_module(make_type_9(), KEYS), PROGRAM)

    def test_refuses_a_changed_module_of_type_9(self):
        for at, reason in ((0x10, "SHA-1"), (0x80, "SHA-1"), (0xB0, "SHA-1"), (0xC4, "SHA-1"),
                           (0x12C, "SHA-1"), (0x14F, "SHA-1"), (0x150, "data CMAC")):
            changed = bytearray(make_type_9())
            changed[at] ^= 1
            with self.subTest(hex(at)):
                self.refuse(bytes(changed), reason)

    def test_refuses_a_changed_header_of_type_1(self):
        module = make_type_1()
        for at in (0x10, 0x80, 0xCC, 0xD4, 0xE0, 0x14F):
            changed = bytearray(module)
            changed[at] ^= 1
            with self.subTest(hex(at)):
                self.refuse(bytes(changed), "SHA-1 of the header")

    def refuse(self, module, reason, keys=KEYS):
        with self.assertRaisesRegex(tool.ModuleError, reason):
            tool.decrypt_module(module, keys)

    def test_gives_the_program_without_the_padding(self):
        self.assertEqual(tool.decrypt_module(make_module(), KEYS), PROGRAM)

    def test_refuses_data_that_is_not_a_module(self):
        self.refuse(b"\x7fELF" + bytes(0x200), "not a ~PSP module")
        self.refuse(make_module()[:0x14F], "too short")

    def test_refuses_an_unknown_tag_or_a_missing_key(self):
        self.refuse(make_module(), "0x12345678", {"kirk1": MASTER})
        self.refuse(make_module(), "kirk1", {k: v for k, v in KEYS.items() if k != "kirk1"})

    def test_refuses_a_changed_header(self):
        module = bytearray(make_module())
        module[0x10] ^= 1
        self.refuse(bytes(module), "SHA-1")

    def test_refuses_a_changed_kirk_header(self):
        module = bytearray(make_module())
        module[0xB8] ^= 1
        self.refuse(seal(module), "header CMAC")

    def test_refuses_a_changed_program(self):
        module = bytearray(make_module())
        module[-1] ^= 1
        self.refuse(bytes(module), "data CMAC")

    def test_refuses_a_truncated_program(self):
        self.refuse(make_module()[:-16], "truncated")
        self.refuse(make_module(size=0xFFFFFFF0), "truncated")

    def test_refuses_a_mode_that_it_does_not_support(self):
        self.refuse(make_module(mode=2), "mode 2")

    def test_decrypts_a_module_with_signatures(self):
        self.assertEqual(tool.decrypt_module(make_module(signature=1), KEYS), PROGRAM)

    def test_refuses_an_incorrect_signature(self):
        module = bytearray(make_module(signature=1))
        module[-1] ^= 1
        self.refuse(bytes(module), "data signature")
        module[0xB8] ^= 1
        self.refuse(seal(module), "header signature")


class CommandTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.dir = Path(folder.name)
        self.root = self.dir / "firmware"
        self.root.mkdir()
        (self.root / "keys.txt").write_text(
            "".join(f"{name} = {key.hex()}\n" for name, key in KEYS.items()))
        self.module = self.dir / "DATA.PSP"
        self.module.write_bytes(make_module())
        environment = mock.patch.dict(os.environ, {"PSP_FIRMWARE_DIR": str(self.root)})
        environment.start()
        self.addCleanup(environment.stop)

    def run_tool(self, out):
        self.text = io.StringIO()
        with contextlib.redirect_stdout(self.text), contextlib.redirect_stderr(self.text):
            return tool.main([str(self.module), str(out)])

    def test_writes_the_program_and_reports_its_type(self):
        self.assertEqual(self.run_tool(self.root / "out.elf"), 0)
        self.assertEqual((self.root / "out.elf").read_bytes(), PROGRAM)
        self.assertIn("ELF", self.text.getvalue())

    def test_does_not_write_outside_the_firmware_folder(self):
        for out in (self.dir / "out.elf", self.root / ".." / "out.elf"):
            self.assertEqual(self.run_tool(out), 1)
        self.assertFalse((self.dir / "out.elf").exists())

    def test_does_not_write_over_a_file(self):
        (self.root / "out.elf").write_bytes(b"old")
        self.assertEqual(self.run_tool(self.root / "out.elf"), 1)
        self.assertEqual((self.root / "out.elf").read_bytes(), b"old")

    def test_reports_a_missing_key_file(self):
        (self.root / "keys.txt").unlink()
        self.assertEqual(self.run_tool(self.root / "out.elf"), 1)
        self.assertIn("keys.txt", self.text.getvalue())


if __name__ == "__main__":
    unittest.main()
