#!/usr/bin/env python3
"""Give this command the EBOOT.PBP file of a firmware. It does everything else. See docs/setup.md.

It installs the absent programs, makes the keys and the console, builds the emulator and starts it.
Use the same command each time. The second time, it starts immediately.
"""
import argparse
import hashlib
import shlex
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ark_files
from check_keys import ALL_SLOTS, CONSOLE, FILES_1_50, FILES_2_00, FILES_2_71, FILES_5_50, FILES_6_61, UPDATER
from fw_inventory import check_updater
from id_storage import read_storage
from ipl_image import ImageError
from key_file import add_lines, key_lines, new_file, remove_double_names
from setup_events import Events, SetupError, Terminal, take_output
from setup_programs import find_tools, run

TOP = Path(__file__).resolve().parent.parent
NAMES = {**dict.fromkeys(("1.50", "1.51", "1.52"), UPDATER | FILES_1_50),
         **dict.fromkeys(("2.00", "2.01", "2.50"), UPDATER | FILES_2_00 | CONSOLE),
         "2.71": UPDATER | FILES_2_71 | CONSOLE | ALL_SLOTS,
         "3.52": UPDATER | CONSOLE | ALL_SLOTS,
         "5.50": UPDATER | FILES_5_50 | CONSOLE | ALL_SLOTS,
         ark_files.VERSION: UPDATER | FILES_6_61 | CONSOLE | ALL_SLOTS}
FROM_UPDATER = "psar-names-"
PPSSPP = "https://github.com/hrydgard/ppsspp"
PPSSPP_COMMIT = "96a3b9134c58dc2760afe3b9f7fe12bd8efe0580"
CRATES = "https://crates.io"
VERSION_FILE = "firmware-version"
CUSTOM_FILE = "custom-firmware"
NAND_PARTS = 4
BOOT_ROM_SIZE = 4096
FIRST_START = """
This is the first start of this console. In the window:
  1. If a blue page tells that the settings are corrupted, press the key C.
     This is correct for 1.50 to 1.52. With 6.61, do not press it.
  2. Select your settings. The right arrow key goes to the next page.
  3. On the last page, press the key X.
  4. When you see the menu, click End above the picture."""
CANNOT_START = """the emulator cannot start firmware {} now. It starts these: {}.
From 2.60, the first program of the firmware needs data of the real boot ROM. 1.00 needs a NAND
dump."""
# These start only with the dump of the user. See docs/hardware/boot.md#why-the-boot-rom-is-important
NEEDS_BOOT_ROM = ("2.71", "3.52", "5.50", ark_files.VERSION)
TWO_WAYS = """firmware 6.61 needs one of these:
1. The files of ARK-4, which is a custom firmware. Give the folder of your release:
  python3 -I tools/start.py {0} --ark /path/to/ARK4
2. A dump of the boot ROM of your own console, for the firmware with no changes.
docs/dump-your-boot-rom.md tells how to make it:
  python3 -I tools/start.py {0} --boot-rom /path/to/dump.bin"""
ONE_WAY = """firmware {} needs a dump of the boot ROM of your own console.
docs/dump-your-boot-rom.md tells how to make it:
  python3 -I tools/start.py {} --boot-rom /path/to/dump.bin"""
FORGOT_BOOT_ROM = """{} has the official firmware {}, which needs your dump of the boot ROM at each start:
  python3 -I tools/start.py {} --boot-rom /path/to/dump.bin"""
OTHER_FIRMWARE = """{} has {}, and your options are for {}. Use the options of this console, or give a
new folder after --console"""
ONLY_WITH_ARK = "ARK-4 needs the updater of 6.61, and this is the updater of {}. Use the command without --ark"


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


def run_network(*words):
    try:
        run(*words)
    except subprocess.CalledProcessError as error:
        raise SetupError(f"this command failed: {' '.join(error.cmd)}", "no-network") from None


def add_keys(necessary, updater, out):
    """Get the absent names. A name that is there does not change."""
    absent = necessary - key_lines(TOP / "firmware/keys.txt").keys()
    from_updater = {name for name in absent if name.startswith(FROM_UPDATER)}
    if absent - from_updater:
        add_ppsspp_keys(out)
    if from_updater:
        run(sys.executable, "-I", "tools/name_list_key.py", updater)
    absent = necessary - key_lines(TOP / "firmware/keys.txt").keys()
    if absent:
        raise SetupError(f"no command gives these keys: {', '.join(sorted(absent))}. Add them to "
                         "firmware/keys.txt. See firmware/README.md", "absent-keys")


