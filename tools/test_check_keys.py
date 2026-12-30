#!/usr/bin/env python3
"""Tests for check_keys.py. All keys are invented."""
import contextlib
import io
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_keys as tool
from decrypt_psp import key_size

SECRET = "5a"
FOR_1_50 = tool.UPDATER | tool.FILES_1_50


class CheckKeysTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.file = Path(folder.name) / "keys.txt"
        environment = mock.patch.dict(os.environ, {"PSP_FIRMWARE_DIR": folder.name})
        environment.start()
        self.addCleanup(environment.stop)

    def run_tool(self, names):
        self.file.write_text("".join(f"{name} = {SECRET * key_size(name)}\n" for name in names))
        return self.run_again()

    def run_again(self):
        output = io.StringIO()
        with contextlib.redirect_stdout(output), contextlib.redirect_stderr(output):
            code = tool.main([])
        self.assertNotIn(SECRET * 2, output.getvalue())
        return code, output.getvalue()

    def test_a_file_for_1_50_is_sufficient_for_only_this_version(self):
        code, text = self.run_tool(FOR_1_50)
        self.assertEqual(code, 0)
        self.assertRegex(text, r"(?m)^complete +firmware 1\.50 to 1\.52$")
        self.assertRegex(text, r"(?m)^not complete +firmware 2\.00 to 2\.50$")
        self.assertIn("absent: module-console-1", text)

    def test_6_61_needs_no_table_for_its_modules(self):
        """The firmware brings its own tables, and a page has the paths of nand_image.py."""
        setup = tool.UPDATER | tool.CONSOLE | tool.ALL_SLOTS | {
            "module-0b000000-4e", "kirk1-ecdsa", "kirk17-curve", "psar-names-661"}
        _, text = self.run_tool(setup)
        self.assertRegex(text, r"(?m)^complete +firmware 6\.61$")
        _, text = self.run_tool(setup - {"kirk17-curve"})
        self.assertRegex(text, r"(?m)^not complete +firmware 6\.61$")

    def test_2_71_needs_the_table_of_its_list(self):
        setup = tool.UPDATER | tool.CONSOLE | tool.ALL_SLOTS | {"module-16d59e03-62"}
        _, text = self.run_tool(setup)
        self.assertRegex(text, r"(?m)^complete +firmware 2\.71$")
        _, text = self.run_tool(setup - {"module-16d59e03-62"})
        self.assertRegex(text, r"(?m)^not complete +firmware 2\.71$")

    def test_3_52_needs_no_table_for_its_modules(self):
        setup = tool.UPDATER | tool.CONSOLE | tool.ALL_SLOTS
        _, text = self.run_tool(setup)
        self.assertRegex(text, r"(?m)^complete +firmware 3\.52$")
        _, text = self.run_tool(setup - tool.CONSOLE)
        self.assertRegex(text, r"(?m)^not complete +firmware 3\.52$")

    def test_5_50_needs_a_table_a_name_list_and_ecdsa(self):
        """Without the ECDSA key, the emulator stopped in the IPL."""
        setup = tool.UPDATER | tool.CONSOLE | tool.ALL_SLOTS | {
            "module-0b000000-4e", "kirk1-ecdsa", "psar-names-550"}
        _, text = self.run_tool(setup)
        self.assertRegex(text, r"(?m)^complete +firmware 5\.50$")
        for name in ("module-0b000000-4e", "kirk1-ecdsa", "psar-names-550"):
            _, text = self.run_tool(setup - {name})
            self.assertRegex(text, r"(?m)^not complete +firmware 5\.50$")

    def test_each_absent_name_tells_what_it_prevents(self):
        _, text = self.run_tool(FOR_1_50 - {"kirk7-55"})
        self.assertRegex(text, r"(?m)^not complete +firmware 1\.50 to 1\.52$")
        self.assertRegex(text, r"(?m)^ +absent: kirk7-55\. .*archive of the updater")

    def test_a_file_for_no_version_is_an_error(self):
        code, text = self.run_tool({"kirk1"})
        self.assertEqual(code, 1)
        self.assertNotRegex(text, r"(?m)^complete")

    def test_a_complete_file_has_no_absent_name(self):
        names = {name for use in tool.USES for name in use.names}
        code, text = self.run_tool(names | {"psar-names-661"})
        self.assertEqual(code, 0)
        self.assertNotIn("absent", text)

    def test_a_name_that_no_use_needs_is_visible(self):
        _, text = self.run_tool(FOR_1_50 | {"module-12345678-01"})
        self.assertRegex(text, r"(?m)^1 name has no use in this list$")

    def test_an_absent_or_incorrect_file_is_an_error(self):
        self.assertEqual(self.run_again()[0], 1)
        self.file.write_text(f"kirk1 = {SECRET}{SECRET}{SECRET}\n")
        code, text = self.run_again()
        self.assertEqual(code, 1)
        self.assertIn("keys.txt line 1 has an incorrect length", text)

    def test_each_name_is_correct_for_the_key_file(self):
        for use in tool.USES:
            for name in use.names:
                self.assertTrue(tool.is_known_form(name), name)


if __name__ == "__main__":
    unittest.main()
