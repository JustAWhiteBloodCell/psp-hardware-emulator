#!/usr/bin/env python3
"""Show which features operate on a firmware. See docs/feature-suite.md."""
import argparse
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import feature_results as results
import feature_runs
import stick_changes
import suite_driver
from feature_results import Kind, Outcome
from firmware_suite import build
from fw_inventory import default_root
from suite_programs import handle_termination

REPO = Path(__file__).resolve().parent.parent
GUEST = REPO / "guest/suite"
FOLDER = "SUITE/"
# A program that does not finish can leave its files here.
WORK = "WORK"
WAYS = ("stick", "disc", "iso")
# The features that have a program, or get one first. See docs/feature-suite.md#features
FEATURES = ("module", "threads", "files-stick", "files-disc", "memory", "sound", "save-data",
            "clock", "exit", "sleep", "vfpu", "graphics", "display", "buttons", "shading", "vertices",
            "texels", "dialogs", "buffers", "sound-synthesis")


class SuiteError(Exception):
    pass


def file_name(feature, way):
    return f"{feature}-{way}.TXT".upper()


def read_text(data):
    """A stopped console can leave wrong bytes, and they must not go to the terminal."""
    text = data.decode("ascii", "replace")
    return "".join(char if char.isprintable() or char in "\r\n" else "?" for char in text)


def read_folder(folder):
    return {path.name: path.read_bytes() for path in folder.iterdir()
            if path.name.upper() != WORK}


def read_stick(image, changes):
    data = image.read_bytes()
    if changes.exists():
        data = stick_changes.apply(data, changes.read_bytes())
    return only_results(stick_changes.read_files(data))


def only_results(files):
    return {name[len(FOLDER):]: content for name, content in files.items()
            if name.upper().startswith(FOLDER)
            and not name.upper().startswith(f"{FOLDER}{WORK}/")}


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


def run_program(setup, feature, way):
    print(f"runs {feature}, {way}", file=sys.stderr, flush=True)
    result = feature_runs.run(setup, GUEST / feature, way)
    if isinstance(result, Outcome):
        return result
    files = read_texts(only_results(result))
    if file_name(feature, way) not in files:
        return Outcome(Kind.NO_RESULT, f"the program wrote {', '.join(files) or 'no result file'}")
    return outcome(files, feature, way)


def prepare(args, presses):
    """Build the emulator, and make a new folder on the disk for the files of the runs."""
    firmware = default_root()
    boot_rom, keys = REPO / "bootrom/build/bootrom.bin", firmware / "keys.txt"
    for path in (boot_rom, keys):
        if not path.is_file():
            raise SuiteError(f"{path} is absent. See docs/playing.md")
    (firmware / "suite").mkdir(exist_ok=True)
    folder = Path(tempfile.mkdtemp(prefix="features-", dir=firmware / "suite"))
    build(folder / "psp")
    return feature_runs.Setup(folder / "psp", boot_rom, keys, args.console, folder,
                              suite_driver.environment(), presses, args.stick_files)


def run_all(args, features):
    presses = feature_runs.read_presses(args.presses.read_text()) if args.presses else None
    setup = prepare(args, presses)
    rows = {feature: [run_program(setup, feature, way) for way in args.ways]
            for feature in features}
    print(f"the files of the runs are in {setup.folder}")
    return rows


def read_all(args, features):
    files = read_texts(read_stick(*args.stick) if args.stick else read_folder(args.results))
    return {feature: [outcome(files, feature, way) for way in args.ways] for feature in features}


def show(rows, ways):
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


def read_arguments(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--console", type=Path, metavar="FOLDER",
                        help="start the programs in the emulator with this console folder")
    source.add_argument("--stick", type=Path, nargs=2, metavar=("IMAGE", "CHANGES"),
                        help="a stick image of the emulator. CHANGES can be absent")
    source.add_argument("--results", type=Path, metavar="FOLDER",
                        help="the folder SUITE of a Memory Stick, after the programs ran")
    parser.add_argument("--presses", type=Path, metavar="FILE",
                        help="the buttons that start the program of the stick or the ISO, with --console")
    parser.add_argument("--stick-files", type=Path, metavar="FOLDER",
                        help="files that the firmware needs on each stick, with --console")
    parser.add_argument("--only", choices=FEATURES, help="one program")
    parser.add_argument("--ways", type=read_ways, default=list(WAYS),
                        help="the columns of the table, for example stick,disc")
    args = parser.parse_args(argv)
    if (args.presses or args.stick_files) and not args.console:
        parser.error("--presses and --stick-files need --console")
    return args


def main(argv):
    args = read_arguments(argv)
    features = (args.only,) if args.only else FEATURES
    try:
        rows = run_all(args, features) if args.console else read_all(args, features)
        code = show(rows, args.ways)
    except (SuiteError, stick_changes.ChangesError, feature_runs.RunError,
            suite_driver.DriverError, subprocess.CalledProcessError, OSError) as error:
        print(f"feature_suite: {error}", file=sys.stderr)
        return 1
    # One program is not the complete suite.
    return code or (2 if args.only else 0)


if __name__ == "__main__":
    handle_termination()
    sys.exit(main(sys.argv[1:]))
