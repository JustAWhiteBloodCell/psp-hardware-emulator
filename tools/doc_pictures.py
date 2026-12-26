#!/usr/bin/env python3
"""Make the pictures of the documents again. See docs/documents.md#pictures."""
import argparse
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import draw_tiles
import feature_runs
import suite_driver
from feature_runs import RunError
from firmware_suite import build
from fw_inventory import default_root
from ppm_png import PictureError, cut, enlarge, png, read_ppm, sheet

REPO = Path(__file__).resolve().parent.parent
PICTURES_FOLDER = REPO / "docs/pictures"
# The checks of the filters in guest/suite/shading/filter.c draw 16 x 16 pixels.
SIDE, SCALE, GAP = 16, 12, 12


def test_picture(setup):
    return host_picture(setup, "--image")


def menu_bar(setup):
    return host_picture(setup, "--capture-window")


def host_picture(setup, option):
    """These pictures need no firmware."""
    file = setup.folder / "host.ppm"
    subprocess.run([setup.program, option, file], env=setup.environment, check=True)
    return read_ppm(file.read_bytes())


def colors(setup):
    return last_picture(setup, "colors")


def suite_cells(setup):
    return last_picture(setup, "suite/graphics")


def last_picture(setup, name):
    """Start the program from a disc."""
    guest = build_guest(name)
    feature_runs.run(setup, guest, "disc")
    [file] = (setup.folder / f"{guest.name}-disc/pictures").glob("*.ppm")
    return read_ppm(file.read_bytes())


def texture_filters(setup):
    return filters_of(tiles_of(setup, "shading"))


def filters_of(tiles):
    """The nearest filter and the linear filter are the last two checks. Each one has two draws."""
    if len(tiles) < 4:
        raise RunError("the checks of the filters did not draw")
    both = [enlarge(cut(tile, SIDE, SIDE), SCALE) for tile in (tiles[-3], tiles[-1])]
    return sheet(both, len(both), GAP)


def tiles_of(setup, name):
    guest, folder = build_guest(f"suite/{name}"), setup.folder / f"{name}-files"
    folder.mkdir()
    feature_runs.copy_console(setup.console, folder)
    feature_runs.make_stick(setup, guest, "disc", folder / "stick.img")
    command = [setup.program, "--boot", setup.boot_rom, setup.console / "nand.bin", setup.keys]
    console = ["--nand-changes", folder / "nand.changes", "--syscon-state", folder / "syscon"]
    options = ["--memory-stick", folder / "stick.img",
               "--memory-stick-changes", folder / "stick.changes",
               "--disc", feature_runs.disc_of(guest)]
    return draw_tiles.collect(command, console, options, folder / "work", setup.environment)


def build_guest(name):
    guest = REPO / "guest" / name
    subprocess.run(["make", "-s", "-C", guest, "stick", "iso"], check=True,
                   stdout=subprocess.DEVNULL)
    return guest


# The name of each file, and the function that makes its picture.
PICTURES = {
    "test-picture": test_picture,
    "menu-bar": menu_bar,
    "colors": colors,
    "suite-cells": suite_cells,
    "texture-filters": texture_filters,
}

WITHOUT_CONSOLE = ("test-picture", "menu-bar")


def make_pictures(args, folder):
    firmware = default_root()
    console = args.console and args.console.resolve()
    build(folder / "psp")
    setup = feature_runs.Setup(folder / "psp", REPO / "bootrom/build/bootrom.bin",
                               firmware / "keys.txt", console, folder,
                               suite_driver.environment())
    PICTURES_FOLDER.mkdir(exist_ok=True)
    for name in args.only or PICTURES:
        file = PICTURES_FOLDER / f"{name}.png"
        file.write_bytes(png(PICTURES[name](setup)))
        print(file.relative_to(REPO), flush=True)


def arguments(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--console", type=Path, metavar="FOLDER",
                        help="a console with 1.50 and completed settings. Not for "
                             + ", ".join(WITHOUT_CONSOLE))
    parser.add_argument("--only", action="append", choices=PICTURES, metavar="NAME",
                        help=f"one picture: {', '.join(PICTURES)}")
    args = parser.parse_args(argv)
    names = [name for name in args.only or PICTURES if name not in WITHOUT_CONSOLE]
    if names and args.console is None:
        parser.error(f"--console is necessary for {', '.join(names)}")
    return args


def main(argv):
    args = arguments(argv)
    suite = default_root() / "suite"
    suite.mkdir(exist_ok=True)
    # The files have data of the firmware, so they stay in the folder that git ignores.
    folder = Path(tempfile.mkdtemp(prefix="pictures-", dir=suite))
    try:
        make_pictures(args, folder)
    except (RunError, PictureError, suite_driver.DriverError, subprocess.CalledProcessError,
            OSError) as error:
        print(f"doc_pictures: {error}", file=sys.stderr)
        return 1
    finally:
        shutil.rmtree(folder)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
