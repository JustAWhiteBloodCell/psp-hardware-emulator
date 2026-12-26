#!/usr/bin/env python3
"""Tests which starts the IPL refuses. See docs/own-ipl.md#power."""
import subprocess
import unittest
from pathlib import Path

BUILD = Path(__file__).resolve().parent.parent / "build"


class PowerTest(unittest.TestCase):
    def lines(self, answers):
        result = subprocess.run([BUILD / "host_power", answers], capture_output=True, text=True,
                                check=True, timeout=20)
        return result.stdout.splitlines()

    def test_a_cold_start_continues(self):
        self.assertEqual(self.lines("cold"), ["syscon: version 00000000", "start"])

    def test_a_return_from_sleep_stops(self):
        self.assertEqual(self.lines("resume")[1:],
                         ["start reason: ERROR, a return from sleep is not possible", "stop"])

    def test_an_absent_reason_stops(self):
        self.assertEqual(self.lines("no reason")[1:],
                         ["start reason: ERROR, no answer from syscon", "stop"])

    def test_an_absent_version_stops(self):
        self.assertEqual(self.lines("no version"), ["syscon: ERROR, no answer", "stop"])


if __name__ == "__main__":
    unittest.main()
