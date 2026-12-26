#!/usr/bin/env python3
"""Tests for check_docs.py, with invented pages in a temporary repository."""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_docs as tool

COMMIT = "0123456789abcdef0123456789abcdef01234567"
GITHUB = "https://github.com/invented/project"
RAW = "https://raw.githubusercontent.com/invented/project"


class InventedPages(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        subprocess.run(["git", "init", "-q", self.root], check=True)
        self.write("docs/README.md", "# Index\n\n[a](a.md)\n")
        self.write("docs/a.md", "# Page a\n")

    def write(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def find(self, text=None):
        """Give the errors, with `text` as the contents of the page a."""
        if text is not None:
            self.write("docs/a.md", text)
        return tool.find_errors(self.root)

    def assert_error(self, part, text=None):
        errors = self.find(text)
        self.assertEqual(len(errors), 1, errors)
        self.assertIn(part, errors[0])


class RepositoryTest(InventedPages):
    def test_correct_pages_have_no_error(self):
        self.assertEqual(self.find(), [])

    def test_no_page_is_an_error(self):
        for name in ("docs/README.md", "docs/a.md"):
            (self.root / name).unlink()
        self.assertTrue(self.find())


class LinkTest(InventedPages):
    def test_finds_an_absent_file_and_tells_the_line(self):
        self.assert_error("docs/a.md:3: ", "# A\n\n[b](b.md)\n")
        self.assert_error("b.md", "# A\n\n[b](b.md)\n")

    def test_finds_an_absent_heading_in_the_same_page_and_in_a_different_page(self):
        self.assert_error("#absent", "# A\n\n[b](#absent)\n")
        self.assert_error("README.md#absent", "# A\n\n[b](README.md#absent)\n")

    def test_a_file_that_git_ignores_does_not_exist_for_a_reader(self):
        self.write(".gitignore", "secret.md\n")
        self.write("docs/secret.md", "# A\n")
        self.assert_error("secret.md", "# A\n\n[b](secret.md)\n")

    def test_accepts_folders_other_files_and_web_pages(self):
        self.write("tools/x.py", "")
        self.assertEqual(self.find("[a](../tools) [a](../tools/) [b](../tools/x.py) [c](https://a.b/c#d)"
                                   " [d](mailto:a@example.invalid)"), [])

    def test_finds_two_links_on_one_line(self):
        self.assertEqual(len(self.find("[a](b.md) and [c](d.md)")), 2)

    def test_the_text_of_a_link_can_have_code_and_brackets(self):
        self.assert_error("b.md", "[`a[0]`](b.md)")

    def test_a_link_in_code_is_not_a_link(self):
        self.assertEqual(self.find("`[a](b.md)`\n\n```\n[a](b.md)\n```\n\n~~~\n[a](b.md)\n~~~\n"), [])

    def test_a_heading_in_code_is_not_a_heading(self):
        self.assert_error("#b", "```\n# b\n```\n[a](#b)")

    def test_headings_have_the_names_that_github_gives(self):
        headings = {"Two words": "two-words", "The `code_name` (1.50)": "the-code_name-150",
                    "`~PSP` module": "psp-module", "A [link](a.md)": "a-link", "A: b, c - d": "a-b-c---d"}
        for heading, name in headings.items():
            self.assertEqual(self.find(f"## {heading}\n\n[a](#{name})\n"), [], heading)

    def test_the_second_heading_with_the_same_text_gets_a_number(self):
        self.assertEqual(self.find("## B\n\n## B\n\n[a](#b) [a](#b-1)\n"), [])
        self.assert_error("#b-2", "## B\n\n## B\n\n[a](#b-2)\n")


class CommitTest(InventedPages):
    def test_finds_a_branch(self):
        for link in (f"{GITHUB}/blob/master/a.c", f"{GITHUB}/tree/main/src", f"{RAW}/main/a.c",
                     f"{RAW}/refs/heads/main/a.c", f"{GITHUB}/blob/allegrex-v2.44/a.c",
                     f"{GITHUB}/raw/main/a.c", f"{GITHUB}/tree/main"):
            self.assert_error("commit", f"[a]({link})")
            self.assert_error("commit", f"See <{link}>")

    def test_accepts_a_commit_a_version_and_a_page_without_files(self):
        for link in (f"{GITHUB}/blob/{COMMIT}/a.c#L1-L2", f"{GITHUB}/tree/{COMMIT[:7]}/src",
                     f"{RAW}/{COMMIT}/a.c", f"{GITHUB}/blob/v6.12/a.c", GITHUB,
                     f"{GITHUB}/wiki/Main", f"{GITHUB}/issues/1"):
            self.assertEqual(self.find(f"[a]({link})"), [])

    def test_examines_pages_outside_of_docs(self):
        self.write("tools/README.md", f"[a]({GITHUB}/blob/master/a.c)")
        self.assert_error("tools/README.md:1: ")


class PageTest(InventedPages):
    def test_a_reference_page_needs_sources(self):
        for folder in ("hardware", "formats"):
            self.write("docs/README.md", f"[a](a.md) [b]({folder}/b.md)")
            self.write(f"docs/{folder}/b.md", "# B\n\nThe sources are absent.\n")
            self.assert_error("Sources")
            self.write(f"docs/{folder}/b.md", "# B\n\n## Sources\n")
            self.assertEqual(self.find(), [])
            (self.root / f"docs/{folder}/b.md").unlink()

    def test_each_page_is_in_the_index(self):
        self.write("docs/sub/b.md", "# B\n")
        self.assert_error("docs/sub/b.md: ")

    def test_a_heading_of_the_page_is_sufficient_in_the_index(self):
        self.write("docs/README.md", "[a](a.md#page-a)")
        self.assertEqual(self.find(), [])


class PictureTest(InventedPages):
    def setUp(self):
        super().setUp()
        self.write("docs/pictures/b.png", "")

    def test_a_picture_needs_an_alternative_text(self):
        self.assertEqual(self.find("![A blue square](pictures/b.png)"), [])
        for text in ("![](pictures/b.png)", "![ ](pictures/b.png)"):
            self.assert_error("alternative text", text)

    def test_a_picture_in_html_is_an_error(self):
        self.assertTrue(any("Markdown" in error for error in self.find('<img src="pictures/b.png">')))

    def test_finds_an_absent_picture(self):
        self.assert_error("c.png", "![B](pictures/b.png) ![C](pictures/c.png)")

    def test_finds_a_picture_that_no_page_uses(self):
        self.assert_error("docs/pictures/b.png: ")


class CommandTest(InventedPages):
    def test_the_exit_code_tells_the_result(self):
        command = [sys.executable, "-I", tool.__file__, self.root]
        self.assertEqual(subprocess.run(command, capture_output=True).returncode, 0)
        self.write("docs/a.md", "[b](b.md)")
        result = subprocess.run(command, capture_output=True, text=True)
        self.assertEqual(result.returncode, 1)
        self.assertIn("docs/a.md:1: ", result.stderr)


if __name__ == "__main__":
    unittest.main()
