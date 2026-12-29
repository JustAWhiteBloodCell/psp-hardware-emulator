#!/usr/bin/env python3
"""The blocks to paste must have the same commands as the steps that explain them."""
import re
import unittest
from pathlib import Path

TOP = Path(__file__).resolve().parent.parent
PAGES = ("README.md", "docs/setup.md", "docs/playing.md", "docs/launcher.md", "docs/build-ipl.md",
         "docs/guest-programs.md")
BLOCK = re.compile(r"^```bash\n(.*?)^```$", re.MULTILINE | re.DOTALL)
START = "python3 -I tools/start.py /path/to/EBOOT.PBP"
START_GAME = f'{START} "/path/to/game.iso"\n'


def part(text, first, last):
    """Give the text between two headings."""
    return text.split(f"\n{first}\n")[1].split(f"\n{last}\n")[0]


def commands(text):
    lines = [line for block in BLOCK.findall(text) for line in block.splitlines()]
    return [line.removesuffix(" &&") for line in lines]


class SetupPageTest(unittest.TestCase):
    def setUp(self):
        self.page = (TOP / "docs/setup.md").read_text()
        self.blocks = BLOCK.findall(part(self.page, "## Quickstart", "## The steps"))

    def test_the_download_has_the_commands_of_the_steps(self):
        *download, start = self.blocks[0].splitlines()
        steps = part(self.page, "### 2. Get the source", "### 3. Copy your updater")
        self.assertEqual([line.removesuffix(" &&") for line in download], commands(steps))
        self.assertEqual(start, START)

    def test_an_error_stops_a_block(self):
        for block in self.blocks:
            for line in block.splitlines()[:-1]:
                self.assertTrue(line.endswith(" &&"), line)

    def test_the_other_pages_show_the_same_commands(self):
        for page, block in (("README.md", self.blocks[0]), ("docs/playing.md", START_GAME)):
            self.assertIn(block, BLOCK.findall((TOP / page).read_text()))
        self.assertEqual(self.blocks[1:], [START_GAME])

    def test_the_quick_way_of_the_ipl_has_the_commands_of_the_steps(self):
        page = (TOP / "docs/build-ipl.md").read_text()
        quick = BLOCK.findall(part(page, "## Quick way", "## Select a key"))
        steps = commands(part(page, "## The steps", "### 4. Examine the start"))
        self.assertEqual(commands(part(page, "## Quick way", "## Select a key")),
                         [line for line in steps if not line.startswith("ls ")])
        for line in quick[0].splitlines()[:-1]:
            self.assertTrue(line.endswith(" &&"), line)

    def test_the_files_after_a_quickstart_come_from_the_commands_of_the_lesson(self):
        page = (TOP / "docs/build-ipl.md").read_text()
        unpack = commands(part(page, "### After the quickstart", "## Quick way"))
        lesson = commands(part(self.page, "### 6. Get the files from the updater", "### 7. Make the NAND image"))
        updater = "firmware/updaters/150.PBP"
        self.assertEqual([line.replace("/path/to/EBOOT.PBP", updater) for line in unpack], lesson[:2])

    def test_cargo_finds_each_package_from_the_main_folder(self):
        for page in PAGES:
            for package in re.findall(r"^ *(?:\w+=\S+ )*cargo \w+ (?:--profile \w+ |--locked )*-p (\S+)",
                                      (TOP / page).read_text(), re.MULTILINE):
                self.assertTrue((TOP / "crates" / package).is_dir(), f"{page}: {package}")

    def test_a_page_makes_the_folder_of_a_stick_first(self):
        for page in PAGES:
            text = (TOP / page).read_text()
            for stick in re.finditer(r"^ *python3 -I tools/stick_image\.py \S+ (\S+)/\S+\.img", text, re.MULTILINE):
                self.assertTrue(re.search(rf"mkdir -p .*{stick[1]}\b", text[:stick.start()]), f"{page}: {stick[1]}")


if __name__ == "__main__":
    unittest.main()
