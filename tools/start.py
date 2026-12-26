#!/usr/bin/env python3
"""Give this command the EBOOT.PBP file of a firmware. It does everything else. See docs/setup.md.

It installs the absent programs, makes the keys and the console, builds the emulator and starts it.
Use the same command each time. The second time, it starts immediately.
"""
import argparse
import contextlib
import ctypes.util
import hashlib
import os
import re
import shutil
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

TOP = Path(__file__).resolve().parent.parent
NAMES = {**dict.fromkeys(("1.50", "1.51", "1.52"), UPDATER | FILES_1_50),
         **dict.fromkeys(("2.00", "2.01", "2.50"), UPDATER | FILES_2_00 | CONSOLE)}
PPSSPP = "https://github.com/hrydgard/ppsspp"
PPSSPP_COMMIT = "96a3b9134c58dc2760afe3b9f7fe12bd8efe0580"
PACKAGES = ("sudo apt update && sudo apt install -y build-essential git curl python3 pkgconf "
            "libssl3t64 libsdl3-dev mesa-vulkan-drivers")
RUST = ("curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y "
        "&& ~/.cargo/bin/rustup update stable")
# An interruption leaves only a folder with a different name.
COMPILER = ("new=$(mktemp -d ~/pspdev-new-XXXXXX) && curl --fail --location --output $new/pspdev.tar.gz "
            "https://github.com/pspdev/pspdev/releases/latest/download/pspdev-debian-latest.tar.gz && "
            "tar -xzf $new/pspdev.tar.gz -C $new && mv -T $new/pspdev ~/pspdev && rm -r $new")
FIRST_START = """
This is the first start of this console. In the window:
  1. A blue page tells that the settings are corrupted. This is correct. Press the key C.
  2. Select your settings. The right arrow key goes to the next page.
  3. On the last page, press the key X.
  4. When you see the menu, click End above the picture."""


CANNOT_START = """the emulator cannot start firmware {} now. It starts these: {}.
From 2.60, the first program of the firmware needs data of the real boot ROM, and we have no dump
of it. For 6.61 with a file of ARK-4, see docs/targets.md. 1.00 needs a NAND dump."""


class SetupError(Exception):
    pass


def search_path():
    """The Rust of rustup comes before an older one of the system."""
    return f"{Path.home() / '.cargo/bin'}:{os.environ['PATH']}"


def run(*words, firmware=None):
    """Start a program in the folder of the repo. An error of the program stops the setup."""
    environment = {**os.environ, "PATH": search_path(),
                   "PSP_FIRMWARE_DIR": str(firmware or TOP / "firmware")}
    subprocess.run([str(word) for word in words], cwd=TOP, env=environment, check=True)


def is_new_rust(text):
    """Compare the text of `cargo --version` with the version that the emulator needs."""
    needed = re.search(r'rust-version = "(\d+)\.(\d+)', (TOP / "Cargo.toml").read_text())
    found = re.match(r"cargo (\d+)\.(\d+)", text)
    return bool(found) and tuple(map(int, found.groups())) >= tuple(map(int, needed.groups()))


def has_rust():
    cargo = shutil.which("cargo", path=search_path())
    return bool(cargo) and is_new_rust(
        subprocess.run([cargo, "--version"], capture_output=True, text=True, check=False).stdout)


def has_packages():
    return (all(map(shutil.which, ("git", "make", "cc", "curl", "pkg-config")))
            and not subprocess.run(["pkg-config", "--exists", "sdl3 >= 3.2.0"], check=False).returncode
            and bool(ctypes.util.find_library("crypto"))
            and any(any(Path(folder).glob("vulkan/icd.d/*.json")) for folder in ("/usr/share", "/etc")))


def absent_tools():
    """The commands that install what this computer does not have."""
    has_compiler = (Path.home() / "pspdev/bin/psp-gcc").exists()
    return [command for command, is_here in (
        (PACKAGES, has_packages()), (RUST, has_rust()), (COMPILER, has_compiler)) if not is_here]


def install(commands):
    print("This computer needs these programs. The commands that install them:\n")
    print(*commands, sep="\n", flush=True)
    try:
        input("\nPress Enter to start them now, or Ctrl+C to stop. ")
    except EOFError:
        raise SetupError("start the commands above, and then use the same command again") from None
    for command in commands:
        run("sh", "-c", command)
    if absent := absent_tools():
        raise SetupError("this computer still needs:\n" + "\n".join(absent))


def is_address(place):
    return place.startswith(("https://", "http://"))


def local_file(place):
    """Load a file from a web address of the user. Each address has its own name."""
    if not is_address(place):
        return Path(place).resolve()
    name = hashlib.sha256(place.encode()).hexdigest()[:16]
    file = TOP / "firmware/updaters" / f"from-web-{name}.PBP"
    file.parent.mkdir(parents=True, exist_ok=True)
    if not file.exists():
        with new_file(file) as part:
            run("curl", "--fail", "--location", "--output", part, "--", place)
            version_of(part)  # A page of a web site must not get the name of the updater.
    return file


