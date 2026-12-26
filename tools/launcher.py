#!/usr/bin/env python3
"""Build the desktop app and start it. See docs/use-the-app.md#start-the-app."""
import argparse
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import setup_programs
import start
from setup_events import SetupError
from setup_programs import TOP, run

PACKAGES = "sudo apt update && sudo apt install -y libfontconfig-dev libxkbcommon-x11-dev"
LIBRARIES = "fontconfig", "xkbcommon-x11"
EMULATOR = TOP / "target/fast/psp"
APP = TOP / "launcher/target/release/launcher"


def has_packages():
    try:
        return not subprocess.run(["pkg-config", "--exists", *LIBRARIES], check=False).returncode
    except FileNotFoundError:
        return False


def find_programs():
    """The app cannot install a program, so this also gets everything for the setup of a console."""
    commands = setup_programs.absent_tools()
    if setup_programs.COMPILER in commands:
        setup_programs.examine_old_compiler()
    if not has_packages():
        commands.append(PACKAGES)
    if commands:
        setup_programs.install(commands)
    if not has_packages():
        raise SetupError(f"this computer still needs:\n{PACKAGES}", "absent-programs")


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--build-only", action="store_true", help="do not start the app")
    args = parser.parse_args(argv)
    try:
        find_programs()
        print("Build the app. The first time, this takes some minutes.", flush=True)
        run("cargo", "build", "--release", "--locked", "--manifest-path", TOP / "launcher/Cargo.toml",
            "-p", "launcher")
        if EMULATOR.exists():
            # After an update, a console that is ready must not start the old emulator.
            print("Build the emulator.", flush=True)
            start.build_emulator(None)
        if not args.build_only:
            run(APP)
    except SetupError as error:
        return f"error: {error}"
    except subprocess.CalledProcessError as error:
        return f"error: this command failed: {' '.join(error.cmd)}"
    except KeyboardInterrupt:
        return 130
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
