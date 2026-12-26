#!/usr/bin/env python3
"""The quickstart of docs/setup.md must have the same commands as the steps that explain them."""
import re
import unittest
from pathlib import Path

TOP = Path(__file__).resolve().parent.parent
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


if __name__ == "__main__":
    unittest.main()
