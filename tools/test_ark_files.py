#!/usr/bin/env python3
"""Tests for ark_files.py. All files are invented and empty."""
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ark_files as tool
from setup_events import SetupError

IN_RELEASE = "PC/MagicMemoryCreator/TM/DCARK"
MODULES = {f"ark_{name}.prx" for name in (
    "systemctrl", "vshctrl", "inferno", "stargate", "popcorn", "pspcompat")}


def make_release(folder):
    """Make the files that the setup needs, and one that it does not need."""
    names = ["cipl_01g.bin", "cipl_02g.bin", "ARK_01234/FLASH0.ARK", *(f"kd/{name}" for name in MODULES)]
    for name in names:
        file = folder / IN_RELEASE / name
        file.parent.mkdir(parents=True, exist_ok=True)
        file.touch()
    return folder


class ArkFilesTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.release = make_release(Path(folder.name) / "ARK4")
        self.inner = self.release / IN_RELEASE

    def test_finds_the_files_from_the_two_folders(self):
        for folder in (self.release, self.inner):
            files = tool.find(folder)
            self.assertEqual(files.ipl, self.inner / "cipl_01g.bin")
            self.assertEqual({module.name for module in files.modules}, MODULES)
            self.assertEqual({module.parent for module in files.modules}, {self.inner / "kd"})
            self.assertEqual(files.save_data, self.inner / "ARK_01234")

    def test_tells_the_names_of_all_absent_files(self):
        (self.inner / "cipl_01g.bin").unlink()
        (self.inner / "kd/ark_inferno.prx").unlink()
        (self.inner / "ARK_01234/FLASH0.ARK").unlink()
        with self.assertRaises(SetupError) as error:
            tool.find(self.release)
        self.assertEqual(error.exception.code, "ark-files")
        for name in ("cipl_01g.bin", "kd/ark_inferno.prx", "ARK_01234/FLASH0.ARK"):
            self.assertIn(name, str(error.exception))
        self.assertNotIn("ark_vshctrl", str(error.exception))

    def test_an_absent_folder_is_an_error(self):
        with self.assertRaisesRegex(SetupError, "nothing"):
            tool.find(self.release / "nothing")


if __name__ == "__main__":
    unittest.main()
