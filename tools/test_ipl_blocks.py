#!/usr/bin/env python3
"""Tests for ipl_blocks.py. They use only the invented key."""
import struct
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import decrypt_psp
import ipl_blocks as tool

LOAD, ENTRY = 0x84000000, 0x84000010
KEYS = {"kirk1": tool.INVENTED_KEY}


def read_blocks(blocks):
    """Do the work of the boot ROM. Give the program and the last entry point."""
    program, checksum, entry = b"", 0, 0
    for at in range(0, len(blocks), 4096):
        plain = decrypt_psp.kirk_1(blocks[at:at + 4096], KEYS)
        load, size, entry, previous = struct.unpack_from("<4I", plain)
        assert (load, previous) == (LOAD + len(program), checksum), "the chain is incorrect"
        data = plain[16:16 + size]
        checksum = sum(struct.unpack(f"<{size // 4}I", data)) & 0xFFFFFFFF
        program += data
        assert bool(entry) == (at + 4096 == len(blocks)), "only the last block has the entry point"
    return program, entry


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

    def test_the_key_file_has_only_the_invented_key(self):
        self.assertEqual(decrypt_psp.read_keys(tool.key_file()), KEYS)


if __name__ == "__main__":
    unittest.main()
