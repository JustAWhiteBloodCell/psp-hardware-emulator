#!/usr/bin/env python3
"""Tests for firmware_suite.py, with an invented program and no firmware."""
import contextlib
import errno
import io
import os
import signal
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import firmware_suite as tool
import suite_cases
import suite_driver
import suite_files
import suite_results

# It obeys the options of the emulator that the cases use. `stops` is a case.
PROGRAM = """#!{python}
import os, sys, time
from pathlib import Path
Path(sys.argv[0]).parent.parent.joinpath(f"child-{{os.getpid()}}").touch()
time.sleep({delay})
steps, options = int(sys.argv[5]), sys.argv[6:]
def value(name, count=1):
    at = options.index(name)
    return options[at + 1:at + 1 + count]
folder, interval = value("--pictures", 2)
Path(folder).mkdir()
for frame in range(int(interval), steps // {step} + 1, int(interval)):
    Path(folder, f"frame-{{frame:08}}.ppm").write_bytes(
        b"P6\\n480 272\\n255\\n" + f"{draws} {{frame}}".encode().ljust(480 * 272 * 3)[:{size}])
if "--memory-stick" in options:
    Path(*value("--memory-stick")).open("rb").close()
for name in ("--nand-changes", "--syscon-state", "--memory-stick-changes"):
    if name in options:
        Path(*value(name)).write_text({kept!r})
for at, name in enumerate(options):
    if name == "--save-state":
        Path(options[at + 1]).write_text(f"{state} {{options[at + 2]}}")
if "--load-state" in options:
    Path(*value("--load-state")).read_text()
print("warning: {text}", file=sys.stderr)
if {disappears}:
    sys.exit(0)
if {stops!r} in options[options.index("--pictures") + 1]:
    print("after 5 steps, unknown instruction", file=sys.stderr)
    sys.exit(1)
print(f"{{steps}} steps, the CPU is at 0x88000000")
"""


class SuiteTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.dir = Path(folder.name)
        self.firmware = self.dir / "firmware"
        (self.firmware / "updaters").mkdir(parents=True)
        (self.firmware / "updaters/a.PBP").write_bytes(b"invented updater")
        (self.firmware / "keys.txt").write_text("")
        (self.dir / "bootrom/build").mkdir(parents=True)
        (self.dir / "bootrom/build/bootrom.bin").write_bytes(b"invented boot ROM")
        self.expected = self.dir / "150.txt"
        self.driver = "Mesa 1.0"
        self.program = {"stops": "no case", "text": "one", "draws": "picture", "delay": 0,
                        "state": "state", "size": 480 * 272 * 3, "disappears": False,
                        "kept": "kept"}
        self.replace(os.environ, "PSP_FIRMWARE_DIR", str(self.firmware))
        for module, name, value in (
                (tool, "REPO", self.dir), (tool, "EXPECTED", self.expected),
                (tool, "build", self.build), (tool, "commit", lambda: "abc"),
                (suite_driver, "environment", dict),
                (suite_driver, "software_driver", lambda _: self.driver),
                (suite_files, "UPDATER", suite_files.sha256(self.firmware / "updaters/a.PBP")),
                (suite_files, "make_nand_image", lambda files, leaves: b"image")):
            change = mock.patch.object(module, name, value)
            change.start()
            self.addCleanup(change.stop)

    def replace(self, variables, name, value):
        change = mock.patch.dict(variables, {name: value})
        change.start()
        self.addCleanup(change.stop)

    def build(self, out):
        out.write_text(PROGRAM.format(python=sys.executable, step=suite_cases.STEPS_PER_FRAME,
                                      **self.program))
        out.chmod(0o755)

    def run_suite(self, *arguments):
        self.text = io.StringIO()
        with contextlib.redirect_stdout(self.text), contextlib.redirect_stderr(self.text):
            code = tool.main(list(arguments))
        self.text = self.text.getvalue()
        return code

    def suite_files(self):
        return [path for path in (self.firmware / "suite").rglob("*")
                if path.is_file() and not path.name.startswith("child-")]

    def kept_files(self):
        return {path.name for path in self.suite_files()}

    def children(self):
        paths = (self.firmware / "suite").glob("child-*")
        return [int(path.name.removeprefix("child-")) for path in paths]

    def files_outside(self):
        """Give the contents of all files that a run must not change."""
        return {path: path.read_bytes() for path in self.dir.rglob("*")
                if path.is_file() and self.firmware / "suite" not in path.parents}

    def accept_results(self):
        self.assertEqual(self.run_suite("--update", "first results"), 0, self.text)
        for path in sorted((self.firmware / "suite").rglob("*"), reverse=True):
            path.rmdir() if path.is_dir() else path.unlink()


