#!/usr/bin/env python3
"""Show which features operate on a firmware. See docs/feature-suite.md."""
import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import feature_results as results
import stick_changes
from feature_results import Kind, Outcome

FOLDER = "SUITE/"
WAYS = ("stick", "disc", "iso")
# The features that have a program, or get one first. See docs/feature-suite.md#features
FEATURES = ("module", "threads", "files-stick", "files-disc", "graphics")


class SuiteError(Exception):
    pass


def file_name(feature, way):
    return f"{feature}-{way}.TXT".upper()


def read_text(data):
    """A stopped console can leave wrong bytes, and they must not go to the terminal."""
    text = data.decode("ascii", "replace")
    return "".join(char if char.isprintable() or char in "\r\n" else "?" for char in text)


def read_folder(folder):
    return {path.name: path.read_bytes() for path in folder.iterdir()}


def read_stick(image, changes):
    data = image.read_bytes()
    if changes.exists():
        data = stick_changes.apply(data, changes.read_bytes())
    return {name[len(FOLDER):]: content for name, content in stick_changes.read_files(data).items()
            if name.upper().startswith(FOLDER)}


def read_texts(files):
    """The stick of a console can change the capital letters of a name."""
    known = {file_name(feature, way) for feature in FEATURES for way in WAYS}
    for name in sorted(files):
        if name.upper() not in known:
            raise SuiteError(f"{name} is not a result file")
    return {name.upper(): read_text(data) for name, data in files.items()}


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
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--stick", type=Path, nargs=2, metavar=("IMAGE", "CHANGES"),
                        help="a stick image of the emulator. CHANGES can be absent")
    source.add_argument("--results", type=Path, metavar="FOLDER",
                        help="the folder SUITE of a Memory Stick, after the programs ran")
    parser.add_argument("--ways", type=read_ways, default=list(WAYS),
                        help="the columns of the table, for example stick,disc")
    args = parser.parse_args(argv)
    try:
        files = read_stick(*args.stick) if args.stick else read_folder(args.results)
        return show(read_texts(files), args.ways)
    except (SuiteError, stick_changes.ChangesError, OSError) as error:
        print(f"feature_suite: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
