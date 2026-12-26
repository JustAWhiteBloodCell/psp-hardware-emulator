#!/usr/bin/env python3
"""The quickstart of docs/setup.md must have the same commands as the steps that explain them."""
import re
import unittest
from pathlib import Path

DOCS = Path(__file__).resolve().parent.parent / "docs"
BLOCK = re.compile(r"^```bash\n(.*?)^```$", re.MULTILINE | re.DOTALL)
# These commands only examine a result.
ONLY_IN_STEPS = {
    "cargo --version",
    "~/pspdev/bin/psp-gcc --version | head -1",
    "python3 -I tools/fw_inventory.py",
    "python3 -I tools/check_keys.py",
}


def part(page, first, last):
    """Give the text between two headings."""
    return (DOCS / page).read_text().split(f"\n## {first}\n")[1].split(f"\n## {last}\n")[0]


def blocks(text):
    return [[line.removesuffix(" &&") for line in block.splitlines()] for block in BLOCK.findall(text)]


def steps(text):
    commands = [command for block in blocks(text) for command in block]
    return [command for command in commands if command not in ONLY_IN_STEPS]


class SetupPageTest(unittest.TestCase):
    def setUp(self):
        self.install, self.build, self.console_250, self.console_150 = blocks(
            part("setup.md", "Quickstart", "The steps"))

    def test_quickstart_for_1_50_has_the_commands_of_the_steps(self):
        setup = steps(part("setup.md", "The steps", "Insert a disc or a Memory Stick"))
        quick = self.install + self.build + self.console_150
        self.assertCountEqual(quick, setup)

    def test_quickstart_for_2_50_has_the_commands_of_the_page_for_a_game(self):
        page = steps(part("playing.md", "Preparation", "Start the game"))
        self.assertCountEqual(self.console_250, page)

    def test_an_error_stops_a_block(self):
        for block in BLOCK.findall(part("setup.md", "Quickstart", "The steps")):
            first, *lines = [line for line in block.splitlines() if not line.startswith("UPDATER=")]
            for line in [first, *lines][:-1]:
                self.assertTrue(line.endswith(" &&"), line)


if __name__ == "__main__":
    unittest.main()
