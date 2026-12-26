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
import id_storage
import ipl_image
import region_leaves
import setup_programs
import start as tool

VERSION_OF = tool.version_of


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
        self.patch("run", self.run_command, setup_programs)
        self.patch("absent_tools", lambda: [], setup_programs)
        names = frozenset({"kirk1", "module-console-1"})
        self.patch("NAMES", {"1.50": names, "2.50": names})
        self.patch("version_of", lambda _: self.version)

    def patch(self, name, value, module=tool):
        patcher = mock.patch.object(module, name, value)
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
                next(Path(w) for w in words if w.endswith((".bin.new", ".img", ".img.new"))
                     and "consoles" in w).touch()
        if words[0] == "curl":
            Path(words[words.index("--output") + 1]).write_bytes(b"invented")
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

    def test_a_failure_during_the_write_keeps_the_old_key_file(self):
        keys = self.top / "firmware/keys.txt"
        keys.parent.mkdir()
        keys.write_text("kirk1 = 99\n")
        with mock.patch.object(Path, "replace", side_effect=OSError("no space")):
            self.assertEqual(self.start(self.updater), 1)
        self.assertEqual(keys.read_text(), "kirk1 = 99\n")

    def test_an_unfinished_image_gets_a_different_name(self):
        self.start(self.updater)
        for name in ("nand_image", "stick_image"):
            words = " ".join(self.used(f"tools/{name}.py")[0])
            self.assertIn(".new", words)

    def test_tells_that_an_old_console_cannot_read_a_disc(self):
        nand = self.top / "firmware/consoles/psp-250/nand.bin"
        nand.parent.mkdir(parents=True)
        nand.write_bytes(self.image())
        self.assertEqual(self.start(self.updater, self.disc), 1)
        self.assertIn("psp-250", self.text.getvalue())
        self.assertEqual(self.used("target/fast/psp"), [])
        nand.write_bytes(self.image(region_leaves.make_leaves(region_leaves.CODES)))
        self.assertEqual(self.start(self.updater, self.disc), 0)

    def image(self, leaves=None):
        pages = id_storage.FIRST_PAGE + 2 * ipl_image.PAGES_PER_BLOCK
        image = bytearray(b"\xff" * pages * (ipl_image.PAGE + ipl_image.SPARE))
        if leaves:
            id_storage.add_storage(image, leaves)
        return image

    def test_an_interruption_shows_no_traceback(self):
        self.patch("run", mock.Mock(side_effect=KeyboardInterrupt))
        self.assertEqual(self.start(self.updater), 130)
        self.assertIn("same command", self.text.getvalue())

    def test_the_error_of_a_wrong_updater_has_the_name_of_the_file(self):
        self.patch("version_of", VERSION_OF)
        self.assertEqual(self.start(self.disc), 1)
        self.assertIn("game.iso", self.text.getvalue())

    def test_an_updater_without_a_version_is_1_00(self):
        self.patch("version_of", VERSION_OF)
        with mock.patch.object(tool, "check_updater", return_value="updater, version not stated"):
            self.assertEqual(self.start(self.updater), 1)
        self.assertIn("cannot start firmware 1.00", self.text.getvalue())

    def test_refuses_a_version_that_does_not_start(self):
        self.version = "3.52"
        self.assertEqual(self.start(self.updater), 1)
        self.assertIn("3.52", self.text.getvalue())
        self.assertEqual(self.commands, [])

    def test_an_old_rust_is_not_sufficient(self):
        self.patch("TOP", self.top, setup_programs)
        (self.top / "Cargo.toml").write_text('rust-version = "1.101"\n')
        for text, is_new in (("cargo 1.85.0 (d73d2caf9 2024-12-31)", False), ("cargo 1.101.0", True),
                             ("cargo 2.0.0", True), ("", False)):
            with self.subTest(text):
                self.assertEqual(setup_programs.is_new_rust(text), is_new)

    def test_installs_the_absent_programs_after_a_question(self):
        absent = [["install this"], []]
        self.patch("absent_tools", lambda: absent.pop(0), setup_programs)
        with mock.patch("builtins.input", return_value=""):
            self.assertEqual(self.start(self.updater), 0)
        self.assertEqual(self.commands[0], ["sh", "-c", "install this"])

    def test_installs_nothing_without_an_answer(self):
        self.patch("absent_tools", lambda: ["install this"], setup_programs)
        with mock.patch("builtins.input", side_effect=EOFError):
            self.assertEqual(self.start(self.updater), 1)
        self.assertIn("install this", self.text.getvalue())
        self.assertEqual(self.commands, [])

    def test_stops_if_a_program_is_still_absent(self):
        self.patch("absent_tools", lambda: ["install this"], setup_programs)
        with mock.patch("builtins.input", return_value=""):
            self.assertEqual(self.start(self.updater), 1)
        self.assertEqual(self.commands, [["sh", "-c", "install this"]])

    def test_loads_an_updater_from_a_web_address_one_time(self):
        for _ in range(2):
            self.assertEqual(self.start("https://invented.example/EBOOT.PBP"), 0)
        self.assertEqual(len(self.used("curl")), 1)

    def test_installs_before_it_loads_an_updater(self):
        absent = [["install curl"], [], []]
        self.patch("absent_tools", lambda: absent.pop(0), setup_programs)
        with mock.patch("builtins.input", return_value=""):
            self.assertEqual(self.start("https://invented.example/EBOOT.PBP"), 0)
        self.assertEqual([words[0] for words in self.commands[:2]], ["sh", "curl"])

    def test_loads_a_wrong_file_from_an_address_again(self):
        self.patch("version_of", VERSION_OF)
        for _ in range(2):
            self.assertEqual(self.start("https://invented.example/EBOOT.PBP"), 1)
        self.assertEqual(len(self.used("curl")), 2)

    def test_removes_the_second_line_of_a_double_key_name(self):
        keys = self.top / "firmware/keys.txt"
        keys.parent.mkdir()
        keys.write_text("# text\nkirk1 = 99\nmodule-console-1 = 88\nkirk1 = 99\n")
        self.assertEqual(self.start(self.updater), 0)
        self.assertEqual(keys.read_text(), "# text\nkirk1 = 99\nmodule-console-1 = 88\n")

    def test_an_absent_file_is_an_error(self):
        self.assertEqual(self.start(self.top / "absent.pbp"), 1)
        self.assertEqual(self.start(self.updater, self.top / "absent.iso"), 1)
        self.assertEqual(self.commands, [])


if __name__ == "__main__":
    unittest.main()
