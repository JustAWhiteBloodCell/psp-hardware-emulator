#!/usr/bin/env python3
"""Tests for start.py. They start no other program, and all files are invented."""
import contextlib
import io
import itertools
import json
import os
import signal
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import id_storage
import ipl_image
import region_leaves
import setup_events
import setup_programs
import start as tool
from test_ark_files import MODULES, make_release

VERSION_OF = tool.version_of
REAL_NAMES = tool.NAMES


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
        self.ipl_files = ["psp_ipl.bin"]
        self.inputs = {}
        self.version = "2.50"
        self.patch("TOP", self.top)
        self.patch("run", self.run_command)
        self.patch("run", self.run_command, setup_programs)
        self.patch("absent_tools", lambda: [], setup_programs)
        names = frozenset({"kirk1", "module-console-1"})
        self.patch("NAMES", {"1.50": names, "2.50": names, "2.71": names, "3.52": names,
                             "5.50": names | {"psar-names-550"}, "6.61": names | {"psar-names-661"}})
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
        if "tools/name_list_key.py" in words:
            with (self.top / "firmware/keys.txt").open("a") as file:
                file.write(f"psar-names-{self.version.replace('.', '')} = 33\n")
        if "tools/psar.py" in words:
            (Path(words[-1]) / "flash0/kd").mkdir(parents=True)
            if self.version != "1.50":
                (Path(words[-1]) / "flash1/registry").mkdir(parents=True)
            for name in self.ipl_files:
                ipl = Path(words[-1]) / "ipl"
                ipl.mkdir(exist_ok=True)
                (ipl / name).touch()
        for name in ("tools/nand_image.py", "tools/stick_image.py"):
            if name in words:
                folder = next(Path(word) for word in words[3:] if Path(word).is_dir())
                self.inputs[name] = {p.relative_to(folder).as_posix() for p in folder.rglob("*") if p.is_file()}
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

    def start_app(self, *words, answers=("yes",)):
        """Give the exit code and the events."""
        lines = io.StringIO()
        self.patch("take_output", lambda: lines)
        text = "".join(json.dumps({"answer": answer}) + "\n" for answer in answers)
        with mock.patch.object(sys, "stdin", io.StringIO(text)):
            code = self.start("--events", "--setup-only", *words)
        return code, [json.loads(line) for line in lines.getvalue().splitlines()]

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

    def test_the_other_window_applies_to_each_start_of_the_emulator(self):
        self.assertEqual(self.start(self.updater, self.disc, "--sdl-window"), 0)
        self.assertEqual([words[3:] for words in self.commands[-2:]],
                         [["--sdl-window"], ["--sdl-window", "--disc", str(self.disc)]])

    def make_dump(self, size=4096):
        """The bytes are invented."""
        dump = self.top / "my dump.bin"
        dump.write_bytes(bytes(size))
        return dump

    def test_the_boot_rom_applies_to_each_start_of_the_emulator(self):
        dump = self.make_dump()
        self.assertEqual(self.start(self.updater, self.disc, "--boot-rom", dump), 0)
        self.assertEqual([words[3:] for words in self.commands[-2:]],
                         [["--boot-rom", str(dump)], ["--boot-rom", str(dump), "--disc", str(self.disc)]])

    def test_a_relative_path_of_the_boot_rom_gets_its_full_path(self):
        dump = self.make_dump()
        with contextlib.chdir(self.top):
            self.assertEqual(self.start(self.updater, "--boot-rom", dump.name), 0)
        self.assertEqual(self.commands[-1][3:], ["--boot-rom", str(dump.resolve())])

    def test_tells_that_a_boot_rom_is_wrong_before_all_work(self):
        event = self.start_app(self.updater, "--boot-rom", self.top / "absent.bin")[1][-1]
        self.assertEqual((event["code"], event["step"]), ("no-file", None))
        for size in (0, 4095, 4097):
            event = self.start_app(self.updater, "--boot-rom", self.make_dump(size))[1][-1]
            self.assertEqual((event["code"], event["step"]), ("wrong-boot-rom", None))
            self.assertIn(f"my dump.bin has {size} bytes, and a boot ROM has 4096", event["text"])
        self.assertEqual(self.commands, [])
        self.assertFalse((self.top / "firmware/consoles").exists())

    def test_a_console_gets_the_folders_of_flash1_that_its_updater_has(self):
        for version, has_folders in (("2.50", True), ("1.50", False)):
            self.version = version
            self.commands.clear()
            self.assertEqual(self.start(self.updater), 0)
            words = self.used("tools/nand_image.py")[0]
            self.assertEqual("--flash1" in words, has_folders)
            self.assertEqual(any(word.endswith("files/flash1") for word in words), has_folders)

    def test_each_version_gets_the_same_steps_for_the_first_start(self):
        ark = "--ark", make_release(self.top / "ARK4")
        for version, words in (("1.50", ()), ("2.50", ()), ("6.61", ark)):
            self.version = version
            self.assertEqual(self.start(self.updater, *words), 0)
            text = self.text.getvalue()
            self.assertIn("1. If a blue page tells that the settings are corrupted, press the key C.", text, version)
            self.assertIn("This is correct for 1.50 to 1.52. With 6.61, do not press it.", text, version)

    def test_a_second_start_makes_nothing_again(self):
        self.start(self.updater, self.disc)
        self.commands.clear()
        self.assertEqual(self.start(self.updater, self.disc), 0)
        self.assertEqual(self.used(".py"), [])
        self.assertEqual(len(self.used("target/fast/psp")), 1)

    def test_an_updater_without_the_ipl_file_uses_the_other_tool(self):
        self.ipl_files, self.version = [], "1.50"
        self.assertEqual(self.start(self.updater), 0)
        self.assertEqual(len(self.used("tools/updater_ipl.py")), 1)

    def test_the_ipl_can_have_each_name_that_its_updater_gives(self):
        for number, name in enumerate(("psp_ipl.bin", "psp_nandipl.bin", "nandipl_01g.bin")):
            self.ipl_files = [name]
            self.commands.clear()
            self.assertEqual(self.start(self.updater, "--console", self.top / f"firmware/consoles/{number}"), 0)
            nand = self.used("tools/nand_image.py")[0]
            self.assertTrue(nand[nand.index("tools/nand_image.py") + 1].endswith(f"files/ipl/{name}"))
            self.assertEqual(self.used("tools/updater_ipl.py"), [])

    def test_two_ipl_files_are_an_error(self):
        self.ipl_files = ["a.bin", "b.bin"]
        event = self.start_app(self.updater)[1][-1]
        self.assertEqual(event["code"], "unknown-ipl")
        self.assertIn("a.bin, b.bin", event["text"])
        self.assertEqual(self.used("tools/nand_image.py"), [])

    def test_adds_only_the_absent_names_to_an_old_key_file(self):
        keys = self.top / "firmware/keys.txt"
        keys.parent.mkdir()
        keys.write_text("kirk1 = 99")
        self.start(self.updater)
        self.assertEqual(keys.read_text(), "kirk1 = 99\nmodule-console-1 = 22\n")

    def test_a_key_file_with_only_comments_keeps_them(self):
        keys = self.top / "firmware/keys.txt"
        keys.parent.mkdir()
        keys.write_text("# my note\n")
        keys.chmod(0o600)
        self.start(self.updater)
        self.assertEqual(keys.read_text(), "# my note\nkirk1 = 11\nmodule-console-1 = 22\n")
        self.assertEqual(keys.stat().st_mode & 0o777, 0o600)

    def test_a_failure_during_the_write_keeps_the_old_key_file(self):
        keys = self.top / "firmware/keys.txt"
        keys.parent.mkdir()
        keys.write_text("kirk1 = 99\n")
        with mock.patch.object(Path, "replace", side_effect=OSError("no space")):
            self.assertEqual(self.start(self.updater), 1)
        self.assertEqual(keys.read_text(), "kirk1 = 99\n")

    def start_ark(self, *words):
        self.version = "6.61"
        self.ark = make_release(self.top / "ARK4")
        return self.start(self.updater, "--ark", self.ark, *words)

    def test_6_61_gets_the_files_of_ark(self):
        self.assertEqual(self.start_ark(), 0)
        nand = self.used("tools/nand_image.py")[0]
        self.assertTrue(nand[nand.index("tools/nand_image.py") + 1].endswith("DCARK/cipl_01g.bin"))
        self.assertTrue(nand[nand.index("--flash1") + 1].endswith("files/flash1"))
        self.assertEqual(self.inputs["tools/nand_image.py"], {f"kd/{name}" for name in MODULES})
        self.assertEqual(self.inputs["tools/stick_image.py"], {"PSP/SAVEDATA/ARK_01234/FLASH0.ARK"})
        console = self.top / "firmware/consoles/psp-661"
        self.assertEqual((console / "firmware-version").read_text(), "6.61")
        self.assertEqual((console / "custom-firmware").read_text(), "ARK-4")

    def test_6_61_reads_one_key_from_its_updater(self):
        self.start_ark()
        self.assertEqual(self.used("tools/name_list_key.py")[0][-1], str(self.updater))
        keys = (self.top / "firmware/keys.txt").read_text()
        self.assertIn("psar-names-661 = 33", keys)
        self.assertIn("module-console-1 = 22", keys)
        (self.top / "firmware/consoles/psp-661/nand.bin").unlink()
        self.commands.clear()
        self.start_ark()
        self.assertEqual(self.used("tools/name_list_key.py") + self.used("git"), [])

    def test_5_50_reads_one_key_from_its_updater(self):
        self.version = "5.50"
        self.assertEqual(self.start(self.updater, "--boot-rom", self.make_dump()), 0)
        self.assertEqual([words[-1] for words in self.used("tools/name_list_key.py")], [str(self.updater)])
        self.assertIn("psar-names-550 = 33", (self.top / "firmware/keys.txt").read_text())

    def test_the_real_names_of_5_50_have_the_key_of_its_own_updater(self):
        lists = {name for name in REAL_NAMES["5.50"] if name.startswith("psar-names-")}
        self.assertEqual(lists, {"psar-names-550"})

    def test_the_key_of_the_updater_needs_no_network(self):
        keys = self.top / "firmware/keys.txt"
        keys.parent.mkdir()
        keys.write_text("kirk1 = 11\nmodule-console-1 = 22\n")
        self.start_ark()
        self.assertEqual(self.used("git"), [])
        self.assertEqual(len(self.used("tools/name_list_key.py")), 1)

    def test_tells_that_6_61_needs_ark_before_all_work(self):
        self.version = "6.61"
        event = self.start_app(self.updater)[1][-1]
        self.assertEqual((event["code"], event["step"]), ("needs-ark", None))
        self.assertIn(f"{self.updater} --ark", event["text"])
        event = self.start_app(self.updater, "--ark", self.top)[1][-1]
        self.assertEqual((event["code"], event["step"]), ("ark-files", None))
        self.assertIn("cipl_01g.bin", event["text"])
        self.assertEqual(len(event["absent"]), 8)
        self.assertIn("kd/ark_inferno.prx", event["absent"])
        self.assertEqual(self.commands, [])
        self.assertFalse((self.top / "firmware/consoles").exists())

    def test_the_command_for_ark_keeps_the_disc_and_the_console(self):
        self.version = "6.61"
        console = self.top / "firmware/consoles/my psp"
        self.assertEqual(self.start(self.updater, self.disc, "--console", console), 1)
        command = f"start.py {self.updater} {self.disc} --console '{console}' --ark /path/to/ARK4\n"
        self.assertIn(command, self.text.getvalue())

    def test_the_command_for_ark_keeps_the_window(self):
        self.version = "6.61"
        self.assertEqual(self.start(self.updater, "--sdl-window"), 1)
        self.assertIn(f"start.py {self.updater} --sdl-window --ark /path/to/ARK4\n", self.text.getvalue())

    def start_official(self, *words):
        self.version = "6.61"
        return self.start(self.updater, "--boot-rom", self.make_dump(), *words)

    def test_6_61_with_a_dump_gets_no_files_of_ark(self):
        self.assertEqual(self.start_official(self.disc), 0)
        console = self.top / "firmware/consoles/psp-661-official"
        nand = self.used("tools/nand_image.py")[0]
        self.assertTrue(nand[nand.index("tools/nand_image.py") + 1].endswith("files/ipl/psp_ipl.bin"))
        self.assertEqual(self.inputs, {"tools/nand_image.py": set(), "tools/stick_image.py": set()})
        self.assertEqual((console / "firmware-version").read_text(), "6.61")
        self.assertFalse((console / "custom-firmware").exists())
        self.assertFalse((self.top / "firmware/consoles/psp-661").exists())
        for words in self.commands[-2:]:
            self.assertEqual(words[2:5], [str(console), "--boot-rom", str(self.top / "my dump.bin")])

    def test_the_error_for_6_61_names_the_two_ways(self):
        self.version = "6.61"
        self.assertEqual(self.start(self.updater, self.disc), 1)
        for option in ("--ark /path/to/ARK4", "--boot-rom /path/to/dump.bin"):
            self.assertIn(f"start.py {self.updater} {self.disc} {option}\n", self.text.getvalue())
        self.assertIn("docs/dump-your-boot-rom.md", self.text.getvalue())

    def test_the_official_6_61_does_not_start_without_the_dump(self):
        """Without it, the window stays black, and a person does not see why."""
        own = "--console", self.top / "firmware/consoles/my psp"
        for words in ((), own):
            self.assertEqual(self.start_official(*words), 0)
            self.commands.clear()
            event = self.start_app(self.updater, *words)[1][-1]
            self.assertEqual((event["code"], event["step"]), ("needs-boot-rom", None))
            self.assertIn("--boot-rom /path/to/dump.bin", event["text"])
            self.assertEqual(self.commands, [])

    def test_ark_and_the_official_6_61_never_use_the_same_console(self):
        self.start_ark("--console", self.top / "firmware/consoles/ark")
        self.start_official("--console", self.top / "firmware/consoles/official")
        self.commands.clear()
        dump = "--boot-rom", self.top / "my dump.bin"
        for folder, words, firmware in (("ark", dump, "ARK-4"), ("official", ("--ark", self.ark), "official"),
                                        ("official", ("--ark", self.ark, *dump), "official")):
            words = "--console", self.top / "firmware/consoles" / folder, *words
            event = self.start_app(self.updater, *words)[1][-1]
            self.assertEqual((event["code"], event["step"]), ("console-exists", None))
            self.assertIn(firmware, event["text"])
        self.assertEqual(self.commands, [])

    def test_ark_can_also_start_with_the_dump(self):
        self.assertEqual(self.start_ark("--boot-rom", self.make_dump()), 0)
        self.assertEqual(self.commands[-1][2:4], [str(self.top / "firmware/consoles/psp-661"), "--boot-rom"])

    def test_a_stopped_setup_with_ark_leaves_no_mark_on_an_official_console(self):
        console = self.top / "firmware/consoles/mine"
        self.version = "6.61"
        ark = make_release(self.top / "ARK4")
        self.assertEqual(self.start_app(self.updater, "--console", console, "--ark", ark, answers=())[0], 1)
        self.assertEqual(self.start_official("--console", console), 0)
        self.assertFalse((console / "custom-firmware").exists())

    def test_the_versions_without_ark_have_only_one_way(self):
        for version, folder in (("2.71", "psp-271"), ("3.52", "psp-352"), ("5.50", "psp-550")):
            with self.subTest(version):
                self.version = version
                self.examine_one_way(folder)

    def examine_one_way(self, folder):
        event = self.start_app(self.updater)[1][-1]
        self.assertEqual((event["code"], event["step"]), ("needs-boot-rom", None))
        self.assertIn(f"start.py {self.updater} --boot-rom /path/to/dump.bin", event["text"])
        self.assertNotIn("ARK", event["text"])
        self.assertEqual(self.start(self.updater, "--boot-rom", self.make_dump()), 0)
        self.assertTrue((self.top / "firmware/consoles" / folder / "nand.bin").exists())
        self.commands.clear()
        event = self.start_app(self.updater)[1][-1]
        self.assertEqual(event["code"], "needs-boot-rom")
        self.assertIn(f"{folder} has the official firmware {self.version}", event["text"])
        self.assertEqual(self.commands, [])

    def test_check_asks_for_ark_only_with_6_61(self):
        """The launcher app asks for the folder of ARK-4 if needs_ark is true."""
        dump = ("--boot-rom", self.make_dump())
        for version, words in itertools.product(("2.71", "3.52", "5.50"), ((), dump)):
            with self.subTest(version=version, words=words):
                self.version = version
                lines = io.StringIO()
                self.patch("take_output", lambda lines=lines: lines)
                self.assertEqual(self.start("--check", self.updater, *words), 0)
                event = json.loads(lines.getvalue())
                self.assertEqual((event["can_start"], event["needs_ark"]), (words == dump, False))

    def test_a_key_that_no_command_gives_is_an_error_before_the_long_work(self):
        self.patch("NAMES", {"2.50": {"kirk1", "module-1", "module-2"}})
        event = self.start_app(self.updater)[1][-1]
        self.assertEqual((event["code"], event["step"]), ("absent-keys", "keys"))
        self.assertIn("module-1, module-2", event["text"])
        self.assertEqual(self.used("cargo"), [])

    def test_check_accepts_6_61_with_a_dump(self):
        """With a dump, only a console with ARK-4 needs the files of ARK-4."""
        self.version = "6.61"
        dump = "--boot-rom", self.make_dump()
        for words, needs_ark in ((dump, False), ((*dump, "--ark", make_release(self.top / "ARK4")), True)):
            lines = io.StringIO()
            self.patch("take_output", lambda lines=lines: lines)
            self.assertEqual(self.start("--check", self.updater, *words), 0)
            event = json.loads(lines.getvalue())
            self.assertEqual((event["can_start"], event["needs_ark"]), (True, needs_ark))

    def test_a_different_version_refuses_ark(self):
        event = self.start_app(self.updater, "--ark", make_release(self.top / "ARK4"))[1][-1]
        self.assertEqual(event["code"], "cannot-start")
        self.assertIn("6.61", event["text"])
        self.assertEqual(self.commands, [])

    def test_a_complete_console_with_6_61_needs_no_ark(self):
        self.start_ark()
        nand = self.top / "firmware/consoles/psp-661/nand.bin"
        nand.write_bytes(b"old")
        self.commands.clear()
        self.assertEqual(self.start(self.updater), 0)
        self.assertEqual(self.start(self.updater, "--ark", self.top / "absent"), 0)
        self.assertEqual(self.used(".py"), [])
        self.assertEqual(nand.read_bytes(), b"old")

    def test_check_tells_that_6_61_needs_ark(self):
        self.version, release = "6.61", make_release(self.top / "ARK4")
        (release / "PC/MagicMemoryCreator/TM/DCARK/cipl_01g.bin").unlink()
        complete = make_release(self.top / "complete")
        for words, can_start, absent in (((), False, []), (("--ark", release), False, ["cipl_01g.bin"]),
                                         (("--ark", complete), True, [])):
            lines = io.StringIO()
            self.patch("take_output", lambda lines=lines: lines)
            self.assertEqual(self.start("--check", self.updater, *words), 0)
            event = json.loads(lines.getvalue())
            self.assertEqual((event["can_start"], event["needs_ark"]), (can_start, True))
            self.assertEqual(event["absent"], absent)
            self.assertEqual(event["reason"] is None, can_start)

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
        self.version = "5.03"
        self.assertEqual(self.start(self.updater), 1)
        self.assertIn("cannot start firmware 5.03", self.text.getvalue())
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

    def test_the_app_gets_each_step_and_starts_no_emulator(self):
        code, events = self.start_app(self.updater)
        self.assertEqual(code, 0)
        self.assertEqual(events[0]["event"], "steps")
        steps = [step["id"] for step in events[0]["steps"]]
        self.assertEqual(steps, ["programs", "keys", "boot-rom", "emulator", "nand", "stick"])
        for name in ("start", "done"):
            self.assertEqual([e["step"] for e in events if e["event"] == name], steps)
        console = self.top / "firmware/consoles/psp-250"
        self.assertEqual(events[-1], {"event": "ready", "console": str(console)})
        self.assertEqual(self.used("target/fast/psp"), [])

    def test_the_app_gets_only_the_necessary_steps(self):
        self.start_app(self.updater)
        steps = self.start_app(self.updater)[1][0]["steps"]
        self.assertEqual([step["id"] for step in steps], ["programs", "boot-rom", "emulator"])

    def test_the_app_asks_one_time_before_the_network(self):
        events = self.start_app(self.updater)[1]
        asks = [event for event in events if event["event"] == "ask"]
        self.assertEqual([(ask["id"], ask["address"]) for ask in asks], [("network", tool.PPSSPP)])

    def test_no_answer_uses_no_network(self):
        for answers in (("no",), ()):
            code, events = self.start_app(self.updater, answers=answers)
            self.assertEqual((code, events[-1]["code"]), (1, "refused"))
            self.assertEqual(events[-1]["step"], "keys")
        self.assertEqual(self.used("git"), [])

    def test_the_app_gets_the_command_for_absent_programs(self):
        self.patch("absent_tools", lambda: ["install this", "and this"], setup_programs)
        code, events = self.start_app(self.updater)
        self.assertEqual((code, events[-1]["code"]), (1, "absent-programs"))
        self.assertEqual(events[-1]["commands"], ["install this", "and this"])
        self.assertEqual(self.commands, [])

    def test_the_app_gets_a_code_for_a_failure(self):
        def fail(*words, **_):
            if "init" not in words:
                raise subprocess.CalledProcessError(1, [str(word) for word in words])
        self.patch("run", fail)
        self.assertEqual(self.start_app(self.updater)[1][-1]["code"], "no-network")
        keys = self.top / "firmware/keys.txt"
        keys.write_text("kirk1 = 11\nmodule-console-1 = 22\n")
        event = self.start_app(self.updater)[1][-1]
        self.assertEqual((event["code"], event["step"]), ("command-failed", "boot-rom"))

    def test_the_app_gets_a_code_for_a_wrong_file(self):
        event = self.start_app(self.top / "absent.pbp")[1][-1]
        self.assertEqual((event["code"], event["step"], event["commands"]), ("no-file", None, []))
        self.version = "5.03"
        self.assertEqual(self.start_app(self.updater)[1][-1]["code"], "cannot-start")
        self.patch("version_of", VERSION_OF)
        self.assertEqual(self.start_app(self.updater)[1][-1]["code"], "not-an-updater")

    def test_check_tells_the_version_and_changes_nothing(self):
        for version, can_start in (("2.50", True), ("5.03", False)):
            self.version, lines = version, io.StringIO()
            self.patch("take_output", lambda lines=lines: lines)
            self.assertEqual(self.start("--check", self.updater), 0)
            event = json.loads(lines.getvalue())
            self.assertEqual((event["version"], event["can_start"]), (version, can_start))
            self.assertFalse(event["needs_ark"])
            self.assertEqual(event["absent"], [])
            self.assertEqual(event["reason"] is None, can_start)
        self.assertEqual(sorted(p.name for p in self.top.iterdir()), ["EBOOT.PBP", "game.iso"])

    def test_the_folder_of_the_console_has_the_version(self):
        self.start(self.updater)
        console = self.top / "firmware/consoles/my psp"
        self.start_app("--console", console, self.updater)
        for folder in (console, console.with_name("psp-250")):
            self.assertEqual((folder / "firmware-version").read_text(), "2.50")

    def test_refuses_the_folder_of_a_different_console(self):
        console = self.top / "firmware/consoles/mine"
        self.start_app("--console", console, self.updater)
        self.version = "1.50"
        self.assertEqual(self.start_app("--console", console, self.updater)[1][-1]["code"], "console-exists")
        outside = self.start_app("--console", self.top / "mine", self.updater)[1][-1]
        self.assertEqual(outside["code"], "wrong-folder")

    def test_a_stopped_setup_does_not_reserve_the_folder(self):
        console = self.top / "firmware/consoles/mine"
        self.version = "1.50"
        self.assertEqual(self.start_app("--console", console, self.updater, answers=())[0], 1)
        self.version = "2.50"
        code, events = self.start_app("--console", console, self.updater)
        self.assertEqual((code, events[-1]["event"]), (0, "ready"))
        self.assertEqual((console / "firmware-version").read_text(), "2.50")

    def test_a_person_sees_the_address_before_the_network(self):
        self.start(self.updater)
        self.assertEqual(self.text.getvalue().count(tool.PPSSPP), 1)

    def test_sigterm_ends_the_program_and_leaves_no_new_file(self):
        def stop(*words, **options):
            self.run_command(*words, **options)
            if "tools/nand_image.py" in map(str, words):
                os.kill(os.getpid(), signal.SIGTERM)
        self.patch("run", stop)
        self.addCleanup(signal.signal, signal.SIGTERM, signal.getsignal(signal.SIGTERM))
        code, events = self.start_app(self.updater)
        self.assertEqual((code, events[-1]["code"]), (143, "interrupted"))
        files = [path.name for path in (self.top / "firmware/consoles/psp-250").iterdir()]
        self.assertEqual(files, ["firmware-version"])

    def test_keeps_an_old_folder_without_the_compiler(self):
        (self.top / "pspdev/share").mkdir(parents=True)
        self.patch("absent_tools", lambda: [setup_programs.COMPILER], setup_programs)
        with mock.patch.object(Path, "home", return_value=self.top):
            self.assertEqual(self.start(self.updater), 1)
        self.assertIn("mv ", self.text.getvalue())
        self.assertEqual(self.commands, [])

    def test_an_absent_file_is_an_error(self):
        self.assertEqual(self.start(self.top / "absent.pbp"), 1)
        self.assertEqual(self.start(self.updater, self.top / "absent.iso"), 1)
        self.assertEqual(self.commands, [])


if __name__ == "__main__":
    unittest.main()
