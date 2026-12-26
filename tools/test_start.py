#!/usr/bin/env python3
"""Tests for start.py. They start no other program, and all files are invented."""
import contextlib
import io
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import start as tool


class StartTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.top = Path(folder.name)
        self.updater = self.top / "EBOOT.PBP"
        self.updater.write_bytes(b"invented")
        self.disc = self.top / "game.iso"
        self.disc.write_bytes(b"invented")
        self.commands = []
        self.has_ipl_file = True
        self.version = "2.50"
        self.patch("TOP", self.top)
        self.patch("run", self.run_command)
        self.patch("absent_tools", lambda: [])
        names = frozenset({"kirk1", "module-console-1"})
        self.patch("NAMES", {"1.50": names, "2.50": names})
        self.patch("version_of", lambda _: self.version)

    def patch(self, name, value):
        patcher = mock.patch.object(tool, name, value)
        patcher.start()
        self.addCleanup(patcher.stop)

    def run_command(self, *words, firmware=None):
        words = [str(word) for word in words]
        self.commands.append(words)
        if "tools/ppsspp_keys.py" in words:
            (firmware / "keys.txt").write_text("# text\nkirk1 = 11\nmodule-console-1 = 22\n")
        if "tools/psar.py" in words and self.has_ipl_file:
            ipl = Path(words[-1]) / "ipl"
            ipl.mkdir(parents=True)
            (ipl / "psp_ipl.bin").touch()
        for name in ("tools/nand_image.py", "tools/stick_image.py"):
            if name in words:
                next(Path(w) for w in words if w.endswith((".bin.new", ".img"))
                     and "consoles" in w).touch()
        if words[0].endswith("psp"):
            (Path(words[2]) / "nand.changes").touch()

    def start(self, *words):
        self.text = io.StringIO()
        with contextlib.redirect_stdout(self.text), contextlib.redirect_stderr(self.text):
            return tool.main([str(word) for word in words])

    def used(self, name):
        return [words for words in self.commands if any(w.endswith(name) for w in words)]

    def test_makes_the_console_does_the_setup_and_then_starts_the_disc(self):
        self.assertEqual(self.start(self.updater, self.disc), 0)
        console = str(self.top / "firmware/consoles/psp-250")
        emulator = str(self.top / "target/fast/psp")
        self.assertEqual(self.commands[-2:], [
            [emulator, "--console", console],
            [emulator, "--console", console, "--disc", str(self.disc)]])
        self.assertIn("--invented-regions", self.used("tools/nand_image.py")[0])

    def test_a_second_start_makes_nothing_again(self):
        self.start(self.updater, self.disc)
        self.commands.clear()
        self.assertEqual(self.start(self.updater, self.disc), 0)
        self.assertEqual(self.used(".py"), [])
        self.assertEqual(len(self.used("target/fast/psp")), 1)

    def test_an_updater_without_the_ipl_file_uses_the_other_tool(self):
        self.has_ipl_file, self.version = False, "1.50"
        self.assertEqual(self.start(self.updater), 0)
        self.assertEqual(len(self.used("tools/updater_ipl.py")), 1)

    def test_adds_only_the_absent_names_to_an_old_key_file(self):
        keys = self.top / "firmware/keys.txt"
        keys.parent.mkdir()
        keys.write_text("kirk1 = 99")
        self.start(self.updater)
        self.assertEqual(keys.read_text(), "kirk1 = 99\nmodule-console-1 = 22\n")

    def test_refuses_a_version_that_does_not_start(self):
        self.version = "3.52"
        self.assertEqual(self.start(self.updater), 1)
        self.assertIn("3.52", self.text.getvalue())
        self.assertEqual(self.commands, [])

    def test_tells_the_command_for_an_absent_tool(self):
        self.patch("absent_tools", lambda: ["install this"])
        self.assertEqual(self.start(self.updater), 1)
        self.assertIn("install this", self.text.getvalue())
        self.assertEqual(self.commands, [])

    def test_an_absent_file_is_an_error(self):
        self.assertEqual(self.start(self.top / "absent.pbp"), 1)
        self.assertEqual(self.start(self.updater, self.top / "absent.iso"), 1)
        self.assertEqual(self.commands, [])


if __name__ == "__main__":
    unittest.main()
