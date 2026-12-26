#!/usr/bin/env python3
"""Find errors in the pages that a script can see. See docs/documents.md."""
import re
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

sys.path.insert(0, str(Path(__file__).resolve().parent))
from markdown import HEADING, LINK, WEB, hide_code, lines_of_text, make_anchors, target_of

REPO = Path(__file__).resolve().parent.parent
INDEX = "docs/README.md"
PICTURES = "docs/pictures/"
# A page in these folders gives facts, so it must tell where they come from.
REFERENCE_FOLDERS = ("docs/hardware/", "docs/formats/")
FILE_ON_GITHUB = re.compile(r"https?://(?:(?:www\.)?github\.com/[^/\s]+/[^/\s]+/(?:blob|tree|raw|blame)"
                            r"|raw\.githubusercontent\.com/[^/\s]+/[^/\s]+)/([^/\s)>#?\]\"]+)")
COMMIT_OR_VERSION = re.compile(r"[0-9a-f]{7,40}|v\d+(\.\d+)*")


@dataclass(frozen=True)
class Link:
    line: int
    is_picture: bool
    text: str
    # The path from the root of the repo. It is empty for a web page.
    path: str
    heading: str


class Page:
    def __init__(self, name, text):
        self.name = name
        self.lines = [(index + 1, line) for index, line in lines_of_text(text.splitlines())]
        self.headings = [match[2] for _, line in self.lines if (match := HEADING.match(line))]
        self.anchors = make_anchors(self.headings)
        self.links = [link for number, line in self.lines for link in self.read_links(number, line)]

    def read_links(self, number, line):
        for match in LINK.finditer(hide_code(line)):
            # The hidden line has the same length, so the text comes from the original one.
            text, address = line[match.start(2):match.end(2)], match[3]
            path, heading = ("", "") if WEB.match(address) else target_of(self.name, address)
            yield Link(number, bool(match[1]), text, path, heading)


def files_of(root):
    """Give the files that a reader of the repo gets, and also the new ones."""
    command = ["git", "-C", root, "ls-files", "-z", "--cached", "--others", "--exclude-standard"]
    names = subprocess.run(command, capture_output=True, text=True, check=True).stdout.split("\0")
    return {name for name in names if name and (root / name).is_file()}


def link_errors(page, pages, places):
    for link in page.links:
        target = f"{link.path}#{link.heading}" if link.heading else link.path
        if not link.path:
            continue
        if link.path not in places:
            yield f"{page.name}:{link.line}: {target} does not exist"
        elif link.heading and link.path in pages and link.heading not in pages[link.path].anchors:
            yield f"{page.name}:{link.line}: {target} is not a heading"


def commit_errors(page):
    for number, line in page.lines:
        for match in FILE_ON_GITHUB.finditer(line):
            if not COMMIT_OR_VERSION.fullmatch(match[1]):
                yield f'{page.name}:{number}: use a commit and not "{match[1]}" in {match[0]}'


def picture_errors(page):
    for link in page.links:
        if link.is_picture and not link.text.strip():
            yield f"{page.name}:{link.line}: the picture has no alternative text"
    for number, line in page.lines:
        if "<img" in hide_code(line):
            yield f"{page.name}:{number}: write the picture in Markdown"


def source_errors(page):
    if page.name.startswith(REFERENCE_FOLDERS) and "Sources" not in page.headings:
        yield f'{page.name}: the section "Sources" is absent'


def unused_errors(files, pages):
    """Find the pages that are not in the index, and the pictures that no page uses."""
    in_index = {link.path for link in pages[INDEX].links} | {INDEX}
    used = {link.path for page in pages.values() for link in page.links}
    for name in sorted(files):
        if name in pages and name.startswith("docs/") and name not in in_index:
            yield f"{name}: the page is not in {INDEX}"
        if name.startswith(PICTURES) and name not in used:
            yield f"{name}: no page uses this file"


def find_errors(root):
    files = files_of(root)
    pages = {name: Page(name, (root / name).read_text()) for name in sorted(files)
             if name.endswith(".md")}
    if INDEX not in pages:
        return [f"{INDEX} is absent"]
    places = files | {str(parent) for name in files for parent in PurePosixPath(name).parents}
    errors = []
    for page in pages.values():
        errors += [*link_errors(page, pages, places), *commit_errors(page), *picture_errors(page),
                   *source_errors(page)]
    return errors + list(unused_errors(files, pages))


def main(argv):
    root = Path(argv[0]) if argv else REPO
    errors = find_errors(root)
    for error in errors:
        print(f"check_docs: {error}", file=sys.stderr)
    if not errors:
        print("check_docs: ok")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