class ResultTest(SuiteTest):
    def test_the_same_results_are_a_pass_and_leave_no_file(self):
        self.accept_results()
        self.assertEqual(self.run_suite(), 0, self.text)
        self.assertIn("PASS first-start", self.text)
        self.assertIn("total time", self.text)
        self.assertEqual(list((self.firmware / "suite").glob("run-*")), [])

    def test_no_expected_results_are_a_failure(self):
        self.assertEqual(self.run_suite(), 1)
        self.assertIn("no expected results", self.text)

    def test_a_stop_is_a_failure_and_shows_the_reason(self):
        self.accept_results()
        self.program["stops"] = "first-start"
        self.assertEqual(self.run_suite(), 1)
        self.assertIn("unknown instruction", self.text)
        self.assertEqual(self.kept_files(), {"output.txt", f"frame-{suite_cases.FIRST_FRAMES:08}.ppm"})
        self.assertIn("SKIP menu: it needs first-start", self.text)
        self.assertIn("PASS disc", self.text)

    def test_a_changed_warning_is_a_failure(self):
        self.accept_results()
        self.program["text"] = "two"
        self.assertEqual(self.run_suite(), 1)
        self.assertIn("new warning: two", self.text)
        self.assertIn("absent warning: one", self.text)
        self.assertEqual(self.kept_files(), {"output.txt"})

    def test_a_changed_picture_is_a_failure_and_stays(self):
        self.accept_results()
        self.program["draws"] = "different"
        self.assertEqual(self.run_suite(), 1)
        self.assertRegex(self.text, "picture 420: [0-9a-f]{64} -> [0-9a-f]{64}")
        names = {f"frame-{frame:08}.ppm" for case in suite_cases.CASES for frame in case.pictures}
        self.assertEqual(self.kept_files(), {"output.txt", *names})

    def test_an_absent_picture_is_a_failure(self):
        self.accept_results()
        self.program["draws"] = "picture"
        with mock.patch.object(suite_cases, "PICTURE_INTERVAL", 1000):
            self.assertEqual(self.run_suite(), 1)
            self.assertIn("picture 420 is absent or cut off", self.text)
            self.assertEqual(self.run_suite("--update", "a reason"), 1)

    def test_a_different_driver_does_not_excuse_a_changed_picture(self):
        self.accept_results()
        self.driver = "Mesa 2.0"
        self.assertEqual(self.run_suite(), 0)
        self.program["draws"] = "different"
        self.assertEqual(self.run_suite(), 1)
        self.assertIn("driver is Mesa 2.0, but the expected results have Mesa 1.0", self.text)


class AbsentTest(SuiteTest):
    def test_an_absent_file_is_not_a_pass(self):
        self.accept_results()
        for name, help_text in (("firmware/keys.txt", "firmware/README.md"),
                                ("bootrom/build/bootrom.bin", "make -C bootrom"),
                                ("firmware/updaters/a.PBP", "EBOOT.PBP")):
            with self.subTest(name):
                path = self.dir / name
                data = path.read_bytes()
                path.unlink()
                self.assertEqual(self.run_suite(), 2)
                self.assertIn("SKIP all cases", self.text)
                self.assertIn(help_text, self.text)
                path.write_bytes(data)

    def test_refuses_an_updater_with_a_different_hash(self):
        (self.firmware / "updaters/a.PBP").write_bytes(b"different")
        self.assertEqual(self.run_suite(), 2)

    def test_the_updater_is_the_one_of_the_targets(self):
        mock.patch.stopall()
        targets = Path(tool.__file__).parent.parent / "docs/targets.md"
        line, = [line for line in targets.read_text().splitlines() if line.startswith("| 1.50 |")]
        self.assertIn(suite_files.UPDATER, line)


class UpdateTest(SuiteTest):
    def test_shows_the_old_and_the_new_hash(self):
        self.accept_results()
        old = self.expected.read_text()
        self.program["draws"] = "different"
        self.assertEqual(self.run_suite("--update", "new line rules"), 0)
        self.assertRegex(self.text, "picture 420: [0-9a-f]{64} -> [0-9a-f]{64}")
        self.assertNotEqual(self.expected.read_text(), old)
        self.assertIn("reason new line rules", self.expected.read_text())
        self.assertIn("frame-00000420.ppm", self.kept_files())
        self.assertEqual(self.run_suite(), 0, self.text)

    def test_the_sequence_of_the_cases_is_always_the_same(self):
        self.accept_results()
        names = [line[1:-1] for line in self.expected.read_text().splitlines() if line[:1] == "["]
        self.assertEqual(names, [case.name for case in suite_cases.CASES])

    def test_writes_nothing_after_a_stop(self):
        self.program["stops"] = "first-start"
        self.assertEqual(self.run_suite("--update", "a reason"), 1)
        self.assertFalse(self.expected.exists())

    def test_writes_nothing_if_the_two_states_are_different(self):
        self.program["state"] = "{folder}"
        self.assertEqual(self.run_suite("--update", "a reason"), 1)
        self.assertFalse(self.expected.exists())

    def test_writes_nothing_with_a_different_driver(self):
        error = suite_driver.DriverError("this is not the software driver")
        with mock.patch.object(suite_driver, "software_driver", side_effect=error):
            self.assertEqual(self.run_suite("--update", "a reason"), 2)
        self.assertFalse(self.expected.exists())

    def test_needs_a_reason_and_all_cases(self):
        for arguments in (("--update", " "), ("first-start", "--update", "a reason")):
            with self.subTest(arguments), self.assertRaises(SystemExit):
                self.run_suite(*arguments)


