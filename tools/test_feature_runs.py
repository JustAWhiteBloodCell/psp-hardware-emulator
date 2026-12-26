#!/usr/bin/env python3
"""Tests for feature_runs.py. A small script takes the place of the emulator."""
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import feature_runs as tool
import invented_disc
import stick_changes
from feature_results import Kind

LAST_LINE = "5555550000 steps, the CPU is at 0x880402ec\n"
READS = "disc: the guest read the sectors 16-28, 40\n"
EMULATOR = """#!/bin/sh
printf '%s\\n' "$@" > {folder}/arguments
while [ "$1" != --nand-changes ]; do shift; done
cp "$2" {folder}/seen
echo "changed by the run" > "$2"
while [ "$1" != --memory-stick ]; do shift; done
cp "$2" {folder}/stick
echo "1 steps, the CPU is at 0x1"
"""


def judge(text=LAST_LINE + READS, code=0, program=(27, 28), is_picture_new=True):
    return tool.judge(tool.End(code, text, program, is_picture_new), "disc")


class JudgeTest(unittest.TestCase):
    def test_a_program_that_the_firmware_read_and_did_not_start_is_refused(self):
        self.assertEqual(judge().kind, Kind.REFUSED)

    def test_each_absent_fact_is_not_a_refusal(self):
        for outcome in [judge(program=(27, 29)), judge(is_picture_new=False), judge(text=LAST_LINE),
                        judge(text=LAST_LINE + "disc: the guest read no sector\n"),
                        judge(text=LAST_LINE + READS.replace("disc", "Memory Stick")),
                        judge(text=READS), judge(code=1)]:
            self.assertEqual(outcome.kind, Kind.NOT_STARTED)
            self.assertTrue(outcome.reason)

    def test_a_stop_of_the_emulator_gives_its_last_line(self):
        outcome = judge(text="warning: a\nthe CPU stopped at 0x1: a fault\n", code=1)
        self.assertIn("the CPU stopped at 0x1: a fault", outcome.reason)


class InputTest(unittest.TestCase):
    def test_reads_a_button_and_a_frame_from_each_line(self):
        text = "# a comment\n\ndown 700\ncross 800\n"
        self.assertEqual(tool.read_presses(text), (("down", 700), ("cross", 800)))

    def test_refuses_a_line_with_a_different_form(self):
        for text in ["down", "down x", "down 1 2", "down 0", "down -1"]:
            with self.assertRaises(tool.RunError):
                tool.read_presses(text)

    def test_the_files_with_the_buttons_are_correct(self):
        folder = Path(__file__).resolve().parent / "feature_suite"
        for name, count in {"150-presses.txt": 4, "661-ark-presses.txt": 3}.items():
            self.assertEqual(len(tool.read_presses((folder / name).read_text())), count)

    def test_finds_the_sectors_of_the_program_in_an_image(self):
        program = b"\x7fELF" + bytes(range(1, 256)) * 9
        image = invented_disc.make_image("a", "1.00", program)
        self.assertEqual(tool.sectors_of(image, program, 2048), (27, 28))
        with self.assertRaises(tool.RunError):
            tool.sectors_of(image, b"absent", 2048)


class ButtonPlanTest(unittest.TestCase):
    NAMES = {"up", "right", "down", "left", "triangle", "circle", "cross", "square", "select",
             "start", "l", "r"}

    def test_each_button_is_alone_and_the_stick_goes_in_each_direction(self):
        last, plan = tool.press_all(1000)
        presses = [plan[at + 1:at + 4] for at, part in enumerate(plan) if part == "--press"]
        moves = [plan[at + 1:at + 5] for at, part in enumerate(plan) if part == "--move-stick"]
        self.assertEqual({name for name, *_ in presses}, self.NAMES)
        self.assertEqual({(x, y) for x, y, *_ in moves}, {(0, 128), (255, 128), (128, 0), (128, 255)})
        frames = sorted(tuple(part[-2:]) for part in presses + moves)
        self.assertGreater(frames[0][0], 1000)
        self.assertGreater(last, frames[-1][1])
        for (_, end), (start, _) in zip(frames, frames[1:]):
            self.assertGreater(start - end, 2)


