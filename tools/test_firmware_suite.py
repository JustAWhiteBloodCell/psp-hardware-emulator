#!/usr/bin/env python3
"""Tests for firmware_suite.py, with an invented program and no firmware."""
import contextlib
import io
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import firmware_suite as tool
import suite_cases
import suite_driver
import suite_files
import suite_results

# It obeys the options of the emulator that the cases use. `stops`, `text` and `draws` change it.
PROGRAM = """#!{python}
import sys
from pathlib import Path
steps, options = int(sys.argv[5]), sys.argv[6:]
def value(name, count=1):
    at = options.index(name)
    return options[at + 1:at + 1 + count]
folder, interval = value("--pictures", 2)
Path(folder).mkdir()
for frame in range(int(interval), steps // {step} + 1, int(interval)):
    Path(folder, f"frame-{{frame:08}}.ppm").write_text(f"{draws} {{frame}}")
for name in ("--nand-changes", "--syscon-state"):
    if name in options:
        Path(*value(name)).write_text("kept")
print("warning: {text}", file=sys.stderr)
if {stops}:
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
        self.program = {"stops": False, "text": "one", "draws": "picture"}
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

    def kept_files(self):
        return {path.name for path in (self.firmware / "suite").rglob("*") if path.is_file()}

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
        self.assertEqual(list((self.firmware / "suite").iterdir()), [])

    def test_no_expected_results_are_a_failure(self):
        self.assertEqual(self.run_suite(), 1)
        self.assertIn("no expected results", self.text)

    def test_a_stop_is_a_failure_and_shows_the_reason(self):
        self.accept_results()
        self.program["stops"] = True
        self.assertEqual(self.run_suite(), 1)
        self.assertIn("unknown instruction", self.text)
        self.assertEqual(self.kept_files(), {"output.txt", "frame-00001500.ppm"})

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
        frames = suite_cases.CASES[0].pictures
        names = {f"frame-{frame:08}.ppm" for frame in frames}
        self.assertEqual(self.kept_files(), {"output.txt", *names})

    def test_an_absent_picture_is_a_failure(self):
        self.accept_results()
        self.program["draws"] = "picture"
        with mock.patch.object(suite_cases, "PICTURE_INTERVAL", 1000):
            self.assertEqual(self.run_suite(), 1)
            self.assertIn("picture 420 is absent", self.text)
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

    def test_writes_nothing_after_a_stop(self):
        self.program["stops"] = True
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
