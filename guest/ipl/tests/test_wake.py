#!/usr/bin/env python3
"""Tests the return from a sleep on the host. See docs/hardware/wake-up-1.50.md."""
import hashlib
import struct
import subprocess
import unittest
from pathlib import Path

BUILD = Path(__file__).resolve().parent.parent / "build"
# All numbers are invented.
SEED, FUSE_ID = (0x03020100, 0x07060504), (0x89ABCDEF, 0x01234567)


def run(command, *numbers):
    words = [f"{number:x}" for number in numbers]
    result = subprocess.run([BUILD / "host_wake", command, *words], capture_output=True, text=True,
                            check=True, timeout=20)
    return [int(line, 16) for line in result.stdout.split()]


def mask(seed, fuse_id):
    """The number that hides the address. This is the calculation of power.prx."""
    first = struct.unpack("<5I", hashlib.sha1(struct.pack("<2I", *seed)).digest())
    second = struct.pack("<5I", first[0] ^ fuse_id[0], first[1] ^ fuse_id[1], *first[2:])
    total = 0
    for word in struct.unpack("<5I", hashlib.sha1(second).digest()):
        total ^= word
    return total


class AddressTest(unittest.TestCase):
    def test_finds_the_address_that_the_kernel_hid(self):
        for address in (0x89000000, 0x89123458, 0x89FFFFF8):
            for seed, fuse_id in ((SEED, FUSE_ID), ((0, 0), (0, 0)), (FUSE_ID, SEED)):
                hidden = address ^ mask(seed, fuse_id)
                self.assertEqual(run("address", hidden, *seed, *fuse_id), [address])

    def test_a_different_console_does_not_find_it(self):
        hidden = 0x89123458 ^ mask(SEED, FUSE_ID)
        self.assertNotEqual(run("address", hidden, *SEED, FUSE_ID[0] ^ 1, FUSE_ID[1]), [0x89123458])

    def test_refuses_a_number_that_cannot_be_the_address(self):
        good = 0x89123458
        self.assertEqual(run("address", good ^ mask(SEED, FUSE_ID), *SEED, *FUSE_ID), [good])
        for bad in (0, 0x88123458, 0x8A123458, 0x09123458, 0x89123454, 0x89123459):
            self.assertEqual(run("address", bad ^ mask(SEED, FUSE_ID), *SEED, *FUSE_ID), [0], hex(bad))


class ValuesTest(unittest.TestCase):
    def test_puts_each_answer_at_its_place(self):
        words = run("values", 0x21, 0x0030E000, 0x82, 0x17, 0x0456, 0x0789, 0x84001234, 0xC0, 0xFE,
                    0x3C)
        self.assertEqual(words[0], 84)
        places = {0x04: 0xC0, 0x08: 0xFE, 0x14: 0x84001234, 0x18: 0x21, 0x1C: 0x3C, 0x20: 0x0030E000,
                  0x24: 0x82, 0x28: 0x17, 0x2C: 0x0456, 0x30: 0x0789}
        for offset, value in places.items():
            self.assertEqual(words[offset // 4], value, hex(offset))

    def test_the_unknown_values_are_not_old_data(self):
        words = run("values", *[0] * 10)
        self.assertNotIn(0xA5A5A5A5, words)


if __name__ == "__main__":
    unittest.main()
