#!/usr/bin/env python3
"""Tests the start of the main memory on the host. See docs/own-ipl.md#tests."""
import subprocess
import unittest
from pathlib import Path

BUILD = Path(__file__).resolve().parent.parent / "build"


class MemoryTest(unittest.TestCase):
    # See docs/hardware/ipl-1.50.md#7-main-memory-controller and #10-main-memory-commands
    WRITES = """1c100050 00007000
1d000030 0000ff10
1d000038 00000000
1d000030 11110410
1d000044 00000000
1d000034 00000007
1d000040 0000001a
1d000040 00000018
1d000040 00000020
1d00002c 80000004
1d000024 00000400
1d000020 00008025
1d000024 00000000
1d000020 00008022
1d000024 00000000
1d000020 00008022
1d000024 00000031
1d000020 00008020
1d000024 00020020
1d000020 00008020
"""

    def test_the_main_memory_starts_with_the_sequence_of_the_page(self):
        result = subprocess.run([BUILD / "host_memory"], capture_output=True, text=True, check=True)
        self.assertEqual(result.stdout, self.WRITES)


if __name__ == "__main__":
    unittest.main()
