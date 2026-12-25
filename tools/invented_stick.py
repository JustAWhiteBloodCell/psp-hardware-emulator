"""Make the image of a Memory Stick with one invented title and no program."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import param_sfo
import pbp
import stick_image

PACKAGE = "PSP/GAME/INVENTED/EBOOT.PBP"
VERSION = 0x10000


def parameters(title):
    return param_sfo.make({
        "BOOTABLE": 1, "CATEGORY": "MG", "DISC_ID": "TEST00001", "DISC_VERSION": "1.00",
        "PARENTAL_LEVEL": 1, "PSP_SYSTEM_VER": "1.00", "REGION": 0x8000, "TITLE": title})


def make_image(folder, out, title):
    """The new folder gets the files of the stick."""
    package = folder / PACKAGE
    package.parent.mkdir(parents=True)
    empty = [b""] * (len(pbp.SECTIONS) - 1)
    package.write_bytes(pbp.pack(VERSION, [parameters(title), *empty]))
    stick_image.make_image(folder, out)
