#!/usr/bin/env python3
"""Tests for feature_suite.py and feature_results.py. All result files are invented."""
import contextlib
import io
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import feature_results as results
import feature_suite as tool
import stick_image
from feature_results import Kind, Outcome

GOOD = "start threads disc 01050001\nchecks 2\nok one\nmeasure time 11\nok two\nPASS\n"


def read(text):
    return results.read(text, "threads", "disc")


class ReadTest(unittest.TestCase):
    def test_a_complete_file_is_a_pass_with_its_firmware(self):
        self.assertEqual(read(GOOD), Outcome(Kind.PASS, "", "01050001"))

    def test_a_failure_gives_the_first_wrong_check(self):
        text = GOOD.replace("ok one", "fail one expected 1 got 2").replace("ok two", "fail two")
        outcome = read(text.replace("PASS", "FAIL"))
        self.assertEqual((outcome.kind, outcome.reason), (Kind.FAIL, "one expected 1 got 2"))

    def test_a_wrong_check_is_a_failure_also_if_the_last_line_is_pass(self):
        self.assertEqual(read(GOOD.replace("ok two", "fail two")).kind, Kind.FAIL)

    def test_a_last_line_fail_is_a_failure_also_with_no_wrong_check(self):
        self.assertEqual(read(GOOD.replace("PASS", "FAIL")).kind, Kind.FAIL)

    def test_a_refusal_of_the_firmware_has_its_own_result(self):
        text = "start threads disc 01050001\nchecks 2\nmeasure a 1\nrefused load 80020148\nREFUSED\n"
        self.assertEqual(read(text), Outcome(Kind.REFUSED, "load 80020148", "01050001"))
        for wrong in [text.replace("refused load 80020148\n", ""), text.replace("REFUSED", "PASS"),
                      text.replace("measure a 1", "refused load 1")]:
            self.assertEqual(read(wrong).kind, Kind.NO_RESULT, wrong)
        self.assertEqual(read(text.replace("measure a 1", "fail a")).kind, Kind.FAIL)

    def test_a_firmware_without_the_library_is_not_a_failure(self):
        text = "start threads disc 01050001\nchecks 2\nmeasure a 1\nabsent load 8002013a\nNOT RUN\n"
        self.assertEqual(read(text), Outcome(Kind.NOT_RUN, "load 8002013a", "01050001"))
        for wrong in [text.replace("absent load 8002013a\n", ""), text.replace("NOT RUN", "PASS"),
                      text.replace("NOT RUN", "REFUSED"), text.replace("absent", "refused")]:
            self.assertEqual(read(wrong).kind, Kind.NO_RESULT)
        failed = text.replace("measure a 1", "fail a expected 1 got 2")
        self.assertEqual(read(failed.replace("NOT RUN", "FAIL")).kind, Kind.FAIL)

    def test_a_program_that_stopped_gives_its_last_line(self):
        outcome = read(GOOD.removesuffix("ok two\nPASS\n"))
        self.assertEqual(outcome.kind, Kind.NO_RESULT)
        self.assertIn('the last line is "measure time 11"', outcome.reason)

    def test_a_wrong_number_of_checks_is_no_result(self):
        outcome = read(GOOD.replace("ok two\n", ""))
        self.assertEqual(outcome.kind, Kind.NO_RESULT)
        self.assertIn("1 of 2 checks", outcome.reason)

    def test_each_file_with_a_different_form_is_no_result(self):
        for text in ["", "PASS\n", GOOD.replace("threads", "sound"), GOOD.replace(" disc", " stick"),
                     GOOD.replace("checks 2", "checks two"), GOOD.replace("checks 2\n", ""),
                     GOOD.replace("ok one", "yes one"), GOOD.replace("ok one", "ok"),
                     GOOD.replace("ok one", "PASS"), GOOD.replace(" 01050001", ""),
                     "start threads disc 01050001\nchecks 0\nPASS\n"]:
            self.assertEqual(read(text).kind, Kind.NO_RESULT, text)


class ExitCodeTest(unittest.TestCase):
    def test_only_passes_give_zero_and_a_failure_is_more_important_than_a_skip(self):
        for kinds, code in [("PASS PASS", 0), ("PASS FAIL", 1), ("NO_RESULT", 1), ("NOT_STARTED", 1),
                            ("PASS REFUSED", 2), ("PASS NOT_RUN", 2), ("NOT_RUN FAIL", 1), ("", 2)]:
            outcomes = [Outcome(Kind[kind]) for kind in kinds.split()]
            self.assertEqual(results.exit_code(outcomes), code, kinds)


class TableTest(unittest.TestCase):
    def test_has_one_column_for_each_way_and_the_reasons_below(self):
        rows = {"module": [Outcome(Kind.PASS), Outcome(Kind.FAIL, "start got 1")],
                "threads": [Outcome(Kind.NO_RESULT, "the file is empty"), Outcome(Kind.PASS)]}
        self.assertEqual(results.table(rows, ["stick", "disc"]).splitlines(), [
            "feature  stick      disc",
            "module   PASS       FAIL",
            "threads  NO RESULT  PASS",
            "",
            "module, disc: start got 1",
            "threads, stick: the file is empty"])


