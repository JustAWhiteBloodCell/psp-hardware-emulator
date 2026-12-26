#!/usr/bin/env python3
"""Give this command the EBOOT.PBP file of a firmware. It does everything else. See docs/setup.md.

It installs the absent programs, makes the keys and the console, builds the emulator and starts it.
Use the same command each time. The second time, it starts immediately.
"""
import argparse
import contextlib
import hashlib
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_keys import CONSOLE, FILES_1_50, FILES_2_00, UPDATER
from fw_inventory import check_updater
from id_storage import read_storage
from ipl_image import ImageError
from setup_events import Events, SetupError, Terminal, take_output
from setup_programs import find_tools, run

TOP = Path(__file__).resolve().parent.parent
NAMES = {**dict.fromkeys(("1.50", "1.51", "1.52"), UPDATER | FILES_1_50),
         **dict.fromkeys(("2.00", "2.01", "2.50"), UPDATER | FILES_2_00 | CONSOLE)}
PPSSPP = "https://github.com/hrydgard/ppsspp"
PPSSPP_COMMIT = "96a3b9134c58dc2760afe3b9f7fe12bd8efe0580"
CRATES = "https://crates.io"
VERSION_FILE = "firmware-version"
NAND_PARTS = 4
FIRST_START = """
This is the first start of this console. In the window:
  1. A blue page tells that the settings are corrupted. This is correct. Press the key C.
  2. Select your settings. The right arrow key goes to the next page.
  3. On the last page, press the key X.
  4. When you see the menu, click End above the picture."""
CANNOT_START = """the emulator cannot start firmware {} now. It starts these: {}.
From 2.60, the first program of the firmware needs data of the real boot ROM, and we have no dump
of it. For 6.61 with a file of ARK-4, see docs/targets.md. 1.00 needs a NAND dump."""


class Stopped(BaseException):
    """The person or the app sent SIGTERM."""


def is_address(place):
    return place.startswith(("https://", "http://"))


def local_file(place, out):
    """Load a file from a web address of the user. Each address has its own name."""
    if not is_address(place):
        return Path(place).resolve()
    name = hashlib.sha256(place.encode()).hexdigest()[:16]
    file = TOP / "firmware/updaters" / f"from-web-{name}.PBP"
    file.parent.mkdir(parents=True, exist_ok=True)
    if not file.exists():
        out.use_network(place, "Get your updater")
        with new_file(file) as part:
            run_network("curl", "--fail", "--location", "--output", part, "--", place)
            version_of(part)  # A page of a web site must not get the name of the updater.
    return file


def version_of(updater):
    try:
        # Only the updater of 1.00 has no version.
        return (check_updater(updater.read_bytes()).split("'") + ["1.00"])[1]
    except (ValueError, IndexError, struct.error) as error:
        raise SetupError(f"{updater} is not a correct updater: {error}", "not-an-updater") from None


def key_lines(file):
    lines = file.read_text().splitlines() if file.exists() else []
    names = {}
    for line in lines:
        if "=" in line and line[0] != "#":
            names.setdefault(line.split("=")[0].strip(), line)
    return names


@contextlib.contextmanager
def new_file(out):
    """The file gets its name only when it is complete."""
    part = out.with_name(out.name + ".new")
    part.unlink(missing_ok=True)
    try:
        yield part
        part.replace(out)
    finally:
        part.unlink(missing_ok=True)


def run_network(*words):
    try:
        run(*words)
    except subprocess.CalledProcessError as error:
        raise SetupError(f"this command failed: {' '.join(error.cmd)}", "no-network") from None


def remove_double_names(file):
    """The tools refuse a name that comes two times. The first line of a name stays."""
    text = file.read_text() if file.exists() else ""
    names = key_lines(file)
    lines = [line for line in text.splitlines() if "=" not in line or line[0] == "#"]
    if len(lines) + len(names) == len(text.splitlines()):
        return
    with tempfile.NamedTemporaryFile(dir=file.parent, prefix="keys-old-", suffix=".txt", delete=False) as old:
        old.write(text.encode())
    print(f"keys.txt had names that came two times. The old file is {old.name}")
    with new_file(file) as part:
        part.write_text("\n".join([*lines, *names.values(), ""]))
        shutil.copymode(file, part)


