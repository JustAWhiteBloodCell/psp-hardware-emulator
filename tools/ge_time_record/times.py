#!/usr/bin/env python3
"""Shows the costs in a file of the GE time recorder. See README.md."""

import argparse
import enum
import struct
import sys
import zlib
from pathlib import Path
from statistics import mean, median
from typing import NamedTuple

START = struct.Struct("<8s3I")
RECORD = struct.Struct("<24s8s5I4I40I")
CHECKSUM = struct.Struct("<I")
MAGIC, VERSION = b"PSPGETM\0", 1
SIZES, REPEATS = 4, 5
# A growth below this can come from the interrupts, and not from the GE.
LEAST_GROWTH = 10
# A point is on the line if it is nearer than this, in microseconds and as a part of its time.
NEAR, NEAR_PART = 3, 0.03

# What a call of a scene contains: the stage of the GE, the case with the same state, the amount.
SCENES = {
    "scene 3D": [("other", "clear all", 480 * 272), ("other", "palette 32", 1),
                 ("vertex", "vertex scene", 1536), ("pixel", "pixel scene 3D", 512 * 128)],
    "scene 2D": [("other", "palette 32", 1), ("vertex", "vertex on screen", 192),
                 ("pixel", "pixel scene 2D", 96 * 32 * 32)],
}


class DamagedFile(Exception):
    pass


class Case(NamedTuple):
    name: str
    unit: str
    work: int
    cpu: int
    bus: int
    has_picture: bool
    pixel: int
    calls: tuple
    finish: tuple
    done: tuple


class Recording(NamedTuple):
    firmware: int
    graphics_memory: int
    cases: list
    is_complete: bool


class Shape(enum.Enum):
    LINE = ""
    CURVE = "NOT ON A LINE"
    NO_COST = "NO TIME FOR THE WORK"
    EMPTY = "no work"


class Line(NamedTuple):
    nanoseconds: float
    cycles: float
    start: float
    spread: int
    shape: Shape
    finish_is_early: bool


def text(data):
    return data.rstrip(b"\0").decode("ascii", "replace")


def read_case(data):
    name, unit, work, cpu, bus, picture, pixel, *numbers = RECORD.unpack(data)
    calls, pairs = tuple(numbers[:SIZES]), numbers[SIZES:]
    # The file has all sizes of the first repeat, then those of the second one.
    finish, done = (tuple(tuple(pairs[2 * size + kind::2 * SIZES]) for size in range(SIZES))
                    for kind in (0, 1))
    return Case(text(name), text(unit), work, cpu, bus, bool(picture), pixel, calls, finish, done)


def read(data):
    if len(data) < START.size:
        raise DamagedFile("the file is too short")
    magic, version, firmware, memory = START.unpack_from(data)
    if magic != MAGIC or version != VERSION:
        raise DamagedFile("the file is not from this version of the program")
    cases, size = [], RECORD.size + CHECKSUM.size
    for place in range(START.size, len(data) - size + 1, size):
        body = data[place:place + RECORD.size]
        if CHECKSUM.unpack_from(data, place + RECORD.size) != (zlib.crc32(body),):
            raise DamagedFile(f"the checksum of case {len(cases) + 1} is not correct")
        case = read_case(body)
        if case.name == "END":
            return Recording(firmware, memory, cases, True)
        cases.append(case)
    return Recording(firmware, memory, cases, False)


def straight_line(points):
    """The line with the smallest squares, as a slope and a start."""
    x, y = (mean(values) for values in zip(*points))
    slope = (sum((a - x) * (b - y) for a, b in points) / sum((a - x) ** 2 for a, _ in points))
    return slope, y - slope * x


def shape_of(points, slope, start):
    if points[-1][1] - points[0][1] < LEAST_GROWTH:
        return Shape.NO_COST
    distances = [(abs(y - slope * x - start), y) for x, y in points]
    is_near = all(distance <= max(NEAR, NEAR_PART * y) for distance, y in distances)
    return Shape.LINE if is_near else Shape.CURVE


def fit(case):
    middle = [median(values) for values in case.finish]
    spread = max(max(values) - min(values) for values in case.finish)
    if case.work == 0:
        return Line(0, 0, median(sum(case.finish, ())), spread, Shape.EMPTY, False)
    points = list(zip(case.calls, middle))
    slope, start = straight_line(points)
    late = [median(values) - time for values, time in zip(case.done, middle)]
    is_early = late[-1] - late[0] > max(LEAST_GROWTH, NEAR_PART * middle[-1])
    nanoseconds = slope * 1000 / case.work
    return Line(nanoseconds, nanoseconds * case.bus / 1000, start, spread,
                shape_of(points, slope, start), is_early)


def costs(recording):
    """Nanoseconds for one unit of each case."""
    lines = {case.name: fit(case) for case in recording.cases}
    return {name: line.nanoseconds for name, line in lines.items()
            if line.shape in (Shape.LINE, Shape.CURVE)}


def predict(scene, cost):
    """The microseconds of a scene if all costs add, and if the vertices and the pixels run at the
    same time."""
    stages = {"vertex": 0, "pixel": 0, "other": 0}
    for stage, name, amount in scene:
        if name not in cost:
            return None
        stages[stage] += cost[name] * amount / 1000
    return sum(stages.values()), stages["other"] + max(stages["vertex"], stages["pixel"])


def describe(case):
    line = fit(case)
    problems = [line.shape.value, "FINISH IS EARLY" if line.finish_is_early else ""]
    unit = f"ns/{case.unit}"
    picture = "on" if case.has_picture else "off"
    return (f"{case.name:<24}{line.nanoseconds:>12.3f} {unit:<13}{line.cycles:>9.2f}"
            f"{line.start:>9.1f}{line.spread:>8.1f}  {case.cpu}/{case.bus}  {picture:<4}"
            f"{case.pixel:08X}  {' '.join(filter(None, problems))}").rstrip()


def describe_scenes(recording):
    cost = costs(recording)
    for name, scene in SCENES.items():
        found = predict(scene, cost) if cost.get(name) else None
        if found:
            yield (f"{name}: measured {cost[name] / 1000:.0f} us, sum {found[0]:.0f} us, "
                   f"slowest part {found[1]:.0f} us")


def different_pixels(recording, other):
    """The cases of the two files that did not draw the same color."""
    pixels = {(case.name, case.has_picture): case.pixel for case in other.cases}
    return [case.name for case in recording.cases
            if pixels.get((case.name, case.has_picture)) != case.pixel]


def compare_pixels(recording, path):
    different = different_pixels(recording, read(path.read_bytes()))
    print(f"different pixels: {', '.join(different)}" if different else "all pixels are equal")
    return not different


def show(recording):
    print(f"firmware {recording.firmware:08X}, "
          f"graphics memory {recording.graphics_memory >> 20} MiB")
    print(f"{'case':<24}{'cost':>12} {'':<13}{'cycles':>9}{'start':>9}{'spread':>8}"
          "  CPU/bus  LCD pixel")
    for case in recording.cases:
        print(describe(case))
    for line in describe_scenes(recording):
        print(line)
    print("complete" if recording.is_complete else "NOT COMPLETE")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("file", type=Path)
    parser.add_argument("--pixels", type=Path, metavar="FILE",
                        help="a file of the same part, for example from the emulator")
    options = parser.parse_args()
    try:
        recording = read(options.file.read_bytes())
        show(recording)
        is_equal = compare_pixels(recording, options.pixels) if options.pixels else True
    except (DamagedFile, OSError) as error:
        sys.exit(f"times.py: {error}")
    sys.exit(not (recording.is_complete and is_equal))


if __name__ == "__main__":
    main()