class WakeUpTest(unittest.TestCase):
    GUEST = Path("sleep")

    def test_the_switch_ends_the_sleep_after_the_start_on_each_way(self):
        setup = tool.Setup(*[Path("x")] * 5, {}, presses=(("cross", 500),))
        for way, start in {"disc": tool.DISC_START, "stick": 500, "iso": 500}.items():
            last, plan = tool.options(setup, self.GUEST, way)
            at = plan.index("power")
            first, end = plan[at + 1:at + 3]
            self.assertEqual(plan.count("power"), 1)
            self.assertGreater(first, start)
            self.assertGreater(end, first)
            self.assertGreaterEqual(last, end + tool.FRAMES_AFTER_WAKE_UP)

    def test_a_different_program_gets_no_press_of_the_switch(self):
        self.assertNotIn("power", tool.options(None, Path("clock"), "disc")[1])


class DialogTest(unittest.TestCase):
    GUEST = Path("dialogs")

    def options(self, way):
        setup = tool.Setup(*[Path("x")] * 5, {}, presses=(("down", 500),))
        last, plan = tool.options(setup, self.GUEST, way)
        presses = [plan[at + 1:at + 4] for at, part in enumerate(plan) if part == "--press"]
        return last, [press for press in presses if press[0] != "down"]

    def test_the_presses_are_the_same_on_each_way_and_come_after_the_start(self):
        for way, start in {"disc": tool.DISC_START, "stick": 500, "iso": 500}.items():
            last, presses = self.options(way)
            self.assertEqual([button for button, *_ in presses],
                             [button for group in tool.DIALOG_PRESSES for button in group])
            self.assertGreater(presses[0][1], start)
            self.assertGreater(last, presses[-1][2])

    def test_each_press_is_alone(self):
        _, presses = self.options("disc")
        for (_, _, end), (_, start, _) in zip(presses, presses[1:]):
            self.assertGreater(start - end, 2)

    def test_a_message_gets_the_two_buttons_that_can_close_it(self):
        self.assertEqual(set(tool.DIALOG_PRESSES[0]), {"cross", "circle"})

    def test_a_different_program_gets_no_press(self):
        self.assertNotIn("--press", tool.options(None, Path("clock"), "disc")[1])


