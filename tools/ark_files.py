"""Find the files of an ARK-4 release for a console with 6.61.

See docs/hardware/cfw-start.md#trial-with-the-files-of-661.
"""
from dataclasses import dataclass
from pathlib import Path

from setup_events import SetupError

VERSION = "6.61"
IN_RELEASE = "PC/MagicMemoryCreator/TM/DCARK"
# These names are for the PSP-1000.
IPL = "cipl_01g.bin"
MODULES = tuple(f"kd/ark_{name}.prx" for name in (
    "systemctrl", "vshctrl", "inferno", "stargate", "popcorn", "pspcompat"))
SAVE_DATA = "ARK_01234"
IN_SAVE_DATA = f"{SAVE_DATA}/FLASH0.ARK"


@dataclass(frozen=True)
class ArkFiles:
    ipl: Path
    modules: tuple
    save_data: Path


def find(release):
    """Accept the folder of the release, and also its inner folder with the files."""
    inner = release / IN_RELEASE
    folder = inner if inner.is_dir() else release
    absent = [name for name in (IPL, *MODULES, IN_SAVE_DATA) if not (folder / name).is_file()]
    if absent:
        raise SetupError(f"{release} is not the folder of a complete ARK-4 release. "
                         f"These files are absent in {folder}:\n  " + "\n  ".join(absent) +
                         "\nGive the correct folder after --ark, and use the same command again", "ark-files",
                         absent=absent)
    return ArkFiles(folder / IPL, tuple(folder / name for name in MODULES), folder / SAVE_DATA)