class CommandTest(unittest.TestCase):
    def run_tool(self, files, *options):
        with tempfile.TemporaryDirectory() as folder:
            for name, text in files.items():
                Path(folder, name).write_bytes(text)
            output = io.StringIO()
            with contextlib.redirect_stdout(output), contextlib.redirect_stderr(output):
                code = tool.main(["--results", folder, *options])
            return code, output.getvalue()

    def test_shows_the_files_of_a_folder(self):
        code, text = self.run_tool({"threads-DISC.TXT": GOOD.encode()}, "--ways", "disc")
        self.assertEqual(code, 2)
        self.assertIn("firmware: devkit version 01050001", text)
        self.assertRegex(text, r"(?m)^threads +PASS$")
        self.assertRegex(text, r"(?m)^module +NOT RUN$")
        self.assertIn("module, disc: there is no file MODULE-DISC.TXT", text)

    def test_reads_the_folder_suite_of_a_stick_image(self):
        with tempfile.TemporaryDirectory() as folder:
            root, image, changes = (Path(folder, name) for name in ["root", "stick", "changes"])
            (root / "SUITE").mkdir(parents=True)
            (root / "SUITE/threads-disc.TXT").write_text(GOOD)
            (root / "OTHER.TXT").write_text("a file of the user")
            stick_image.make_image(root, image)
            output = io.StringIO()
            with contextlib.redirect_stdout(output), contextlib.redirect_stderr(output):
                code = tool.main(["--stick", str(image), str(changes), "--ways", "disc"])
        self.assertRegex(output.getvalue(), r"(?m)^threads +PASS$")
        self.assertEqual(code, 2)

    def test_files_of_two_firmwares_are_an_error(self):
        other = GOOD.replace("threads", "module").replace("01050001", "06060110")
        files = {"THREADS-DISC.TXT": GOOD.encode(), "MODULE-DISC.TXT": other.encode()}
        code, text = self.run_tool(files)
        self.assertEqual(code, 1)
        self.assertIn("the files are from different firmware versions: 01050001, 06060110", text)

    def test_a_file_that_no_feature_has_is_an_error(self):
        code, text = self.run_tool({"THREADS-DISK.TXT": GOOD.encode()})
        self.assertEqual(code, 1)
        self.assertIn("THREADS-DISK.TXT is not a result file", text)

    def test_the_work_folder_of_a_console_has_no_effect(self):
        with tempfile.TemporaryDirectory() as folder:
            Path(folder, "work").mkdir()
            Path(folder, "work/A.BIN").write_bytes(b"data")
            Path(folder, "THREADS-DISC.TXT").write_text(GOOD)
            output = io.StringIO()
            with contextlib.redirect_stdout(output), contextlib.redirect_stderr(output):
                tool.main(["--results", folder, "--ways", "disc"])
        self.assertRegex(output.getvalue(), r"(?m)^threads +PASS$")

    def test_a_file_that_is_not_text_has_no_result(self):
        _, text = self.run_tool({"THREADS-DISC.TXT": b"\xff\x1b[2J\0"}, "--ways", "disc")
        self.assertRegex(text, r"(?m)^threads +NO RESULT$")
        self.assertNotIn("\x1b", text)

    def test_an_absent_folder_or_an_unknown_way_is_an_error(self):
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(tool.main(["--results", "/absent-folder"]), 1)
            with self.assertRaises(SystemExit):
                tool.main(["--results", ".", "--ways", "usb"])


class ConsoleTest(unittest.TestCase):
    """The emulator does not start. `run` gives what a run would give."""

    def run_tool(self, run, *options):
        output = io.StringIO()
        with (tempfile.TemporaryDirectory() as folder,
              mock.patch.object(tool.feature_runs, "run", run),
              mock.patch.object(tool, "prepare", lambda *_: mock.Mock(folder=folder)),
              contextlib.redirect_stdout(output), contextlib.redirect_stderr(output)):
            code = tool.main(["--console", "console", *options])
        return code, output.getvalue()

    def test_shows_the_result_of_each_run(self):
        def run(_, guest, way):
            if (guest.name, way) == ("threads", "disc"):
                return {"SUITE/THREADS-DISC.TXT": GOOD.encode()}
            return Outcome(Kind.REFUSED, "a picture")

        code, text = self.run_tool(run)
        self.assertEqual(code, 2)
        self.assertRegex(text, r"(?m)^threads +REFUSED +PASS +REFUSED$")
        self.assertIn("module, disc: a picture", text)

    def test_one_program_is_never_a_complete_result(self):
        started = []

        def run(_, guest, way):
            started.append((guest.name, way))
            return {"SUITE/THREADS-DISC.TXT": GOOD.encode()}

        code, text = self.run_tool(run, "--only", "threads", "--ways", "disc")
        self.assertEqual(started, [("threads", "disc")])
        self.assertEqual(code, 2)
        self.assertRegex(text, r"(?m)^threads +PASS$")
        self.assertNotIn("module", text)

    def test_a_file_from_a_different_way_is_no_result(self):
        def run(*_):
            return {"SUITE/THREADS-STICK.TXT": GOOD.encode()}

        code, text = self.run_tool(run, "--only", "threads", "--ways", "disc")
        self.assertEqual(code, 1)
        self.assertRegex(text, r"(?m)^threads +NO RESULT$")

    def test_a_work_file_that_stays_does_not_stop_the_suite(self):
        def run(_, guest, way):
            files = {"SUITE/WORK/A.BIN": b"data"}
            if guest.name == "threads":
                files["SUITE/THREADS-DISC.TXT"] = GOOD.encode()
            return files

        code, text = self.run_tool(run, "--ways", "disc")
        self.assertEqual(code, 1)
        self.assertRegex(text, r"(?m)^files-stick +NO RESULT$")
        self.assertRegex(text, r"(?m)^threads +PASS$")
        self.assertIn("files-stick, disc: the program wrote no result file", text)

    def test_an_error_of_a_run_is_an_error_of_the_suite(self):
        def run(*_):
            raise tool.feature_runs.RunError("nand.bin is absent")

        code, text = self.run_tool(run)
        self.assertEqual(code, 1)
        self.assertIn("nand.bin is absent", text)


if __name__ == "__main__":
    unittest.main()
