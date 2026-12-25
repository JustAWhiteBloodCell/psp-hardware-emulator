"""The files of the user for the firmware suite. See docs/testing.md#tier-3-firmware-suite."""
import hashlib
import struct
import sys
import zlib
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import nand_image
import pbp
import psar
from decrypt_psp import ModuleError, read_keys
from fat_image import FatError
from ipl_image import ImageError
from updater_ipl import IplError, read_ipl

UPDATER = "8c1510e901c0891cc761c546967540f7fd4a148144583e852fa9da218e505801"
FLASH0 = "flash0:/"
MAKE_BOOT_ROM = "make -C bootrom build/bootrom.bin"


# None of these errors has a key in its text.
TOOL_ERRORS = (ModuleError, IplError, ImageError, FatError, pbp.PbpError, psar.PsarError,
               struct.error, zlib.error)


class ToolError(Exception):
    pass


class AbsentFile(Exception):
    """The text tells which file is absent, and how to get it."""


@dataclass(frozen=True)
class Files:
    updater: Path
    keys: Path
    boot_rom: Path


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def find_updater(folder):
    for path in sorted(folder.glob("*")):
        if path.suffix.lower() == ".pbp" and sha256(path) == UPDATER:
            return path
    raise AbsentFile(f"the updater of 1.50 is not in {folder}. "
                     f"Put its EBOOT.PBP there. Its SHA-256 is {UPDATER}")


def find(firmware, repo):
    keys, boot_rom = firmware / "keys.txt", repo / "bootrom/build/bootrom.bin"
    updater = find_updater(firmware / "updaters")
    if not keys.is_file():
        raise AbsentFile(f"{keys} is absent. See firmware/README.md#keys")
    if not boot_rom.is_file():
        raise AbsentFile(f"{boot_rom} is absent. Make it with: {MAKE_BOOT_ROM}")
    return Files(updater, keys, boot_rom)


def make_nand_image(files, leaves):
    """Give an image that has only data of the updater and these leaves of an ID storage."""
    try:
        return join_parts(files, leaves)
    except UnicodeDecodeError:
        # Its text has a byte of the file.
        raise ToolError("the tools made no NAND image: keys.txt is not a text") from None
    except TOOL_ERRORS as error:
        raise ToolError(f"the tools made no NAND image: {error}") from None


def join_parts(files, leaves):
    updater, keys = files.updater.read_bytes(), read_keys(files.keys.read_text())
    ipl = read_ipl(updater, keys)
    _, sections = pbp.parse(updater)
    _, archive = sections[pbp.SECTIONS.index("DATA.PSAR")]
    flash0 = {name.removeprefix(FLASH0): content
              for name, content in psar.read_archive(archive, keys) if name.startswith(FLASH0)}
    image = nand_image.make_image(ipl, flash0, leaves)
    nand_image.compare(image, ipl, flash0, leaves)
    return image