def add_keys(necessary, out):
    """Get the absent names from the source of PPSSPP. A name that is there does not change."""
    file = TOP / "firmware/keys.txt"
    old = key_lines(file)
    if necessary <= old.keys():
        return
    out.use_network(PPSSPP, "Get the keys from the source of PPSSPP")
    with tempfile.TemporaryDirectory() as folder:
        source = Path(folder) / "ppsspp"
        run("git", "init", "-q", source)
        run_network("git", "-C", source, "fetch", "-q", "--depth", 1, "--filter=blob:none", PPSSPP, PPSSPP_COMMIT)
        run("git", "-C", source, "checkout", "-q", "FETCH_HEAD", "--", "ext/libkirk", "Core/ELF")
        run(sys.executable, "-I", "tools/ppsspp_keys.py", source, firmware=Path(folder))
        new = key_lines(Path(folder) / "keys.txt")
    text = file.read_text() if old else "# Do not share this file. See firmware/README.md."
    lines = [line for name, line in new.items() if name not in old]
    with new_file(file) as part:
        part.write_text("\n".join([text.rstrip("\n"), *lines, ""]))
        if old:
            shutil.copymode(file, part)


def make_nand(updater, image, out):
    unpacked = TOP / "firmware/unpacked"
    unpacked.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=unpacked) as folder:
        parts, files = Path(folder) / "parts", Path(folder) / "files"
        python = sys.executable, "-I"
        run(*python, "tools/pbp.py", "extract", updater, parts)
        out.progress(1, NAND_PARTS)
        run(*python, "tools/psar.py", "extract", parts / "DATA.PSAR", files)
        out.progress(2, NAND_PARTS)
        ipl = files / "ipl/psp_ipl.bin"
        if not ipl.exists():
            ipl = Path(folder) / "ipl.bin"
            run(*python, "tools/updater_ipl.py", updater, ipl)
        out.progress(3, NAND_PARTS)
        with new_file(image) as part:
            run(*python, "tools/nand_image.py", ipl, files / "flash0", part, "--invented-regions")


def make_stick(out):
    with tempfile.TemporaryDirectory() as folder, new_file(out) as part:
        run(sys.executable, "-I", "tools/stick_image.py", folder, part, "--megabytes", 1024)


def console_folder(place, version):
    """A folder with an image must be a console with the same firmware."""
    consoles = TOP / "firmware/consoles"
    usual = consoles / f"psp-{version.replace('.', '')}"
    console = place or usual
    if console.parent != consoles:
        raise SetupError(f"the folder of the console must be in {consoles}", "wrong-folder")
    if not (console / "nand.bin").exists():
        return console  # A stopped setup leaves only the version.
    file = console / VERSION_FILE
    if file.exists():
        found = file.read_text().strip()
    else:
        found = version if console == usual else "of unknown version"
    if found != version:
        raise SetupError(f"{console} already has a console with firmware {found}", "console-exists")
    return console


def steps_for(console, version):
    has_keys = NAMES[version] <= key_lines(TOP / "firmware/keys.txt").keys()
    return [(name, text) for name, text, is_necessary in (
        ("programs", "Look for the necessary programs", True),
        ("keys", "Get the keys", not has_keys),
        ("boot-rom", "Build the boot program", True),
        ("emulator", "Build the emulator", True),
        ("nand", "Make the image of the firmware", not (console / "nand.bin").exists()),
        ("stick", "Make the Memory Stick", not (console / "stick.img").exists())) if is_necessary]


