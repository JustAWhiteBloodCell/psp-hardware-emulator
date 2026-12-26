"""Read the links and the headings of a page. The tools wiki.py and check_docs.py use it."""
import re
from collections import Counter
from pathlib import PurePosixPath
from posixpath import normpath
from urllib.parse import unquote

FENCE = re.compile(r"\s*(```|~~~)")
INLINE_CODE = re.compile(r"(`+).+?\1")
HEADING = re.compile(r"(#{1,6})\s+(.+?)\s*#*\s*$")
# The groups are the mark of a picture, the text and the address. The text can have one pair of
# brackets, and the address can have one pair of parentheses.
LINK_START = re.compile(r"(!?)\[((?:[^\[\]]|\[[^\[\]]*\])*)\]\(\s*<?((?:[^()\s<>]|\([^()\s]*\))+)")
LINK = re.compile(LINK_START.pattern + r">?[^()]*\)")
WEB = re.compile(r"[a-z][a-z0-9+.-]*:", re.IGNORECASE)


def lines_of_text(lines):
    """Give the index and the text of each line that is not in a block of code."""
    fence = None
    for index, line in enumerate(lines):
        mark = FENCE.match(line)
        if fence is None and not mark:
            yield index, line
        elif fence is None:
            fence = mark[1]
        elif mark and mark[1] == fence:
            fence = None


def hide_code(line):
    """The new line has the same length."""
    return INLINE_CODE.sub(lambda match: " " * len(match[0]), line)


def make_anchors(headings):
    """Give the names that GitHub makes from the headings."""
    seen, anchors = Counter(), set()
    for heading in headings:
        text = LINK.sub(lambda match: match[2], heading)
        name = re.sub(r"[^\w\- ]", "", text.lower()).replace(" ", "-")
        anchors.add(f"{name}-{seen[name]}" if seen[name] else name)
        seen[name] += 1
    return anchors


def target_of(page, address):
    """Give the path from the root of the repo and the anchor of a link in the page."""
    path, _, anchor = address.partition("#")
    folder = PurePosixPath(page).parent
    return normpath(str(folder / unquote(path))) if path else page, unquote(anchor)