class CasesTest(SuiteTest):
    def test_finds_a_state_that_does_not_continue_correctly(self):
        self.accept_results()
        self.program["state"] = "{folder}"
        self.assertEqual(self.run_suite(), 1)
        self.assertIn("FAIL saved-state", self.text)
        self.assertIn("the end state is different", self.text)
        self.assertEqual(self.kept_files(), {"output.txt", "end.state"})

    def test_a_different_change_of_the_stick_is_a_failure_and_stays(self):
        self.accept_results()
        self.program["kept"] = "different"
        self.assertEqual(self.run_suite("memory-stick"), 1)
        self.assertRegex(self.text, "file stick.changes: [0-9a-f]{64} -> [0-9a-f]{64}")
        self.assertEqual(self.kept_files(), {"output.txt", "stick.changes"})

    def test_an_absent_change_of_the_stick_is_a_failure_also_for_an_update(self):
        with mock.patch.object(suite_cases, "STICK_CHANGES", "absent"):
            self.assertEqual(self.run_suite("--update", "a reason"), 1)
        self.assertIn("the file stick.changes is absent", self.text)
        self.assertFalse(self.expected.exists())

    def test_one_case_also_runs_the_cases_that_it_needs(self):
        self.accept_results()
        self.assertEqual(self.run_suite("saved-state"), 2)
        for line in ("PASS first-start", "PASS menu", "PASS saved-state", "SKIP disc: not selected",
                     "NOT COMPLETE"):
            self.assertIn(line, self.text)

    def test_a_failure_is_more_important_than_a_case_that_did_not_run(self):
        self.accept_results()
        self.program["text"] = "two"
        self.assertEqual(self.run_suite("disc"), 1)

    def test_a_case_that_needs_a_changed_case_still_runs(self):
        self.accept_results()
        self.program["text"] = "two"
        self.assertEqual(self.run_suite(), 1)
        self.assertNotIn("SKIP", self.text)

    def test_runs_a_maximum_of_three_programs_at_the_same_time(self):
        self.program["delay"] = 0.1
        running, most, lock = [0], [0], threading.Lock()
        start = suite_cases.Case.start

        def count(case, run):
            with lock:
                running[0] += 1
                most[0] = max(most[0], running[0])
            try:
                return start(case, run)
            finally:
                with lock:
                    running[0] -= 1

        cases = [suite_cases.Case(str(number), 60, {60: "a"}, ()) for number in range(6)]
        with (mock.patch.object(suite_cases.Case, "start", count),
              mock.patch.object(tool, "CASES", cases)):
            self.run_suite()
        self.assertEqual(most[0], 3)


    def test_writes_only_into_its_folder(self):
        self.accept_results()
        self.program["text"] = "two"
        before = self.files_outside()
        self.assertEqual(self.run_suite(), 1)
        self.assertEqual(self.files_outside(), before)


class StopTest(SuiteTest):
    def stop_with(self, number):
        """Send the signal when two programs run."""
        self.program["delay"] = 25

        def send():
            limit = time.monotonic() + 20
            while len(self.children()) < 2 and time.monotonic() < limit:
                time.sleep(0.01)
            os.kill(os.getpid(), number)

        sender = threading.Thread(target=send)
        sender.start()
        start = time.monotonic()
        try:
            return self.run_suite()
        finally:
            self.seconds = time.monotonic() - start
            sender.join()

    def test_a_signal_stops_all_programs_and_removes_the_files(self):
        for number in (signal.SIGINT, signal.SIGTERM):
            with self.subTest(number):
                self.assertEqual(self.stop_with(number), 2)
                self.assertLess(self.seconds, 20)
                self.assertIn("NOT COMPLETE: a person or a program stopped the suite", self.text)
                self.assertEqual(self.suite_files(), [])
                children = self.children()
                self.assertGreaterEqual(len(children), 2)
                for child in children:
                    with self.assertRaises(ProcessLookupError):
                        os.kill(child, 0)
                    (self.firmware / f"suite/child-{child}").unlink()


