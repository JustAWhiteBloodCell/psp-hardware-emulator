#!/usr/bin/env python3
"""The owner pastes the blocks of the measurement with no change, so their names must agree."""
import re
import unittest
from pathlib import Path

TOP = Path(__file__).resolve().parent.parent
PAGE = "docs/measurement-evening.md"
READMES = ("tools/ge_time_record/README.md", "tools/ge_division_record/README.md")
BLOCK = re.compile(r"^```bash\n(.*?)^```$", re.MULTILINE | re.DOTALL)
RUN = re.compile(r'''rm -f (?P<file>\S+)\.bin
timeout 20 ~/pspdev/bin/pspsh -e "host0:/(?P<folder>\w+)/(?P<program>\w+)\.prx ?(?P<run>\w*)" < /dev/null
timeout 120 sh -c 'until python3 -I (?P<reader>\S+) (?P=file)\.bin > (?P=file)\.txt 2>&1; do sleep 2; done'
cat (?P=file)\.txt
''')


def blocks(page):
    return BLOCK.findall((TOP / page).read_text())


class MeasurementPageTest(unittest.TestCase):
    def setUp(self):
        self.build = blocks(PAGE)[0]
        self.runs = [RUN.fullmatch(block) for block in blocks(PAGE) if ".prx" in block][1:]

    def test_each_run_has_the_usual_form(self):
        self.assertEqual(len(self.runs), 9)
        self.assertNotIn(None, self.runs)

    def test_a_run_reads_the_file_that_its_program_writes(self):
        for run in self.runs:
            name = run["run"] or "cases"
            self.assertEqual(run["file"], f"firmware/measurement/{run['folder']}/{name}")

    def test_the_first_block_builds_each_program(self):
        for run in self.runs:
            program = run["program"]
            copy = f"cp tools/{program}/{program}.prx firmware/measurement/{run['folder']}/ &&"
            self.assertIn(copy, self.build.splitlines())
            self.assertIn(f"make -C tools/{program} clean all &&", self.build.splitlines())

    def test_each_program_has_the_run_and_the_reader(self):
        for run in self.runs:
            folder = TOP / "tools" / run["program"]
            source = "".join(file.read_text() for file in sorted(folder.glob("*.c")))
            name = run["run"] or "cases"
            self.assertTrue(re.search(rf'"{name}(\.bin)?"', source), name)
            self.assertEqual((TOP / run["reader"]).parent, folder)
            self.assertTrue((TOP / run["reader"]).is_file())

    def test_a_terminal_cannot_stop_the_connection(self):
        """usbhostfs_pc reads the keyboard. A terminal stops a program in the background for this."""
        for page in (PAGE, *READMES):
            starts = [line for block in blocks(page) for line in block.splitlines()
                      if "/usbhostfs_pc" in line]
            self.assertEqual(len(starts), 1, page)
            self.assertIn("usbhostfs_pc < /dev/null)", starts[0])

    def test_a_console_that_does_not_answer_cannot_stop_a_block(self):
        for page in (PAGE, *READMES):
            for block in blocks(page):
                for line in block.splitlines():
                    if "/pspsh" in line:
                        self.assertTrue(line.startswith("timeout 20 "), line)
                        self.assertTrue(line.endswith(" < /dev/null"), line)


if __name__ == "__main__":
    unittest.main()
