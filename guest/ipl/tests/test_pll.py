#!/usr/bin/env python3
"""Tests the change of the PLL after a sleep. See docs/own-ipl.md#return-from-sleep."""
import subprocess
import unittest
from pathlib import Path

BUILD = Path(__file__).resolve().parent.parent / "build"


class PllTest(unittest.TestCase):
    def text(self, reads):
        result = subprocess.run([BUILD / "host_pll", str(reads)], capture_output=True, text=True,
                                check=True, timeout=20)
        return result.stdout

    def test_waits_for_the_change(self):
        self.assertEqual(self.text(5), "PLL index: 00000003\n")

    def test_a_change_without_an_end_is_visible(self):
        self.assertEqual(self.text(-1), "PLL index: 00000003, ERROR, the change did not end\n")


if __name__ == "__main__":
    unittest.main()