def add_ppsspp_keys(out):
    out.use_network(PPSSPP, "Get the keys from the source of PPSSPP")
    with tempfile.TemporaryDirectory() as folder:
        source = Path(folder) / "ppsspp"
        run("git", "init", "-q", source)
        run_network("git", "-C", source, "fetch", "-q", "--depth", 1, "--filter=blob:none", PPSSPP, PPSSPP_COMMIT)
        run("git", "-C", source, "checkout", "-q", "FETCH_HEAD", "--", "ext/libkirk", "Core/ELF")
        run(sys.executable, "-I", "tools/ppsspp_keys.py", source, firmware=Path(folder))
        new = key_lines(Path(folder) / "keys.txt")
    add_lines(TOP / "firmware/keys.txt", new)


def add_modules(ark, files):
    for module in ark.modules:
        shutil.copyfile(module, files / "flash0/kd" / module.name)


def find_ipl(files, updater, folder):
    """The name in the updater depends on the firmware. The oldest updaters have the IPL in a module."""
    found = sorted((files / "ipl").glob("*"))
    if len(found) > 1:
        names = ", ".join(file.name for file in found)
        raise SetupError(f"the updater has more than one IPL: {names}", "unknown-ipl")
    if found:
        return found[0]
    ipl = folder / "ipl.bin"
    run(sys.executable, "-I", "tools/updater_ipl.py", updater, ipl)
    return ipl


def make_nand(updater, image, ark, out):
    unpacked = TOP / "firmware/unpacked"
    unpacked.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=unpacked) as folder:
        parts, files = Path(folder) / "parts", Path(folder) / "files"
        python = sys.executable, "-I"
        run(*python, "tools/pbp.py", "extract", updater, parts)
        out.progress(1, NAND_PARTS)
        run(*python, "tools/psar.py", "extract", parts / "DATA.PSAR", files)
        out.progress(2, NAND_PARTS)
        options = ["--invented-regions"]
        if (files / "flash1").is_dir():
            # Without these empty folders, the firmware tells that its settings are corrupted.
            options += ["--flash1", files / "flash1"]
        if ark:
            ipl = ark.ipl
            add_modules(ark, files)
        else:
            ipl = find_ipl(files, updater, Path(folder))
        out.progress(3, NAND_PARTS)
        with new_file(image) as part:
            run(*python, "tools/nand_image.py", ipl, files / "flash0", part, *options)


def make_stick(image, ark):
    with tempfile.TemporaryDirectory() as folder, new_file(image) as part:
        if ark:
            shutil.copytree(ark.save_data, Path(folder) / "PSP/SAVEDATA" / ark.save_data.name)
        run(sys.executable, "-I", "tools/stick_image.py", folder, part, "--megabytes", 1024)


def usual_folder(version, has_ark):
    end = "-official" if version == ark_files.VERSION and not has_ark else ""
    return TOP / "firmware/consoles" / f"psp-{version.replace('.', '')}{end}"


def console_folder(place, version, has_ark):
    """A folder with an image must be a console with the same firmware."""
    usual = usual_folder(version, has_ark)
    console = place or usual
    if console.parent != usual.parent:
        raise SetupError(f"the folder of the console must be in {usual.parent}", "wrong-folder")
    if not is_made(console):
        return console  # A stopped setup leaves only the version.
    file = console / VERSION_FILE
    if file.exists():
        found = file.read_text().strip()
    else:
        found = version if console == usual else "of unknown version"
    if found != version:
        raise SetupError(f"{console} already has a console with firmware {found}", "console-exists")
    if is_ark(console) != has_ark:
        names = {True: "ARK-4", False: f"the official firmware {version}"}
        raise SetupError(OTHER_FIRMWARE.format(console, names[not has_ark], names[has_ark]), "console-exists")
    return console


def is_made(console):
    return (console / "nand.bin").exists()


def is_ark(console):
    return (console / CUSTOM_FILE).exists()


def no_way(args, version):
    """The launcher app asks for the folder of ARK-4 after the code `needs-ark`."""
    if version == ark_files.VERSION:
        return SetupError(TWO_WAYS.format(same_words(args)), "needs-ark")
    return SetupError(ONE_WAY.format(version, same_words(args)), "needs-boot-rom")


def wants_ark(args, version, place):
    """The options decide. Without them, a console that is there decides."""
    if version not in NEEDS_BOOT_ROM or args.ark or args.boot_rom:
        return bool(args.ark)
    places = [place] if place else [usual_folder(version, has_ark) for has_ark in (True, False)]
    console = next(filter(is_made, places), None)
    if not console:
        raise no_way(args, version)
    if not is_ark(console):
        raise SetupError(FORGOT_BOOT_ROM.format(console, version, same_words(args)), "needs-boot-rom")
    return True


def steps_for(console, version):
    has_keys = NAMES[version] <= key_lines(TOP / "firmware/keys.txt").keys()
    return [(name, text) for name, text, is_necessary in (
        ("programs", "Look for the necessary programs", True),
        ("keys", "Get the keys", not has_keys),
        ("boot-rom", "Build the boot program", True),
        ("emulator", "Build the emulator", True),
        ("nand", "Make the image of the firmware", not (console / "nand.bin").exists()),
        ("stick", "Make the Memory Stick", not (console / "stick.img").exists())) if is_necessary]


