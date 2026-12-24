#!/usr/bin/env python3
"""Calculates the tables of the special functions from a recording.
See docs/hardware/vfpu.md#special-functions for the calculation that this program inverts."""
import sys
from pathlib import Path

import recording

SEGMENTS = 128
OFFSET_BITS = 16
OFFSETS = 1 << OFFSET_BITS
FRACTION_BITS = 23
ONE = 1 << FRACTION_BITS
LOST_BITS = 17
START_BITS = 15
# The estimates are wrong by less than this.
SLOPE_RANGE = 8
CURVE_RANGE = 5


class NoTable(Exception):
    """The recording does not give exactly one table."""


def magnitude(bits):
    """The integer m and the exponent e of the number m * 2^e, without the sign."""
    exponent = bits >> FRACTION_BITS & 0xFF
    return (bits & ONE - 1 | ONE, exponent - 150) if exponent else (0, -150)


def fraction(operand):
    return operand & ONE - 1 if operand >> FRACTION_BITS == 127 else None


def root(operand):
    """From 1 to 4. The console does not use the last bit of an operand from 2."""
    exponent = operand >> FRACTION_BITS
    return ((exponent - 127) * ONE + (operand & ONE - 1)) >> 1 if exponent in (127, 128) else None


def steps(operand):
    """An operand from 0 to 1, in steps of 2^-23."""
    number, exponent = magnitude(operand)
    return number >> -exponent - FRACTION_BITS


def steps_to_one(operand):
    """The console calculates the sine as a cosine."""
    distance = ONE - steps(operand)
    return distance if distance < ONE else None


# The positions have 23 bits: 7 for the segment and 16 for the offset.
FUNCTIONS = {
    "vrcp": fraction, "vsqrt": root, "vrsq": root, "vlog2": fraction,
    "vexp2": steps, "vsin": steps_to_one, "vasin": steps,
}


def segments(sections, position_of):
    """Sorted lists of (offset, magnitude, exponent). They do not use the operands for the test."""
    found = [set() for _ in range(SEGMENTS)]
    for section in sections:
        if section.kind not in (recording.SPREAD, recording.FIXED):
            continue
        for index in range(section.count):
            position = position_of(section.operand(index))
            if position is not None:
                segment, offset = divmod(position, OFFSETS)
                found[segment].add((offset, *magnitude(section.values[index])))
    return [sorted(points) for points in found]


def in_units(points):
    """The exponent of the last bit that a result uses, and the results as multiples of it."""
    unit = min(exponent + (number & -number).bit_length() - 1
               for _, number, exponent in points if number)
    results = []
    for offset, number, exponent in points:
        shift = exponent - unit
        results.append((offset, number << shift if shift >= 0 else number >> -shift))
    return unit, results


def bend(offset):
    """0 at the two ends of a segment, and 1024 in the middle."""
    part = offset >> 6
    return part * (1024 - part) >> 8


def hull(points, side):
    """The corners of the convex hull above (1) or below (-1) the sorted points."""
    corners = []
    for x, y in points:
        while len(corners) > 1:
            (x1, y1), (x2, y2) = corners[-2:]
            if side * ((x2 - x1) * (y - y1) - (y2 - y1) * (x - x1)) < 0:
                break
            corners.pop()
        corners.append((x, y))
    return corners


def estimate(points):
    """The slope and the curve of a parabola through three points."""
    (x0, y0), (x1, y1) = points[0], points[-1]
    x, y = points[len(points) // 2]
    slope = (y1 - y0) / (x1 - x0)
    # A parabola is this much above the line between the ends.
    above = (y - y0 - slope * (x - x0)) / ((x - x0) * (x1 - x)) * (OFFSETS / 2) ** 2
    return round(slope * (1 << LOST_BITS)), round(2 * above)


def solve(points):
    """All rows (start, slope, curve) that give all results of a segment."""
    slope_0, curve_0 = estimate(points)
    rows = []
    for curve in range(curve_0 - CURVE_RANGE, curve_0 + CURVE_RANGE + 1):
        least = [(x, (y << LOST_BITS) - ((curve * bend(x) >> 9) << START_BITS)) for x, y in points]
        above, below = hull(least, 1), hull(least, -1)
        for slope in range(slope_0 - SLOPE_RANGE, slope_0 + SLOPE_RANGE + 1):
            low = max(y - slope * x for x, y in above)
            high = min(y - slope * x for x, y in below) + (1 << LOST_BITS) - 1
            first = -(-low >> START_BITS)
            rows += [(start, slope, curve) for start in range(first, (high >> START_BITS) + 1)]
    return rows


def table(sections, position_of):
    """One row (start, slope, curve, unit) for each segment."""
    rows = []
    for number, points in enumerate(segments(sections, position_of)):
        unit, results = in_units(points)
        found = solve(results)
        if len(found) != 1:
            raise NoTable(f"segment {number} has {len(found)} solutions")
        rows.append((*found[0], unit))
    return rows


def rust(name, rows):
    lines = "".join(f"    segment({', '.join(map(str, row))}),\n" for row in rows)
    return (f"//! `{name}`. `tools/vfpu_record/find_tables.py` wrote this file.\n\n"
            "use super::super::segment::{Table, segment};\n\n"
            f"pub const TABLE: Table = [\n{lines}];\n")


def main(path, folder):
    sections = recording.read(Path(path).read_bytes()).sections
    for name, position_of in FUNCTIONS.items():
        own = [section for section in sections if section.name == name + ".s"]
        Path(folder, name + ".rs").write_text(rust(name, table(own, position_of)))
        print(f"{name}: each segment has one solution")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: find_tables.py FILE FOLDER")
    try:
        main(*sys.argv[1:])
    except (NoTable, recording.DamagedFile, OSError) as error:
        sys.exit(f"error: {error}")
