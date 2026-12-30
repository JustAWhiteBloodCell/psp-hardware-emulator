"""Read what a program of the feature suite wrote. See docs/feature-suite.md#file-on-the-stick."""
import re
from dataclasses import dataclass
from enum import Enum


class Kind(Enum):
    PASS = "PASS"
    FAIL = "FAIL"
    NO_RESULT = "NO RESULT"
    NOT_STARTED = "NOT STARTED"
    REFUSED = "REFUSED"
    NOT_RUN = "NOT RUN"


@dataclass(frozen=True)
class Outcome:
    kind: Kind
    reason: str = ""
    firmware: str = ""


FAILURES = {Kind.FAIL, Kind.NO_RESULT, Kind.NOT_STARTED}
START = re.compile(r"start (\S+) (\S+) ([0-9a-f]{8})")
CHECKS = re.compile(r"checks ([1-9][0-9]*)")
LINE = re.compile(r"(ok|fail|measure|refused|absent) (\S.*)")
# These lines end a program without more checks. Each has its own last line.
EARLY_ENDS = {"refused": Kind.REFUSED, "absent": Kind.NOT_RUN}
ENDS = ("PASS", "FAIL", *(kind.value for kind in EARLY_ENDS.values()))


def read(text, feature, way):
    """Give the outcome of the program for `feature` that started from `way`."""
    lines = text.splitlines()
    start = START.fullmatch(lines[0]) if lines else None
    if not start:
        return Outcome(Kind.NO_RESULT, "the file has no start line")
    firmware = start[3]
    if (start[1], start[2]) != (feature, way):
        return Outcome(Kind.NO_RESULT, f"the file is from {start[1]}, {start[2]}", firmware)
    return Outcome(*judge(lines[1:-1], lines[-1]), firmware)


def judge(lines, last):
    if last not in ENDS:
        return Kind.NO_RESULT, f'the last line is "{last}"'
    number = CHECKS.fullmatch(lines[0]) if lines else None
    if not number:
        return Kind.NO_RESULT, "the file does not tell the number of checks"
    checks = [LINE.fullmatch(line) for line in lines[1:]]
    if None in checks:
        return Kind.NO_RESULT, f'"{lines[1 + checks.index(None)]}" is not a correct line'
    failures = [check[2] for check in checks if check[1] == "fail"]
    if failures:
        return Kind.FAIL, failures[0]
    early = [(EARLY_ENDS[check[1]], check[2]) for check in checks if check[1] in EARLY_ENDS]
    if [kind.value for kind, _ in early] != ([last] if last not in ("PASS", "FAIL") else []):
        return Kind.NO_RESULT, "the early end is not complete"
    if early:
        return early[0]
    done = sum(check[1] == "ok" for check in checks)
    if done != int(number[1]):
        return Kind.NO_RESULT, f"the file has {done} of {number[1]} checks"
    return (Kind.PASS, "") if last == "PASS" else (Kind.FAIL, "no line tells the reason")


def exit_code(outcomes):
    """A skip is not a pass, and an empty table is a skip."""
    kinds = {outcome.kind for outcome in outcomes}
    if kinds & FAILURES:
        return 1
    return 0 if kinds == {Kind.PASS} else 2


def table(rows, ways):
    """`rows` has one outcome for each way, for each feature."""
    cells = [["feature", *ways]]
    cells += [[feature, *(outcome.kind.value for outcome in row)] for feature, row in rows.items()]
    widths = [max(map(len, column)) for column in zip(*cells)]
    lines = ["  ".join(cell.ljust(width) for cell, width in zip(line, widths)).rstrip()
             for line in cells]
    reasons = [f"{feature}, {way}: {outcome.reason}" for feature, row in rows.items()
               for way, outcome in zip(ways, row) if outcome.reason]
    return "\n".join(lines + ([""] + reasons if reasons else []))
