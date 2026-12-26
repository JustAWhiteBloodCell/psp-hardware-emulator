#!/usr/bin/env python3
"""Tests for launcher.py. They start no other program."""
import contextlib
import io
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import launcher as tool


class LauncherTest(unittest.TestCase):
    def setUp(self):
        self.commands = []
        self.installed = []
        self.has_packages = True
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.emulator = Path(folder.name) / "target/fast/psp"
        self.patch(tool, "EMULATOR", self.emulator)
        self.patch(tool.start, "TOP", Path(folder.name))
        self.patch(tool.start, "run", lambda *words: self.commands.append([str(word) for word in words]))
        self.patch(tool, "run", lambda *words: self.commands.append([str(word) for word in words]))
        self.patch(tool, "has_packages", lambda: self.has_packages)
        self.patch(tool.setup_programs, "absent_tools", list)
        self.patch(tool.setup_programs, "install", self.install)

    def patch(self, module, name, value):
        patch = mock.patch.object(module, name, value)
        patch.start()
        self.addCleanup(patch.stop)

    def install(self, commands):
        self.installed += commands
        self.has_packages = True

    def main(self, *argv):
        with contextlib.redirect_stdout(io.StringIO()):
            return tool.main(argv)

    def test_builds_the_app_and_then_starts_it(self):
        self.assertEqual(self.main(), 0)
        build, start = self.commands
        self.assertEqual(build[:2], ["cargo", "build"])
        self.assertEqual(start, [str(tool.APP)])
        self.assertEqual(self.installed, [])

    def test_an_old_emulator_becomes_new_before_the_app_starts(self):
        self.emulator.parent.mkdir(parents=True)
        self.emulator.touch()
        self.assertEqual(self.main(), 0)
        _, emulator, start = self.commands
        self.assertEqual(emulator, "cargo build --profile fast --locked -p psp".split())
        self.assertEqual(start, [str(tool.APP)])

    def test_does_not_start_the_app_after_only_a_build(self):
        self.assertEqual(self.main("--build-only"), 0)
        self.assertEqual(len(self.commands), 1)

    def test_installs_all_absent_programs_with_one_question(self):
        self.has_packages = False
        self.patch(tool.setup_programs, "absent_tools", lambda: ["rust"])
        self.assertEqual(self.main(), 0)
        self.assertEqual(self.installed, ["rust", tool.PACKAGES])

    def test_does_not_build_without_the_packages(self):
        self.has_packages = False
        self.patch(tool.setup_programs, "install", lambda _: None)
        self.assertIn(tool.PACKAGES, self.main())
        self.assertEqual(self.commands, [])


if __name__ == "__main__":
    unittest.main()
