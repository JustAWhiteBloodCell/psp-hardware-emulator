#!/usr/bin/env python3
"""Reads a measurement of the GE and compares it with a prediction. See README.md#examine-the-file."""
import argparse
import math
import re
import struct
import sys
import zlib
from collections import Counter
from dataclasses import dataclass

MAGIC = b"GEDIV01\0"
SECTION = struct.Struct("<16sII")
WORD = 4
STEPS = 16  # one pixel
TILE_CENTER = 8
EDGE_CENTER = 16
DEPTH_WORDS, POSITION_WORDS, EDGE_WORDS = 5, 13, 24


class DamagedFile(Exception):
    """The file is not a measurement, or its contents changed."""


@dataclass
class Section:
    name: str
    records: list


@dataclass
class Measurement:
    sections: list
    is_complete: bool


def read(data):
    """Give the sections. A file that stops too early is not complete."""
    if data[:len(MAGIC)] != MAGIC:
        raise DamagedFile("the file is not a measurement of this version")
    sections, at = [], len(MAGIC)
    while at + SECTION.size <= len(data):
        name, count, words = SECTION.unpack_from(data, at)
        first = at + SECTION.size
        end = first + count * words * WORD
        if end + WORD > len(data):
            break
        if zlib.crc32(data[at:end]) != int.from_bytes(data[end:end + WORD], "little"):
            raise DamagedFile(f"the checksum at position {at} is not correct")
        name = name.rstrip(b"\0").decode("ascii", "replace")
        if name == "END":
            return Measurement(sections, True)
        records = list(struct.iter_unpack(f"<{words}I", data[first:end]))
        sections.append(Section(name, records))
        at = end + WORD
    return Measurement(sections, False)


def number(bits):
    return struct.unpack("<f", struct.pack("<I", bits))[0]


def shorten(value):
    """The numbers of the GE have 16 bits. The other bits are lost."""
    if value == 0:
        return 0.0
    part, exponent = math.frexp(value)
    return math.ldexp(math.trunc(math.ldexp(part, 16)), exponent - 16)


def add(first, second):
    """The smaller number loses the bits below the last bit of the larger one."""
    largest = max(abs(first), abs(second))
    if largest == 0:
        return 0.0
    bit = math.ldexp(1, math.frexp(largest)[1] - 16)
    return (math.trunc(first / bit) + math.trunc(second / bit)) * bit


def exact_reciprocal(value):
    return shorten(1 / value)


def table_reciprocal(text):
    """The division with a table in the format of crates/psp/shaders/reciprocal.glsl."""
    rows = [(int(a), int(b)) for a, b in re.findall(r"ivec2\((-?\d+), (-?\d+)\)", text)]
    if len(rows) != 128:
        raise DamagedFile("the table does not have 128 rows")

    def reciprocal(value):
        part, exponent = math.frexp(abs(value))
        digits = int(math.ldexp(part, 16)) - 0x8000
        start, slope = rows[digits >> 8]
        result = (start * 64 + 63 + slope * (digits & 0xFF)) >> 7
        return shorten(math.copysign(math.ldexp(result, -15 - exponent), value))
    return reciprocal


def on_screen(value, w, scale, center, reciprocal):
    part = shorten(shorten(value) * reciprocal(shorten(w)))
    return add(shorten(part * scale), center)


def depth_difference(record, reciprocal):
    """The measured depth - the prediction. A point that is not drawn has the depth 0."""
    w, z, scale, center = map(number, record[:4])
    predicted = math.floor(on_screen(z, w, scale, center, reciprocal))
    return record[4] - (predicted if 0 <= predicted < 0x10000 else 0)


def position_difference(record, reciprocal):
    """In 1/16 pixel. The sum over the 16 offsets gives the location of the point."""
    place, w, scale, center = map(number, record[:4])
    masks = [record[5 + i // 2] >> i % 2 * 16 & 0xFFFF for i in range(STEPS)]
    if any(mask.bit_count() != 1 for mask in masks):
        return None
    measured = record[4] + sum(mask.bit_length() - 1 - TILE_CENTER for mask in masks)
    return measured - math.floor(on_screen(place, w, scale, center, reciprocal) * STEPS)


def edge_difference(record, reciprocal):
    """In 1/16 pixel. All pixels from the first one to the side are drawn."""
    pair_x, pair_w, single_x, single_w, slope, constant, scale = map(number, record[:7])
    masks = record[8:]
    if any(mask == 0 or mask & (mask + 1) for mask in masks):
        return None
    # The center of the last pixel is before the side.
    pixels = sum(mask.bit_length() - EDGE_CENTER - 1 for mask in masks)
    measured = record[7] + pixels + STEPS // 2 + 1
    x, w = pair_x, pair_w
    start, end = (shorten(slope * w + constant) + w for w in (pair_w, single_w))
    if end < 0:
        part = start / (start - end)
        x, w = (a + (b - a) * part for a, b in ((pair_x, single_x), (pair_w, single_w)))
    return measured - math.floor(on_screen(x, w, scale, 0.0, reciprocal) * STEPS)


DIFFERENCES = {
    DEPTH_WORDS: depth_difference,
    POSITION_WORDS: position_difference,
    EDGE_WORDS: edge_difference,
}


def has_usual_order(section):
    return all(depth == at + 1 for at, (depth,) in enumerate(section.records))


def differences(section, reciprocal):
    """How often each difference occurs. None is for a shape that is not complete."""
    find = DIFFERENCES[len(section.records[0])]
    return Counter(find(record, reciprocal) for record in section.records)


def describe(counts):
    unclear = counts.get(None, 0)
    found = sorted((key, count) for key, count in counts.items() if key is not None)
    text = "  ".join(f"{key:+}: {count}" for key, count in found[:12])
    if len(found) > 12:
        text += f"  and {len(found) - 12} more, to {found[-1][0]:+}"
    return text + (f"  NOT CLEAR: {unclear}" if unclear else "")


def report(measurement, reciprocal):
    for section in measurement.sections:
        start = f"{section.name:12} {len(section.records):6}"
        if section.name == "ORDER":
            is_usual = has_usual_order(section)
            print(start, " usual sequence" if is_usual else " DIFFERENT SEQUENCE")
        else:
            print(start, "", describe(differences(section, reciprocal)))
    print("complete" if measurement.is_complete else "NOT COMPLETE")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("file")
    parser.add_argument("--table", help="predict with this table, and not with an exact division")
    options = parser.parse_args()
    with open(options.file, "rb") as file:
        measurement = read(file.read())
    reciprocal = exact_reciprocal
    if options.table:
        with open(options.table, encoding="ascii") as file:
            reciprocal = table_reciprocal(file.read())
    report(measurement, reciprocal)
    return 0 if measurement.is_complete else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (DamagedFile, OSError) as error:
        sys.exit(f"error: {error}")
