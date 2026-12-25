"""The results of a case, and the file in git that has the expected ones."""
import re
from dataclasses import dataclass, field

LAST_STEP = re.compile(r"^(\d+) steps, the CPU is at ", re.MULTILINE)
WARNING = "warning: "


class ResultsError(Exception):
    pass


@dataclass
class Result:
    """What a run did. `pictures` has the SHA-256 for each frame, and `files` for each name."""
    steps: int
    warnings: list = field(default_factory=list)
    pictures: dict = field(default_factory=dict)
    files: dict = field(default_factory=dict)


def read_text(text):
    """Give the last step, or nothing after a stop, and the warnings."""
    match = LAST_STEP.search(text)
    warnings = [line.removeprefix(WARNING) for line in text.splitlines()
                if line.startswith(WARNING)]
    return (int(match[1]) if match else None), warnings


def differences(expected, result):
    """Give one text for each difference."""
    found = []
    if expected.steps != result.steps:
        found.append(f"the last step is {result.steps}, but {expected.steps} is expected")
    found += [f"new warning: {line}" for line in result.warnings if line not in expected.warnings]
    found += [f"absent warning: {line}" for line in expected.warnings
              if line not in result.warnings]
    if not found and expected.warnings != result.warnings:
        found.append("the warnings have a different sequence or number")
    found += [f"picture {frame}: {old} -> {new}"
              for frame, old, new in changes(expected.pictures, result.pictures)]
    return found + [f"file {name}: {old} -> {new}"
                    for name, old, new in changes(expected.files, result.files)]


def changes(expected, hashes):
    """Give the frame or the name, the old and the new hash."""
    pairs = [(key, expected.get(key, "nothing"), hashes.get(key, "nothing"))
             for key in sorted(expected.keys() | hashes.keys())]
    return [(key, old, new) for key, old, new in pairs if old != new]


def write(inputs, results, labels):
    """`labels` has our name of the screen for each case and frame."""
    lines = ["# Expected results of the firmware suite. See docs/testing.md#expected-results."]
    lines += [f"{name} {value}" for name, value in inputs.items()]
    for case, result in results.items():
        lines += ["", f"[{case}]", f"steps {result.steps}"]
        lines += [f"warning {line}" for line in result.warnings]
        lines += [f"picture {frame} {sha} {labels[case][frame]}"
                  for frame, sha in sorted(result.pictures.items())]
        lines += [f"file {name} {sha}" for name, sha in sorted(result.files.items())]
    return "\n".join(lines) + "\n"


def read(text):
    """Give the inputs and the result of each case."""
    inputs, results, result = {}, {}, None
    for number, line in enumerate(text.splitlines(), 1):
        if not line or line.startswith("#"):
            continue
        kind, _, value = line.partition(" ")
        if line.startswith("[") and line.endswith("]"):
            result = results.setdefault(line[1:-1], Result(steps=0))
        elif result is None:
            inputs[kind] = value
        elif not read_line(result, kind, value):
            raise ResultsError(f"line {number} of the expected results is not correct")
    return inputs, results


def read_line(result, kind, value):
    if kind == "steps" and value.isdecimal():
        result.steps = int(value)
    elif kind == "warning":
        result.warnings.append(value)
    elif kind == "picture" and (match := re.match(r"(\d+) ([0-9a-f]{64}) ", value)):
        result.pictures[int(match[1])] = match[2]
    elif kind == "file" and (match := re.fullmatch(r"(\S+) ([0-9a-f]{64})", value)):
        result.files[match[1]] = match[2]
    else:
        return False
    return True
