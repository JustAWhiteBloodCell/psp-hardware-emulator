#!/usr/bin/env python3
"""Selects lines of a recording for the program guest/suite/vfpu.
See docs/feature-suite.md#vfpu for the rules of the selection."""
import struct
import sys
from dataclasses import dataclass
from operator import add, mul, sub, truediv
from pathlib import Path

import recording
from recording import CASE, RANDOM

ORDER = 0xE4
NO_PREFIXES = (ORDER, ORDER, 0)
# Zeros, the smallest number, 1, -1, the largest number, infinities and NaNs
EDGES = {0x00000000, 0x80000000, 0x00000001, 0x3F800000, 0xBF800000, 0x7F7FFFFF, 0x7F800000,
         0xFF800000, 0x7F800001, 0xFFC00000}
OPERATIONS = {"vadd": add, "vsub": sub, "vmul": mul, "vdiv": truediv}
INFINITY, LARGEST_FRACTION = 0x7F800000, 0x007FFFFF
WITHOUT_SIGN = 0x7FFFFFFF
# An emulator can stop at these lines, so they are after all others.
IGNORES_PREFIX_T = {"vcrsp", "vqmul"}
LAST_GROUP = "prefix-t"
# Lines of an instruction that has more than one operand and one result
FIRST_LINES = 4
START = """/* Selected lines of our recording from a PSP-1001. tools/vfpu_record/select_lines.py made this file.
 * RUN(function, instruction, prefix S, prefix T, prefix D, condition)
 * GROUP(name, first line, lines)
 * LINE(function, base, mask, number of the calculation, operands, results of the console) */
"""


@dataclass
class Line:
    group: str
    section: recording.Section
    index: int


def select(sections):
    lines, plain = [], {}
    for section in sections:
        if section.prefixes == NO_PREFIXES:
            plain[section.word, section.condition] = section
        name = section.name.split(".")[0]
        is_last = name in IGNORES_PREFIX_T and section.prefixes[1] != ORDER
        group = LAST_GROUP if is_last else name
        lines += [Line(group, section, index) for index in indices(section, name, plain)]
    return sorted(lines, key=lambda line: line.group == LAST_GROUP)


def indices(section, name, plain):
    """The numbers of the selected calculations."""
    if section.kind == CASE:
        return [index for index in range(section.count) if section.cases[index] in EDGES]
    if section.kind != RANDOM:
        return []
    if section.prefixes != NO_PREFIXES:
        return [first(section, changes(section, plain)) or 0]
    if section.inputs < 2 or section.outputs != 1:
        return [0]
    found = set(range(min(FIRST_LINES, section.count)))
    if section.inputs == 2:
        found |= {first(section, rule) for rule in rules(OPERATIONS.get(name))} - {None}
    return sorted(found)


def first(section, rule):
    return next((index for index in range(section.count)
                 if rule(index, section.operands(index), section.results(index))), None)


def changes(section, plain):
    """The sections of one instruction have the same operands."""
    other = plain.get((section.word, section.condition))
    return lambda index, _, results: other is not None and results != other.results(index)


def rules(operation):
    """The classes of a calculation with two operands."""
    def has_nan(_, operands, results):
        return any(is_nan(bits) for bits in operands)

    def has_small_number(_, operands, results):
        return any(0 < bits & WITHOUT_SIGN <= LARGEST_FRACTION for bits in operands)

    def becomes_infinity(_, operands, results):
        return are_usual(operands) and results[0] & WITHOUT_SIGN == INFINITY

    def becomes_zero(_, operands, results):
        return are_usual(operands) and results[0] & WITHOUT_SIGN == 0

    def is_not_nearest(_, operands, results):
        return are_usual((*operands, *results)) and results[0] != nearest(operation, operands)

    usual = [has_nan, has_small_number, becomes_infinity, becomes_zero]
    return usual + [is_not_nearest] if operation else usual


def is_nan(bits):
    return bits & WITHOUT_SIGN > INFINITY


def are_usual(numbers):
    return all(LARGEST_FRACTION < bits & WITHOUT_SIGN < INFINITY for bits in numbers)


def nearest(operation, operands):
    """The result with the usual rounding to the nearest number."""
    left, right = (struct.unpack("<f", struct.pack("<I", bits))[0] for bits in operands)
    try:
        return struct.unpack("<I", struct.pack("<f", operation(left, right)))[0]
    except OverflowError:
        return INFINITY


def text(lines):
    runs, rows, groups = {}, [], {}
    for number, line in enumerate(lines):
        section = line.section
        run = runs.setdefault((section.word, *section.prefixes, section.condition), len(runs))
        rows.append(row(run, line))
        groups.setdefault(line.group, [number, 0])[1] += 1
    parts = [START]
    parts += [f"RUN({run}, {', '.join(f'0x{value:X}' for value in key)})\n" for key, run in runs.items()]
    parts += [f'GROUP("{name}", {start}, {count})\n' for name, (start, count) in groups.items()]
    return "".join(parts + rows)


def row(run, line):
    section, index = line.section, line.index
    base, mask = section.base, section.step
    if section.kind == CASE:
        base, mask, index = section.cases[index], 0, 0
    results = [f"0x{value:08X}" for value in section.results(line.index)]
    lanes = [", ".join(results[at:at + 8]) for at in range(0, len(results), 8)]
    return (f"LINE({run}, 0x{base:08X}, 0x{mask:08X}, {index}, {section.inputs}, "
            + ",\n     ".join(lanes) + ")\n")


def main(source, target):
    lines = select(recording.read(Path(source).read_bytes()).sections)
    Path(target).write_text(text(lines))
    print(f"{len(lines)} lines in {len({line.group for line in lines})} groups")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: select_lines.py RECORDING lines.def")
    main(*sys.argv[1:])