def install_absent_tools():
    if commands := absent_tools():
        install(commands)


def version_of(updater):
    try:
        # Only the updater of 1.00 has no version.
        return (check_updater(updater.read_bytes()).split("'") + ["1.00"])[1]
    except (ValueError, IndexError, struct.error) as error:
        raise SetupError(f"{updater} is not a correct updater: {error}") from None


def key_lines(file):
    lines = file.read_text().splitlines() if file.exists() else []
    names = {}
    for line in lines:
        if "=" in line and line[0] != "#":
            names.setdefault(line.split("=")[0].strip(), line)
    return names


@contextlib.contextmanager
def new_file(out):
    """An interruption leaves only the file with the other name."""
    part = out.with_name(out.name + ".new")
    part.unlink(missing_ok=True)
    yield part
    part.replace(out)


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


def add_keys(necessary):
    """Get the absent names from the source of PPSSPP. A name that is there does not change."""
    file = TOP / "firmware/keys.txt"
    remove_double_names(file)
    old = key_lines(file)
    if necessary <= old.keys():
        return
    with tempfile.TemporaryDirectory() as folder:
        source = Path(folder) / "ppsspp"
        run("git", "init", "-q", source)
        run("git", "-C", source, "fetch", "-q", "--depth", 1, "--filter=blob:none", PPSSPP, PPSSPP_COMMIT)
        run("git", "-C", source, "checkout", "-q", "FETCH_HEAD", "--", "ext/libkirk", "Core/ELF")
        run(sys.executable, "-I", "tools/ppsspp_keys.py", source, firmware=Path(folder))
        new = key_lines(Path(folder) / "keys.txt")
    text = file.read_text() if old else "# Do not share this file. See firmware/README.md."
    lines = [line for name, line in new.items() if name not in old]
    with new_file(file) as part:
        part.write_text("\n".join([text.rstrip("\n"), *lines, ""]))
        if old:
            shutil.copymode(file, part)


def make_nand(updater, out):
    unpacked = TOP / "firmware/unpacked"
    unpacked.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=unpacked) as folder:
        parts, files = Path(folder) / "parts", Path(folder) / "files"
        python = sys.executable, "-I"
        run(*python, "tools/pbp.py", "extract", updater, parts)
        run(*python, "tools/psar.py", "extract", parts / "DATA.PSAR", files)
        ipl = files / "ipl/psp_ipl.bin"
        if not ipl.exists():
            ipl = Path(folder) / "ipl.bin"
            run(*python, "tools/updater_ipl.py", updater, ipl)
        with new_file(out) as part:
            run(*python, "tools/nand_image.py", ipl, files / "flash0", part, "--invented-regions")


def make_stick(out):
    with tempfile.TemporaryDirectory() as folder, new_file(out) as part:
        run(sys.executable, "-I", "tools/stick_image.py", folder, part, "--megabytes", 1024)


def make_console(updater, version):
    console = TOP / "firmware/consoles" / f"psp-{version.replace('.', '')}"
    console.mkdir(parents=True, exist_ok=True)
    add_keys(NAMES[version])
    run("make", "-s", "-C", "bootrom", "build/bootrom.bin")
    run("cargo", "build", "--profile", "fast", "--locked", "-p", "psp")
    if not (console / "nand.bin").exists():
        make_nand(updater, console / "nand.bin")
    if not (console / "stick.img").exists():
        make_stick(console / "stick.img")
    return console


def examine_regions(console):
    """An image from an older command can have no region codes. An unknown storage is not an error."""
    try:
        leaves = read_storage((console / "nand.bin").read_bytes())
    except ImageError:
        return
    if not leaves:
        raise SetupError(f"{console} cannot read a disc, because its image has no region codes. "
                         "Give this folder a different name, and use the same command again")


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


def setup(updater, disc):
    if is_address(updater):
        install_absent_tools()
    updater = local_file(updater)
    for file in filter(None, (updater, disc)):
        if not file.is_file():
            raise SetupError(f"{file} does not exist")
    version = version_of(updater)
    if version not in NAMES:
        raise SetupError(CANNOT_START.format(version, ", ".join(NAMES)))
    install_absent_tools()
    start(make_console(updater, version), disc)


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("updater", help="the EBOOT.PBP file of a firmware updater, or its web address")
    parser.add_argument("disc", type=Path, nargs="?", help="the ISO file of a game")
    args = parser.parse_args(argv)
    try:
        setup(args.updater, args.disc and args.disc.resolve())
    except subprocess.CalledProcessError as error:
        print(f"start: this command failed: {' '.join(error.cmd)}", file=sys.stderr)
        return 1
    except (SetupError, OSError) as error:
        print(f"start: {error}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("start: interrupted. Use the same command to continue", file=sys.stderr)
        return 130
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
