#!/usr/bin/env python3
"""Tests for ipl_blocks.py. They use only invented keys."""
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
import decrypt_psp
import ipl_blocks as tool

LOAD, ENTRY = 0x84000000, 0x84000010
TABLE = bytes(range(0x90))
KEYS = {"kirk1": tool.INVENTED_KEY}
USER_KEYS = {"kirk1": b"\x05" * 16}


def read_memory(blocks, keys=None):
    """Do the work of the boot ROM. Give the data at each start address, and the entry point."""
    memory, checksum, entry, end, start = {}, 0, 0, None, None
    for at in range(0, len(blocks), 4096):
        plain = decrypt_psp.kirk_1(blocks[at:at + 4096], keys or KEYS)
        load, size, entry, previous = struct.unpack_from("<4I", plain)
        assert previous == checksum, "the chain is incorrect"
        data = plain[16:16 + size]
        checksum = sum(struct.unpack(f"<{size // 4}I", data)) & 0xFFFFFFFF
        start = start if load == end else load
        memory[start] = memory.get(start, b"") + data
        end = load + size
        assert bool(entry) == (at + 4096 == len(blocks)), "only the last block has the entry point"
    return memory, entry


def read_blocks(blocks, keys=None):
    memory, entry = read_memory(blocks, keys)
    return memory[LOAD], entry


class BlocksTest(unittest.TestCase):
    def test_the_boot_rom_gets_the_program_back(self):
        for size in (4, tool.DATA_SIZE, tool.DATA_SIZE + 4, 3 * tool.DATA_SIZE - 8):
            program = bytes((at * 7 + at // 256) % 256 for at in range(size))
            blocks = tool.make_blocks(program, LOAD, ENTRY)
            self.assertEqual(len(blocks) % 4096, 0)
            self.assertEqual(read_blocks(blocks), (program, ENTRY))

    def test_the_end_of_the_program_has_a_full_word(self):
        program, _ = read_blocks(tool.make_blocks(b"\x01\x02\x03\x04\x05", LOAD, ENTRY))
        self.assertEqual(program, b"\x01\x02\x03\x04\x05\0\0\0")

    def test_an_empty_program_is_an_error(self):
        with self.assertRaises(tool.BlocksError):
            tool.make_blocks(b"", LOAD, ENTRY)

    def test_the_tables_are_in_the_memory_before_the_start(self):
        keys = {"module-12345678-21": TABLE, "kirk7-21": bytes(16)}
        tables = tool.make_tables(keys, [0x12345678])
        self.assertEqual(tables, struct.pack("<4s3I", b"TABL", 1, 0x12345678, 0x21) + TABLE)
        memory, entry = read_memory(tool.make_blocks(b"code", LOAD, ENTRY, tables))
        self.assertEqual(memory, {tool.TABLES_ADDRESS: tables, LOAD: b"code"})
        self.assertEqual(entry, ENTRY)

    def test_an_absent_table_is_an_error(self):
        with self.assertRaises(decrypt_psp.ModuleError):
            tool.make_tables({}, [0x12345678])

    def test_blocks_with_a_table_stay_in_the_firmware_folder(self):
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stderr(io.StringIO()):
            program, blocks = Path(folder) / "program", Path(folder) / "blocks"
            program.write_bytes(b"code")
            code = tool.main([str(program), "0x84000000", str(blocks), str(blocks) + ".keys",
                              "--tables", "00000000"])
            self.assertEqual((code, blocks.exists()), (1, False))

    def test_the_key_file_has_only_the_invented_key(self):
        self.assertEqual(decrypt_psp.read_keys(tool.key_file()), KEYS)


class UserKeyTest(unittest.TestCase):
    """The folder of the user is invented, and also the key in it."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.firmware = self.root / "firmware"
        self.firmware.mkdir()
        self.write_keys(f"kirk1 = {USER_KEYS['kirk1'].hex()}\n")
        self.program, self.blocks = self.root / "program", self.firmware / "blocks"
        self.program.write_bytes(b"code")
        environment = mock.patch.dict(os.environ, {"PSP_FIRMWARE_DIR": str(self.firmware)})
        environment.start()
        self.addCleanup(environment.stop)

    def write_keys(self, text):
        (self.firmware / "keys.txt").write_text(text)

    def run_tool(self, blocks, *options):
        self.output = io.StringIO()
        with contextlib.redirect_stderr(self.output), contextlib.redirect_stdout(self.output):
            return tool.main([str(self.program), "0x84000000", str(blocks), *map(str, options)])

    def test_the_default_is_the_invented_key(self):
        outside, keys = self.root / "blocks", self.root / "keys"
        self.assertEqual(self.run_tool(outside, keys), 0)
        self.assertEqual(read_blocks(outside.read_bytes()), (b"code", LOAD))
        self.assertEqual(keys.read_text(), tool.key_file())

    def test_the_option_uses_the_key_of_the_user_and_writes_only_the_blocks(self):
        before = set(self.root.rglob("*"))
        self.assertEqual(self.run_tool(self.blocks, "--user-key"), 0)
        self.assertEqual(read_blocks(self.blocks.read_bytes(), USER_KEYS), (b"code", LOAD))
        self.assertEqual(set(self.root.rglob("*")) - before, {self.blocks})
        self.assertEqual(self.output.getvalue(), "")

    def test_an_absent_key_is_an_error(self):
        self.write_keys(f"kirk7-00 = {bytes(16).hex()}\n")
        self.assertEqual(self.run_tool(self.blocks, "--user-key"), 1)
        self.assertIn("keys.txt does not contain kirk1", self.output.getvalue())
        self.assertFalse(self.blocks.exists())

    def test_blocks_with_the_key_of_the_user_stay_in_the_firmware_folder(self):
        outside = self.root / "blocks"
        self.assertEqual(self.run_tool(outside, "--user-key"), 1)
        self.assertIn("the output must be in", self.output.getvalue())
        self.assertFalse(outside.exists())

    def test_the_key_file_is_only_for_the_invented_key(self):
        for options in ([], ["--user-key", self.firmware / "new-keys"]):
            self.assertEqual(self.run_tool(self.blocks, *options), 1, options)
            self.assertIn("the file for the invented key", self.output.getvalue())
            self.assertFalse(self.blocks.exists())


if __name__ == "__main__":
    unittest.main()