class RunTest(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.folder = Path(self.temporary.name)
        for name, data in {"console/nand.bin": b"nand", "console/nand.changes": b"changes",
                           "console/syscon": b"syscon",
                           "psp": EMULATOR.format(folder=self.folder).encode(),
                           "program/build/PROGRAM.ISO": invented_disc.make_image("a", "1.00", b"x"),
                           "program/build/EBOOT.BIN": b"x",
                           "program/build/stick/PSP/GAME/PROGRAM/EBOOT.PBP": b"x" * 9}.items():
            path = self.folder / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        (self.folder / "psp").chmod(0o755)

    def run_way(self, way, presses=None, stick_files=None):
        setup = tool.Setup(self.folder / "psp", Path("boot"), Path("keys"), self.folder / "console",
                           self.folder / "runs", {"PATH": "/usr/bin:/bin"}, presses, stick_files)
        return tool.run(setup, self.folder / "program", way)

    def arguments(self):
        return (self.folder / "arguments").read_text().split("\n")

    def test_the_disc_starts_with_no_button_and_the_folder_of_the_user_stays(self):
        outcome = self.run_way("disc")
        self.assertEqual(outcome.kind, Kind.NOT_STARTED)
        arguments = self.arguments()
        self.assertIn(str(self.folder / "program/build/PROGRAM.ISO"), arguments)
        self.assertNotIn("--press", arguments)
        self.assertEqual((self.folder / "seen").read_bytes(), b"changes")
        self.assertEqual((self.folder / "console/nand.changes").read_bytes(), b"changes")
        self.assertNotIn(str(self.folder / "console/nand.changes"), arguments)

    def test_the_stick_needs_the_buttons_of_the_menu(self):
        outcome = self.run_way("stick")
        self.assertEqual(outcome.kind, Kind.NOT_RUN)
        self.assertIn("--presses", outcome.reason)
        self.assertFalse((self.folder / "arguments").exists())
        self.assertEqual(self.run_way("stick", (("down", 7),)).kind, Kind.NOT_STARTED)
        text = " ".join(self.arguments())
        self.assertIn("--press down 7 11", text)
        self.assertNotIn("--disc", text)

    def test_a_program_of_the_stick_that_reads_the_disc_gets_it_after_its_start(self):
        (self.folder / "program").rename(self.folder / "files-disc")
        for path in sorted(self.folder.glob("files-disc/build/**/PROGRAM*")):
            path.rename(path.with_name(path.name.replace("PROGRAM", "FILES-DISC")))
        setup = tool.Setup(self.folder / "psp", Path("boot"), Path("keys"), self.folder / "console",
                           self.folder / "runs", {"PATH": "/usr/bin:/bin"}, (("down", 7),))
        tool.run(setup, self.folder / "files-disc", "stick")
        text = " ".join(self.arguments())
        self.assertRegex(text, r"--disc \S+/FILES-DISC.ISO --remove-disc 1 157 ")

    def files_of_the_stick(self):
        return stick_changes.read_files((self.folder / "stick").read_bytes())

    def test_the_iso_is_the_only_game_on_its_stick(self):
        self.assertIn("--presses", self.run_way("iso").reason)
        self.assertEqual(self.run_way("iso", (("down", 7),)).kind, Kind.NOT_STARTED)
        self.assertEqual(set(self.files_of_the_stick()), {"ISO/PROGRAM.ISO"})
        text = " ".join(self.arguments())
        self.assertIn("--press down 7 11", text)
        self.assertNotIn("--disc", text)

    def test_each_stick_gets_the_files_of_the_firmware(self):
        extra = self.folder / "extra"
        (extra / "PSP/GAME").mkdir(parents=True)
        (extra / "PSP/FIRMWARE.BIN").write_bytes(b"firmware")
        program = {"stick": "PSP/GAME/PROGRAM/EBOOT.PBP", "iso": "ISO/PROGRAM.ISO"}
        for way, path in program.items():
            self.run_way(way, (("down", 7),), extra)
            self.assertEqual(set(self.files_of_the_stick()), {"PSP/FIRMWARE.BIN", path})
        self.assertFalse((extra / "PSP/GAME/PROGRAM").exists())

    def test_old_results_in_the_files_of_the_firmware_are_an_error(self):
        (self.folder / "extra/suite").mkdir(parents=True)
        with self.assertRaises(tool.RunError):
            self.run_way("disc", None, self.folder / "extra")

    def test_a_program_that_is_not_built_did_not_run(self):
        (self.folder / "program/build/PROGRAM.ISO").unlink()
        outcome = self.run_way("disc")
        self.assertEqual(outcome.kind, Kind.NOT_RUN)
        self.assertIn("guest/test.sh", outcome.reason)

    def test_a_feature_without_a_program_did_not_run(self):
        shutil.rmtree(self.folder / "program")
        self.assertEqual(self.run_way("disc").reason, "no program exists")

    def test_only_the_files_for_a_person_stay_after_a_run(self):
        self.run_way("disc")
        names = {path.name for path in (self.folder / "runs/program-disc").iterdir()}
        self.assertNotIn("stick.img", names)
        self.assertIn("output.txt", names)

    def test_an_absent_nand_is_an_error(self):
        (self.folder / "console/nand.bin").unlink()
        with self.assertRaises(tool.RunError):
            self.run_way("disc")


if __name__ == "__main__":
    unittest.main()
