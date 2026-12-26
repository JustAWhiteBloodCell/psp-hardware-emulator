#!/usr/bin/env python3
"""Tests for wiki.py. They use a repo with invented pages."""
import contextlib
import io
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import wiki

WIKI = f"{wiki.REPOSITORY}/wiki"
INDEX = """# Index of the documents

Read [Boot](hardware/boot.md).

## Hardware

| Part | Pages |
|---|---|
| Start | [Boot](hardware/boot.md), [the end](hardware/boot.md#the-end), [Files](../firmware/README.md) |

## Web

- [A site](https://example.org/a.md)
"""
PAGES = {
    "docs/README.md": INDEX,
    "docs/hardware/boot.md": "# Boot of 1.50: `start`\n\n## The end\n",
    "firmware/README.md": "# Your files\n",
    "crates/one.rs": "fn main() {}\n",
}


class WikiTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name) / "repo"
        self.root.mkdir()
        self.git("init", "-q")
        self.number = 0

    def git(self, *arguments):
        identity = ["-c", "user.name=Test", "-c", "user.email=test@example.org"]
        command = ["git", "-C", self.root, *identity, *arguments]
        return subprocess.run(command, capture_output=True, text=True, check=True).stdout.strip()

    def commit(self, changes):
        for name, content in {**PAGES, **changes}.items():
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(content if isinstance(content, bytes) else content.encode())
        self.git("add", "-A")
        self.git("commit", "-q", "--allow-empty", "-m", "Test")
        return self.git("rev-parse", "HEAD")

    def run_tool(self):
        self.number += 1
        out = self.root.parent / f"out{self.number}"
        text = io.StringIO()
        with contextlib.redirect_stdout(text), contextlib.redirect_stderr(text):
            code = wiki.main([str(out)], self.root)
        return code, text.getvalue(), out

    def make(self, changes=()):
        commit = self.commit(dict(changes))
        code, text, out = self.run_tool()
        self.assertEqual(code, 0, text)
        files = {str(path.relative_to(out)): path.read_bytes()
                 for path in out.rglob("*") if path.is_file()}
        return commit, files

    def line(self, text, files_before=()):
        """Give a line of a page after the change to the wiki."""
        page = {"docs/page.md": f"# Page\n\n{text}\n\n## A part\n"}
        commit, files = self.make({**dict(files_before), **page})
        return commit, files["Page.md"].decode().split("\n")[2]

    def error(self, changes):
        self.commit(changes)
        code, text, out = self.run_tool()
        self.assertEqual(code, 1, text)
        self.assertFalse(out.exists(), "an error must not leave a folder")
        return text

    def test_the_title_gives_the_name_of_the_file(self):
        _, files = self.make()
        names = {"Home.md", "Boot-of-1.50-start.md", "Your-files.md", "_Sidebar.md", "_Footer.md"}
        self.assertEqual(set(files), names)

    def test_a_title_with_the_name_of_a_file_has_no_second_extension(self):
        _, files = self.make({"docs/rules.md": "# RULES.md\n"})
        self.assertIn("RULES.md", files)

    def test_a_link_to_a_page_has_the_full_address(self):
        boot = f"{WIKI}/Boot-of-1.50-start"
        cases = [
            ("[a](hardware/boot.md)", f"[a]({boot})"),
            ("[a](hardware/boot.md#the-end)", f"[a]({boot}#the-end)"),
            ("[`b`](hardware/boot.md), [c](README.md)", f"[`b`]({boot}), [c]({WIKI}/Home)"),
            ("[a [1]](../docs/hardware/boot.md)", f"[a [1]]({boot})"),
        ]
        for text, expected in cases:
            self.assertEqual(self.line(text)[1], expected)

    def test_other_text_stays(self):
        for text in ["[a](#a-part)", "[a](https://example.org/x.md)", "`[a](absent.md)`",
                     "[a](mailto:a@example.org)", "x [2] (y.md)", "`guess` [2]: y"]:
            self.assertEqual(self.line(text)[1], text)

    def test_a_block_of_code_stays(self):
        block = "# Page\n\n```sh\n# [a](absent.md)\n```\n"
        self.assertEqual(self.make({"docs/page.md": block})[1]["Page.md"].decode(), block)

    def test_a_link_to_code_has_the_commit(self):
        for text, kind, path in [("../crates/one.rs", "blob", "crates/one.rs"),
                                 ("../crates/one.rs#L1", "blob", "crates/one.rs#L1"),
                                 ("../crates/", "tree", "crates")]:
            commit, line = self.line(f"[a]({text})")
            self.assertEqual(line, f"[a]({wiki.REPOSITORY}/{kind}/{commit}/{path})")

    def test_a_picture_is_in_the_wiki(self):
        picture = {"docs/pictures/menu one.png": b"\x89PNG invented"}
        _, line = self.line("![Menu](<pictures/menu%20one.png>)", picture)
        self.assertEqual(line, f"![Menu](<{WIKI}/pictures/menu%20one.png>)")
        _, files = self.make(picture)
        self.assertEqual(files["pictures/menu one.png"], b"\x89PNG invented")

    def test_a_linked_page_brings_its_linked_pages(self):
        _, files = self.make({"firmware/README.md": "# Your files\n\n[a](../NOTES.md)\n",
                              "NOTES.md": "# Notes\n", "OTHER.md": "# Other\n"})
        self.assertIn("Notes.md", files)
        self.assertNotIn("Other.md", files)

    def test_the_sidebar_has_the_parts_of_the_index(self):
        _, files = self.make()
        self.assertEqual(files["_Sidebar.md"].decode(), f"""[Home]({WIKI}/Home)

**Hardware**

- [Boot]({WIKI}/Boot-of-1.50-start)
- [Files]({WIKI}/Your-files)
""")

    def test_the_footer_has_the_source_and_the_commit(self):
        commit, files = self.make()
        footer = files["_Footer.md"].decode()
        self.assertIn(f"{wiki.REPOSITORY}/tree/{commit}/docs", footer)
        self.assertIn(commit[:7], footer)

    def test_a_link_that_the_tool_cannot_change_is_an_error(self):
        cases = ["[a](absent.md)", "[a](hardware/boot.md#absent)", "[a](#absent)",
                 "[a](../../outside.md)", "![a](pictures/absent.png)", "[a]: hardware/boot.md",
                 '<a href="hardware/boot.md">a</a>', '<img src="pictures/a.png">']
        for text in cases:
            error = self.error({"docs/page.md": f"# Page\n\n{text}\n"})
            self.assertIn("docs/page.md:3", error, text)

    def test_the_tool_shows_all_errors(self):
        error = self.error({"docs/page.md": "# Page\n\n[a](one.md)\n[a](two.md)\n"})
        self.assertIn("one.md", error)
        self.assertIn("two.md", error)

    def test_two_pages_with_one_name_are_an_error(self):
        for title in ["YOUR files", "Your: files", "Home", "_Footer"]:
            error = self.error({"docs/page.md": f"# {title}\n"})
            self.assertIn("docs/page.md", error)

    def test_a_page_needs_a_title(self):
        self.assertIn("docs/page.md", self.error({"docs/page.md": "No title\n"}))

    def test_equal_headings_have_a_number(self):
        page = "# Page\n\n[a](#a-1)\n\n## A\n\n## A\n"
        self.make({"docs/page.md": page})
        self.assertIn("a-2", self.error({"docs/page.md": page.replace("#a-1", "#a-2")}))

    def test_the_tool_reads_the_commit_and_not_the_changed_files(self):
        _, first = self.make()
        (self.root / "docs/README.md").write_text("# Changed\n")
        code, _, out = self.run_tool()
        self.assertEqual(code, 0)
        files = {str(path.relative_to(out)): path.read_bytes() for path in out.iterdir()}
        self.assertEqual(files, first)

    def test_the_folder_must_be_new(self):
        self.commit({})
        self.run_tool()
        self.number -= 1
        code, text, _ = self.run_tool()
        self.assertEqual(code, 1)
        self.assertIn("exists", text)

    def test_the_pages_of_this_repo_can_become_a_wiki(self):
        out = self.root.parent / "real"
        text = io.StringIO()
        with contextlib.redirect_stdout(text), contextlib.redirect_stderr(text):
            self.assertEqual(wiki.main([str(out)]), 0, text.getvalue())


if __name__ == "__main__":
    unittest.main()
