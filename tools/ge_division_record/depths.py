#!/usr/bin/env python3
"""Reads the measurement "depths" and compares it with the rule of our page.

See README.md#sequence-of-the-depths. The rule is in docs/hardware/graphics-memory.md.
"""
import argparse
import sys
from collections import Counter, namedtuple
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import measurement
from measurement import DamagedFile

PART = 32  # these bytes always stay together
PARTS = 2048
PALETTE_PARTS = 32
GROUP = 16  # the pixels of one record of FORMAT
FOLLOWS = 0x80000000
WIDTHS = [0, 0x200, 0x400, 0x800, 0x1000]
USUAL_WIDTH = 0x400
FORMATS = {16: 1, 32: 3}  # the range that shows the depths in the sequence of the pixels
RANGES = range(4)
# The numbers are in depths.h.
OUTCOMES = [
    "The program made all reads.",
    "THE TIME WAS OVER. The reads are correct, but some are absent.",
    "THE GE STOPPED. The file has only the reads before that.",
    "THE OLD WIDTH IS NOT BACK. Restart the console.",
]

Read = namedtuple("Read", "section name records")


def rotate(at, width):
    low, high = (5, width.bit_length() - 2) if width else (9, 10)
    size = high - low + 1
    field = at >> low & (1 << size) - 1
    turned = (field << 1 | field >> size - 1) & (1 << size) - 1
    return at ^ (field ^ turned) << low


def place(number, at, width):
    """The byte of the first range that this offset shows in the range with this number."""
    if number == 3:
        at = rotate(at, width)
    if number in (1, 3):
        at ^= 8 * width | 0x40 if width else 0x600
    return at


def shown(number, width, parts=PARTS):
    """The part of the memory that each part of a range shows."""
    return [place(number, at * PART, width) // PART for at in range(parts)]


def stored(number, width):
    """The opposite: the part of a range that each part of the memory has."""
    parts = [0] * PARTS
    for at, part in enumerate(shown(number, width)):
        parts[part] = at
    return parts


def numbered(parts, size):
    """The records if each number of this size is its location + 1."""
    return [part * PART // size + 1 | FOLLOWS for part in parts]


def predicted_depths():
    for width in WIDTHS:
        for bits, usual in FORMATS.items():
            parts = stored(usual, width)
            name = f"T = {width:#x}, colors of {bits} bits"
            yield Read("PLACES", name, numbered(parts, 2))
            for number in RANGES[1:]:
                seen = [parts[part] for part in shown(number, width)]
                yield Read("RANGES", f"{name}, range {number + 1}", numbered(seen, 2))


def predicted_passes():
    """A part has the depths of 16 pixels, so all of them pass or none."""
    written, tested = (shown(usual, USUAL_WIDTH) for usual in FORMATS.values())
    passes = [0xFFFF if a == b else 0 for a, b in zip(written, tested)]
    return Read("FORMAT", "16 bits, and then 32 bits", passes)


def predicted_numbers():
    for number in RANGES:
        parts = shown(number, USUAL_WIDTH)
        yield Read("COPY", f"from range {number + 1}", numbered(parts, 4))
    for number in RANGES:
        parts = stored(number, USUAL_WIDTH)
        yield Read("COPY", f"to range {number + 1}", numbered(parts, 4))
    for number in RANGES:
        parts = shown(number, USUAL_WIDTH)
        yield Read("TEXTURE", f"range {number + 1}", numbered(parts, 4))
    for number in RANGES:
        parts = shown(number, USUAL_WIDTH, PALETTE_PARTS)
        yield Read("PALETTE", f"range {number + 1}, no evidence", numbered(parts, 4))


def predictions():
    return [*predicted_depths(), predicted_passes(), *predicted_numbers()]


def compare(found):
    """Give each read with the number of its different records. None is for a read that is missing."""
    at = Counter()
    for read in predictions():
        start = at[read.section]
        at[read.section] += len(read.records)
        measured = words(found, read.section)[start:at[read.section]]
        is_there = len(measured) == len(read.records)
        different = sum(a != b for a, b in zip(measured, read.records))
        yield read, different if is_there else None


def describe(read, different):
    if different is None:
        return "NOT MEASURED"
    return f"DIFFERENT: {different} of {len(read.records)}" if different else "equal"


def words(found, name):
    """All words of one section, or nothing."""
    return [word for section in found.sections if section.name == name
            for record in section.records for word in record]


def describe_result(found):
    """The outcome of the program and its time. They are absent in a file that stops too early."""
    result = words(found, "RESULT")
    if len(result) != 2:
        return "NO RESULT"
    outcome, time = result
    text = OUTCOMES[outcome] if outcome < len(OUTCOMES) else f"UNKNOWN OUTCOME {outcome}"
    return f"{text}\ntime of the measurement: {time} microseconds"


def report(found):
    """Give True if the program made all reads, and all of them are equal to the prediction."""
    print(describe_result(found))
    print("width T at the start:", *(f"{width:#x}" for width in words(found, "WIDTH")))
    results = list(compare(found))
    for read, different in results:
        print(f"{read.section:8} {read.name:42} {describe(read, different)}")
    missing = sum(different is None for _, different in results)
    changed = sum(bool(different) for _, different in results)
    print(f"{len(results) - missing - changed} reads are equal, {changed} are different, "
          f"{missing} are absent")
    print("complete" if found.is_complete else "NOT COMPLETE")
    return found.is_complete and missing == changed == 0


def main():
    """The exit code is 0 if the computer has the full file, also with a different sequence."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("file")
    with open(parser.parse_args().file, "rb") as file:
        found = measurement.read(file.read())
    report(found)
    return 0 if found.is_complete else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (DamagedFile, OSError) as error:
        sys.exit(f"error: {error}")
