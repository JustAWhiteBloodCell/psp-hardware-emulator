#!/usr/bin/env python3
"""Tests the exchange with syscon on the host. See docs/own-ipl.md#tests."""
import subprocess
import unittest
from pathlib import Path

BUILD = Path(__file__).resolve().parent.parent / "build"


class SysconTest(unittest.TestCase):
    def read(self, fault):
        result = subprocess.run([BUILD / "host_syscon", fault], capture_output=True, text=True,
                                check=True, timeout=20)
        return result.stdout.strip()

    def test_reads_an_answer(self):
        self.assertEqual(self.read("none"), "11 22 33 44, exchanges 1, status 01")

    def test_sends_the_command_again_if_syscon_asks_for_it(self):
        self.assertEqual(self.read("again"), "11 22 33 44, exchanges 3, status 01")

    def test_sends_data_with_a_command(self):
        self.assertEqual(self.read("argument"), "11 22 33 44, exchanges 1, status 01")

    def test_an_incorrect_answer_is_an_error(self):
        for fault in ("silent", "checksum", "overrun", "refused"):
            self.assertEqual(self.read(fault), "no answer", fault)


if __name__ == "__main__":
    unittest.main()