class ToolErrorTest(SuiteTest):
    def setUp(self):
        self.make_nand_image = suite_files.make_nand_image
        super().setUp()

    def test_a_damaged_updater_gives_one_line(self):
        with mock.patch.object(suite_files, "make_nand_image", self.make_nand_image):
            self.assertEqual(self.run_suite(), 1)
        self.assertRegex(self.text, "(?m)^FAIL the tools made no NAND image: .*PBP")
        self.assertNotIn("Traceback", self.text)

    def test_a_bad_key_is_not_in_the_text(self):
        (self.firmware / "keys.txt").write_text("kirk1 = c0ffee")
        with mock.patch.object(suite_files, "make_nand_image", self.make_nand_image):
            self.assertEqual(self.run_suite(), 1)
            self.assertIn("keys.txt line 1", self.text)
            self.assertNotIn("c0ffee", self.text)
            (self.firmware / "keys.txt").write_bytes(b"kirk1 = \xc0\xff\xee")
            self.assertEqual(self.run_suite(), 1)
            self.assertIn("keys.txt is not a text", self.text)
            self.assertNotIn("0xc0", self.text)


class FullDiskTest(SuiteTest):
    """A full disk must not look like a correct result."""

    def test_a_picture_that_is_cut_off_is_a_failure_also_for_an_update(self):
        self.accept_results()
        before = self.expected.read_text()
        self.program["size"] = 1000
        for arguments in ((), ("--update", "a reason")):
            with self.subTest(arguments):
                self.assertEqual(self.run_suite(*arguments), 1)
                self.assertIn("picture 420 is absent or cut off", self.text)
        self.assertEqual(self.expected.read_text(), before)

    def test_a_program_that_ends_without_its_last_line_is_a_failure(self):
        self.accept_results()
        self.program["disappears"] = True
        self.assertEqual(self.run_suite(), 1)
        self.assertIn("the program stopped early, with exit code 0", self.text)
        self.assertIn("FAIL first-start", self.text)

    def test_shows_the_signal_that_ended_a_program(self):
        self.assertEqual(suite_cases.describe_stop(-9, ""), "signal SIGKILL")
        self.assertEqual(suite_cases.describe_stop(1, "a\nb\n"), "exit code 1: b")

    def test_the_suite_shows_the_reason_and_stops_its_programs(self):
        full = OSError(errno.ENOSPC, "No space left on device")
        with mock.patch.object(suite_cases.Case, "write_output", side_effect=full):
            self.assertEqual(self.run_suite(), 1)
        self.assertRegex(self.text, "(?m)^FAIL .*No space left on device")
        self.assertEqual(self.suite_files(), [])

    def test_a_kept_file_that_is_absent_is_a_failure(self):
        self.accept_results()
        with mock.patch.object(suite_cases, "kept_files", lambda folder: []):
            self.assertEqual(self.run_suite(), 1)


class DifferenceTest(unittest.TestCase):
    def find(self, **changes):
        first = {"steps": 5, "warnings": ["a", "b"], "pictures": {1: "old"}}
        return suite_results.differences(suite_results.Result(**first),
                                         suite_results.Result(**{**first, **changes}))

    def test_finds_each_difference(self):
        self.assertEqual(self.find(), [])
        self.assertEqual(self.find(steps=4), ["the last step is 4, but 5 is expected"])
        self.assertIn("sequence", *self.find(warnings=["b", "a"]))
        self.assertIn("sequence", *self.find(warnings=["a", "b", "b"]))
        self.assertEqual(self.find(pictures={}), ["picture 1: old -> nothing"])

    def test_shows_the_warnings_and_the_pictures_together(self):
        self.assertEqual(self.find(warnings=["a", "b", "c"], pictures={1: "new"}),
                         ["new warning: c", "picture 1: old -> new"])

    def test_refuses_a_line_that_it_does_not_know(self):
        with self.assertRaisesRegex(suite_results.ResultsError, "line 2"):
            suite_results.read("[a]\npicture 1 c0ffee name\n")


class DriverTest(unittest.TestCase):
    def device(self, number):
        return suite_driver.Driver(id=number, info=b"Mesa 1.0"), "invented GPU"

    def test_accepts_only_the_software_driver(self):
        found = [self.device(suite_driver.DRIVER_LLVMPIPE)]
        self.assertEqual(suite_driver.describe(found), "Mesa 1.0, invented GPU")
        for others in ([], [self.device(3)], found * 2):
            with self.assertRaises(suite_driver.DriverError):
                suite_driver.describe(others)


if __name__ == "__main__":
    unittest.main()
