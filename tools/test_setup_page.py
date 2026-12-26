#!/usr/bin/env python3
"""The quickstart of docs/setup.md must have the same commands as the steps that explain them."""
import re
import unittest
from pathlib import Path

TOP = Path(__file__).resolve().parent.parent
BLOCK = re.compile(r"^```bash\n(.*?)^```$", re.MULTILINE | re.DOTALL)
START = 'python3 -I tools/start.py /path/to/250/EBOOT.PBP "/path/to/game.iso"\n'
# These commands only examine a result.
ONLY_IN_STEPS = {"cargo --version", "~/pspdev/bin/psp-gcc --version | head -1"}


def part(text, first, last):
    """Give the text between two headings."""
    return text.split(f"\n{first}\n")[1].split(f"\n{last}\n")[0]


def commands(text):
    lines = [line for block in BLOCK.findall(text) for line in block.splitlines()]
    return [line.removesuffix(" &&") for line in lines if line not in ONLY_IN_STEPS]


class SetupPageTest(unittest.TestCase):
    def setUp(self):
        self.page = (TOP / "docs/setup.md").read_text()
        self.blocks = BLOCK.findall(part(self.page, "## Quickstart", "## The steps"))

    def test_the_installation_has_the_commands_of_the_steps(self):
        steps = part(self.page, "## The steps", "### 3. Copy your updater")
        quick = [line.removesuffix(" &&") for block in self.blocks[:2] for line in block.splitlines()]
        self.assertEqual(quick, commands(steps))

    def test_an_error_stops_a_block(self):
        for block in self.blocks:
            for line in block.splitlines()[:-1]:
                self.assertTrue(line.endswith(" &&"), line)

    def test_each_page_shows_the_same_start(self):
        self.assertEqual(self.blocks[2:], [START])
        for page in ("README.md", "docs/playing.md"):
            self.assertIn(START, BLOCK.findall((TOP / page).read_text()))


if __name__ == "__main__":
    unittest.main()
