#!/usr/bin/env python3
"""Make the pages of the GitHub wiki from the last commit. See docs/documents.md#publication."""
import re
import subprocess
import sys
from pathlib import Path, PurePosixPath
from urllib.parse import quote

sys.path.insert(0, str(Path(__file__).resolve().parent))
from markdown import HEADING, LINK_START, WEB, hide_code, lines_of_text, make_anchors, target_of

REPO = Path(__file__).resolve().parent.parent
REPOSITORY = "https://github.com/JustAWhiteBloodCell/psp-hardware-emulator"
WIKI = f"{REPOSITORY}/wiki"
INDEX = "docs/README.md"
PICTURES = "docs/pictures/"
OWN_NAMES = ("_Sidebar", "_Footer")
OTHER_LINK = re.compile(r"^ {0,3}\[[^\]]+\]:\s|<(a|img)\s", re.IGNORECASE)


class WikiError(Exception):
    """The pages cannot become a wiki."""


class Commit:
    """The files of the last commit."""

    def __init__(self, root):
        self.root = root
        self.id = self.git("rev-parse", "HEAD").decode().strip()
        names = self.git("ls-tree", "-r", "-z", "--name-only", "--full-tree", "HEAD").decode()
        self.files = set(names.split("\0")) - {""}
        self.folders = {str(folder) for name in self.files for folder in PurePosixPath(name).parents}

    def git(self, *arguments):
        command = ["git", "-C", self.root, *arguments]
        return subprocess.run(command, capture_output=True, check=True).stdout

    def read(self, name):
        return self.git("cat-file", "blob", f"HEAD:{name}")


class Page:
    def __init__(self, name, text):
        self.name = name
        self.lines = text.split("\n")
        self.numbers = {number for number, _ in lines_of_text(self.lines)}
        headings = [match for _, line in lines_of_text(self.lines) if (match := HEADING.match(line))]
        self.anchors = make_anchors([match[2] for match in headings])
        self.title = next((match[2] for match in headings if match[1] == "#"), "")
        self.wiki_name = "Home" if name == INDEX else make_name(self.title)

    def links(self):
        """Give the number of the line, the match and the target of each link in the repo."""
        for number in sorted(self.numbers):
            for match in LINK_START.finditer(hide_code(self.lines[number])):
                if not WEB.match(match[3]):
                    yield number, match, target_of(self.name, match[3])


def make_name(title):
    """Keep only the characters that each operating system permits."""
    words = re.sub(r"[^\w\-. ]", "", title.removesuffix(".md")).split()
    return "-".join(words)


def read_pages(commit):
    """Read the documents, and each page that they link to."""
    waiting = sorted(name for name in commit.files
                     if name.startswith("docs/") and name.endswith(".md"))
    pages = {}
    while waiting:
        name = waiting.pop()
        if name not in pages:
            pages[name] = page = Page(name, commit.read(name).decode())
            waiting += [path for _, _, (path, _) in page.links()
                        if path.endswith(".md") and path in commit.files]
    return {name: pages[name] for name in sorted(pages)}


def find_errors(commit, pages):
    if INDEX not in pages:
        yield f"{INDEX} is absent"
    owners = {name.lower(): "the tool" for name in OWN_NAMES}
    for page in pages.values():
        name = page.wiki_name.lower()
        if not name:
            yield f"{page.name}: the page has no title"
        elif name in owners:
            yield f"{page.name}: {owners[name]} also has the wiki name {page.wiki_name}"
        owners[name] = page.name
        yield from link_errors(commit, pages, page)


def link_errors(commit, pages, page):
    for number in sorted(page.numbers):
        if OTHER_LINK.search(hide_code(page.lines[number])):
            yield f"{page.name}:{number + 1}: write the link as [text](address)"
    for number, match, (path, anchor) in page.links():
        if path not in commit.files | commit.folders:
            yield f"{page.name}:{number + 1}: {match[3]} does not exist"
        elif anchor and path in pages and anchor not in pages[path].anchors:
            yield f"{page.name}:{number + 1}: {match[3]} is not a heading"


def address_of(commit, pages, path, anchor):
    end = f"#{anchor}" if anchor else ""
    if path in pages:
        return f"{WIKI}/{quote(pages[path].wiki_name)}{end}"
    if path.startswith(PICTURES):
        return f"{WIKI}/{quote(path.removeprefix('docs/'))}"
    kind = "blob" if path in commit.files else "tree"
    return f"{REPOSITORY}/{kind}/{commit.id}/{quote(path)}{end}"


def convert(commit, pages, page):
    """Give the text of the page with the addresses of the wiki."""
    lines = list(page.lines)
    # A change moves the text after it, so start with the last link.
    for number, match, (path, anchor) in reversed(list(page.links())):
        if match[3].startswith("#"):
            continue
        line, address = lines[number], address_of(commit, pages, path, anchor)
        lines[number] = line[:match.start(3)] + address + line[match.end(3):]
    return "\n".join(lines)


def make_sidebar(pages):
    """Give one list for each part of the index. A page is one time in each list."""
    index = pages[INDEX]
    parts, targets = {}, {number: [] for number in index.numbers}
    for number, match, (path, _) in index.links():
        text = index.lines[number][match.start(2):match.end(2)]
        targets[number].append((path, text))
    title = None
    for number in sorted(index.numbers):
        if (heading := HEADING.match(index.lines[number])) and heading[1] == "##":
            title = heading[2]
        for path, text in targets[number]:
            if title and path in pages:
                parts.setdefault(title, {}).setdefault(path, text)
    blocks = [f"[Home]({WIKI}/Home)"]
    for title, links in parts.items():
        lines = [f"- [{text}]({WIKI}/{quote(pages[path].wiki_name)})" for path, text in links.items()]
        blocks += [f"**{title}**", "\n".join(lines)]
    return "\n\n".join(blocks) + "\n"


def make_footer(commit):
    source = f"[docs]({REPOSITORY}/tree/{commit.id}/docs)"
    version = f"[{commit.id[:7]}]({REPOSITORY}/commit/{commit.id})"
    return (f"This wiki is a copy of {source} at the commit {version}. "
            "Do not edit it here, because the next publication removes your changes.\n")


def make_files(commit):
    """Give the contents of each file of the wiki."""
    pages = read_pages(commit)
    errors = list(find_errors(commit, pages))
    if errors:
        raise WikiError("\n".join(errors))
    files = {f"{page.wiki_name}.md": convert(commit, pages, page).encode()
             for page in pages.values()}
    files["_Sidebar.md"] = make_sidebar(pages).encode()
    files["_Footer.md"] = make_footer(commit).encode()
    pictures = sorted(name for name in commit.files if name.startswith(PICTURES))
    return files | {name.removeprefix("docs/"): commit.read(name) for name in pictures}


def main(arguments, root=REPO):
    if len(arguments) != 1:
        print("usage: wiki.py OUTPUT_FOLDER", file=sys.stderr)
        return 2
    output = Path(arguments[0])
    try:
        if output.exists():
            raise WikiError(f"{output} exists. Give the name of a new folder")
        files = make_files(Commit(root))
    except WikiError as error:
        print(*(f"wiki: {line}" for line in str(error).split("\n")), sep="\n", file=sys.stderr)
        return 1
    for name, content in files.items():
        path = output / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(content)
    print(f"wiki: {len(files)} files in {output}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