def make_console(updater, version, console, out):
    remove_double_names(TOP / "firmware/keys.txt")
    work = {
        "programs": lambda: find_tools(out.can_install),
        "keys": lambda: add_keys(NAMES[version], out),
        "boot-rom": lambda: run("make", "-s", "-C", "bootrom", "build/bootrom.bin"),
        "emulator": lambda: build_emulator(out),
        "nand": lambda: make_nand(updater, console / "nand.bin", out),
        "stick": lambda: make_stick(console / "stick.img"),
    }
    steps = steps_for(console, version)
    out.steps(steps)
    for name, _ in steps:
        with out.step(name):
            work[name]()


def write_version(console, version):
    """The launcher app cannot read the version quickly from the image."""
    console.mkdir(parents=True, exist_ok=True)
    with new_file(console / VERSION_FILE) as part:
        part.write_text(version)


def build_emulator(out):
    if not (TOP / "target").exists():
        out.use_network(CRATES, "Get the Rust packages of the emulator")
    run("cargo", "build", "--profile", "fast", "--locked", "-p", "psp")


def examine_regions(console):
    """An image from an older command can have no region codes. An unknown storage is not an error."""
    try:
        leaves = read_storage((console / "nand.bin").read_bytes())
    except ImageError:
        return
    if not leaves:
        raise SetupError(f"{console} cannot read a disc, because its image has no region codes. "
                         "Give this folder a different name, and use the same command again", "no-regions")


def start(console, disc):
    if disc:
        examine_regions(console)
    emulator = TOP / "target/fast/psp", "--console", console
    if not (console / "nand.changes").exists():
        print(FIRST_START + ("\nThen the game starts." if disc else ""), flush=True)
        run(*emulator)
        if not disc:
            return
    run(*emulator, *(("--disc", disc) if disc else ()))


def existing(file):
    if not file.is_file():
        raise SetupError(f"{file} does not exist", "no-file")
    return file


def why_not(version):
    return None if version in NAMES else CANNOT_START.format(version, ", ".join(NAMES))


def check(args, out):
    version = version_of(existing(Path(args.updater).resolve()))
    reason = why_not(version)
    out.write("check", version=version, can_start=reason is None, reason=reason)


def setup(args, out):
    if is_address(args.updater):
        find_tools(out.can_install)
    disc = args.disc and existing(args.disc.resolve())
    updater = existing(local_file(args.updater, out))
    version = version_of(updater)
    if reason := why_not(version):
        raise SetupError(reason, "cannot-start")
    console = console_folder(args.console and args.console.resolve(), version)
    write_version(console, version)
    make_console(updater, version, console, out)
    if args.setup_only:
        out.ready(console)
    else:
        start(console, disc)


def read_arguments(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("updater", help="the EBOOT.PBP file of a firmware updater, or its web address")
    parser.add_argument("disc", type=Path, nargs="?", help="the ISO file of a game")
    parser.add_argument("--console", type=Path, metavar="FOLDER", help="a folder in firmware/consoles")
    parser.add_argument("--setup-only", action="store_true", help="do not start the emulator")
    parser.add_argument("--events", action="store_true",
                        help="write lines of JSON for the launcher app, see docs/setup-events.md")
    parser.add_argument("--check", action="store_true",
                        help="only tell the version of the updater, as a line of JSON")
    args = parser.parse_args(argv)
    if args.events and not args.setup_only:
        parser.error("--events needs --setup-only")
    return args


def stop(*_):
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
    raise Stopped


def main(argv):
    args = read_arguments(argv)
    out = Events(take_output()) if args.events or args.check else Terminal()
    signal.signal(signal.SIGTERM, stop)
    try:
        (check if args.check else setup)(args, out)
    except SetupError as error:
        out.error(error, error.code, error.commands)
        return 1
    except subprocess.CalledProcessError as error:
        out.error(f"this command failed: {' '.join(error.cmd)}", "command-failed")
        return 1
    except OSError as error:
        out.error(error, "file-error")
        return 1
    except (KeyboardInterrupt, Stopped) as error:
        out.error("interrupted. Use the same command to continue", "interrupted")
        return 128 + (signal.SIGTERM if isinstance(error, Stopped) else signal.SIGINT)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
