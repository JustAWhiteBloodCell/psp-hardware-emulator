#!/usr/bin/env python3
"""Show which features operate on a firmware. See docs/feature-suite.md."""
import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import feature_results as results
from feature_results import Kind, Outcome

WAYS = ("stick", "disc", "iso")
# The features that have a program, or get one first. See docs/feature-suite.md#features
FEATURES = ("module", "threads", "files-stick", "files-disc", "graphics")


class SuiteError(Exception):
    pass


def file_name(feature, way):
    return f"{feature}-{way}.TXT".upper()


def read_text(path):
    """A stopped console can leave wrong bytes, and they must not go to the terminal."""
    text = path.read_bytes().decode("ascii", "replace")
    return "".join(char if char.isprintable() or char in "\r\n" else "?" for char in text)


def read_files(folder):
    """The stick of a console can change the capital letters of a name."""
    known = {file_name(feature, way) for feature in FEATURES for way in WAYS}
    files = {path.name.upper(): path for path in sorted(folder.iterdir())}
    for name, path in files.items():
        if name not in known:
            raise SuiteError(f"{path.name} is not a result file")
    return {name: read_text(path) for name, path in files.items()}


def outcome(files, feature, way):
    name = file_name(feature, way)
    if name not in files:
        return Outcome(Kind.NOT_RUN, f"there is no file {name}")
    return results.read(files[name], feature, way)


def show(files, ways):
    rows = {feature: [outcome(files, feature, way) for way in ways] for feature in FEATURES}
    outcomes = [outcome for row in rows.values() for outcome in row]
    firmwares = sorted({outcome.firmware for outcome in outcomes} - {""})
    if len(firmwares) > 1:
        raise SuiteError(f"the files are from different firmware versions: {', '.join(firmwares)}")
    print(f"firmware: devkit version {firmwares[0] if firmwares else 'unknown'}\n")
    print(results.table(rows, ways))
    return results.exit_code(outcomes)


def read_ways(text):
    ways = text.split(",")
    if set(ways) - set(WAYS):
        raise argparse.ArgumentTypeError(f"the ways are {', '.join(WAYS)}")
    return ways


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--results", type=Path, required=True, metavar="FOLDER",
                        help="the folder SUITE of a Memory Stick, after the programs ran")
    parser.add_argument("--ways", type=read_ways, default=list(WAYS),
                        help="the columns of the table, for example stick,disc")
    args = parser.parse_args(argv)
    try:
        return show(read_files(args.results), args.ways)
    except (SuiteError, OSError) as error:
        print(f"feature_suite: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