def make_console(updater, version, console, ark, out):
    remove_double_names(TOP / "firmware/keys.txt")
    work = {
        "programs": lambda: find_tools(out.can_install),
        "keys": lambda: add_keys(NAMES[version], updater, out),
        "boot-rom": lambda: run("make", "-s", "-C", "bootrom", "build/bootrom.bin"),
        "emulator": lambda: build_emulator(out),
        "nand": lambda: make_nand(updater, console / "nand.bin", ark, out),
        "stick": lambda: make_stick(console / "stick.img", ark),
    }
    steps = steps_for(console, version)
    out.steps(steps)
    for name, _ in steps:
        with out.step(name):
            work[name]()


def write_version(console, version, has_ark):
    """The launcher app cannot read these facts quickly from the image."""
    console.mkdir(parents=True, exist_ok=True)
    facts = {VERSION_FILE: version, **({CUSTOM_FILE: "ARK-4"} if has_ark else {})}
    if not has_ark:
        (console / CUSTOM_FILE).unlink(missing_ok=True)
    for name, text in facts.items():
        with new_file(console / name) as part:
            part.write_text(text)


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


def start(console, disc, options=()):
    if disc:
        examine_regions(console)
    emulator = TOP / "target/fast/psp", "--console", console, *options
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


def examine_version(version, ark):
    if version not in NAMES:
        raise SetupError(CANNOT_START.format(version, ", ".join(NAMES)), "cannot-start")
    if ark and version != ark_files.VERSION:
        raise SetupError(ONLY_WITH_ARK.format(version), "cannot-start")


def same_words(args):
    """Give the files and the console of this start again, for a command that a person can paste."""
    words = [args.updater, args.disc, *(("--console", args.console) if args.console else ()),
             *emulator_options(args)]
    return shlex.join(str(word) for word in words if word)


def emulator_options(args):
    """The emulator has the same names for these options."""
    return *(("--boot-rom", args.boot_rom) if args.boot_rom else ()), *(("--sdl-window",) if args.sdl_window else ())


def complete_boot_rom(file):
    """The emulator starts in a different folder, so it needs the full path."""
    size = existing(file.resolve()).stat().st_size
    if size != BOOT_ROM_SIZE:
        raise SetupError(f"{file} has {size} bytes, and a boot ROM has {BOOT_ROM_SIZE}", "wrong-boot-rom")
    return file.resolve()


def find_ark(args, console):
    """A complete console does not need the files of ARK-4 again."""
    if is_complete(console):
        return None
    if not args.ark:
        raise SetupError(TWO_WAYS.format(same_words(args)), "needs-ark")
    return ark_files.find(args.ark.resolve())


def is_complete(console):
    return all((console / name).exists() for name in ("nand.bin", "stick.img"))


def check(args, out):
    version = version_of(existing(Path(args.updater).resolve()))
    reason, absent = None, []
    try:
        examine_version(version, args.ark)
        if version in NEEDS_BOOT_ROM and not (args.ark or args.boot_rom):
            raise no_way(args, version)
        if args.ark:
            ark_files.find(args.ark.resolve())
    except SetupError as error:
        reason, absent = str(error), error.values.get("absent", [])
    out.write("check", version=version, can_start=reason is None, reason=reason,
              needs_ark=version == ark_files.VERSION and bool(args.ark or not args.boot_rom), absent=absent)


def setup(args, out):
    if args.boot_rom:
        args.boot_rom = complete_boot_rom(args.boot_rom)
    if is_address(args.updater):
        find_tools(out.can_install)
    disc = args.disc and existing(args.disc.resolve())
    updater = existing(local_file(args.updater, out))
    version = version_of(updater)
    examine_version(version, args.ark)
    place = args.console and args.console.resolve()
    has_ark = wants_ark(args, version, place)
    console = console_folder(place, version, has_ark)
    ark = find_ark(args, console) if has_ark else None
    write_version(console, version, has_ark)
    make_console(updater, version, console, ark, out)
    if args.setup_only:
        out.ready(console)
    else:
        start(console, disc, emulator_options(args))


def read_arguments(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("updater", help="the EBOOT.PBP file of a firmware updater, or its web address")
    parser.add_argument("disc", type=Path, nargs="?", help="the ISO file of a game")
    parser.add_argument("--ark", type=Path, metavar="FOLDER", help="the folder of an ARK-4 release, only for 6.61")
    parser.add_argument("--console", type=Path, metavar="FOLDER", help="a folder in firmware/consoles")
    parser.add_argument("--boot-rom", type=Path, metavar="FILE",
                        help="your dump of a real boot ROM, in place of our own one. See docs/playing.md")
    parser.add_argument("--sdl-window", action="store_true",
                        help="draw the window without the GPU, if the picture is not smooth")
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
        out.error(error, error.code, error.commands, **error.values)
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
