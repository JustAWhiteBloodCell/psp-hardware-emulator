"""The programs that the setup needs: find them, install the absent ones, and start one."""
import ctypes.util
import os
import re
import shutil
import subprocess
from pathlib import Path

from setup_events import SetupError

TOP = Path(__file__).resolve().parent.parent
PACKAGES = ("sudo apt update && sudo apt install -y build-essential git curl python3 pkgconf "
            "libssl3t64 libsdl3-dev mesa-vulkan-drivers")
RUST = ("curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y "
        "&& ~/.cargo/bin/rustup update stable")
# An interruption leaves only a folder with a different name.
COMPILER = ("new=$(mktemp -d ~/pspdev-new-XXXXXX) && curl --fail --location --output $new/pspdev.tar.gz "
            "https://github.com/pspdev/pspdev/releases/latest/download/pspdev-debian-latest.tar.gz && "
            "tar -xzf $new/pspdev.tar.gz -C $new && mv -T $new/pspdev ~/pspdev && rm -r $new")


def search_path():
    """The Rust of rustup comes before an older one of the system."""
    return f"{Path.home() / '.cargo/bin'}:{os.environ['PATH']}"


def run(*words, firmware=None):
    """Start a program in the folder of the repo. An error of the program stops the setup."""
    environment = {**os.environ, "PATH": search_path(),
                   "PSP_FIRMWARE_DIR": str(firmware or TOP / "firmware")}
    words = [str(word) for word in words]
    with subprocess.Popen(words, cwd=TOP, env=environment) as child:
        try:
            code = child.wait()
        except BaseException:
            child.terminate()  # It then removes its own incomplete files.
            raise
    if code:
        raise subprocess.CalledProcessError(code, words)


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
        raise SetupError("start the commands above, and then use the same command again",
                         "absent-programs") from None
    for command in commands:
        run("sh", "-c", command)
    if absent := absent_tools():
        raise SetupError("this computer still needs:\n" + "\n".join(absent), "absent-programs")


def examine_old_compiler():
    """The folder can have files of the user, so the installation does not write into it."""
    folder = Path.home() / "pspdev"
    if folder.exists() and any(folder.iterdir()):
        raise SetupError(f"{folder} has no PSP compiler. Give this folder a different name first",
                         "absent-programs", f"mv {folder} {folder}-old")


def find_tools(can_install):
    commands = absent_tools()
    if COMPILER in commands:
        examine_old_compiler()
    if commands and not can_install:
        raise SetupError("this computer needs more programs", "absent-programs", "\n".join(commands))
    if commands:
        install(commands)
