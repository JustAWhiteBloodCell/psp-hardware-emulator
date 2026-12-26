#!/usr/bin/env python3
"""Tests for setup_programs.py. The started programs are small commands of the system."""
import os
import signal
import subprocess
import sys
import tempfile
import threading
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import setup_programs as tool


class Stop(Exception):
    pass


class RunTest(unittest.TestCase):
    def test_an_error_of_the_program_is_an_error(self):
        tool.run("true")
        with self.assertRaises(subprocess.CalledProcessError):
            tool.run("false")

    def test_a_stop_waits_until_the_program_removed_its_files(self):
        def stop(*_):
            raise Stop
        old = signal.signal(signal.SIGTERM, stop)
        self.addCleanup(signal.signal, signal.SIGTERM, old)
        threading.Timer(0.3, os.kill, [os.getpid(), signal.SIGTERM]).start()
        with tempfile.TemporaryDirectory() as folder:
            file = Path(folder) / "part"
            with self.assertRaises(Stop):
                tool.run("sh", "-c", f"trap 'sleep 0.3; rm {file}; exit' TERM; touch {file}; "
                         "while :; do sleep 0.05; done")
            self.assertFalse(file.exists())


if __name__ == "__main__":
    unittest.main()
