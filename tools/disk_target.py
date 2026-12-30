"""Find a disk or an image, and refuse a disk that the system uses.

See docs/magic-memory-stick.md#what-the-script-refuses.
"""
import contextlib
import json
import os
import stat
import subprocess
from pathlib import Path
from typing import NamedTuple

SECTOR = 512
COLUMNS = "KNAME,MAJ:MIN,TYPE,SIZE,RM,RO,TRAN,MODEL,LOG-SEC,FSTYPE,MOUNTPOINTS"
# The desktop and the usual commands mount a stick below these folders.
USER_PLACES = ("/media/", "/run/media/", "/mnt")
# The name that Linux gives to a stick in a reader with its own bus.
STICK_READER = "mspblk"


class TargetError(Exception):
    pass


class Target(NamedTuple):
    path: Path
    name: str
    model: str
    size: int
    device: str | None  # The number of a disk. An image has none.

    @property
    def sectors(self):
        return self.size // SECTOR


def disk_facts(path):
    command = ["lsblk", "--json", "--bytes", "--output", COLUMNS, "--", str(path)]
    try:
        result = subprocess.run(command, capture_output=True, text=True, check=True)
        return json.loads(result.stdout)["blockdevices"][0]
    except (OSError, subprocess.CalledProcessError, ValueError, LookupError) as error:
        raise TargetError(f"lsblk cannot read {path}, so the script cannot examine it: {error}") from None


def find_target(path, facts_of=disk_facts):
    """Give the target and, for a disk, its facts."""
    path = Path(path).resolve(strict=True)
    state = path.stat()
    if stat.S_ISREG(state.st_mode):
        return image_target(path, state.st_size), None
    if not stat.S_ISBLK(state.st_mode):
        raise TargetError(f"{path} is not a disk or an image. Give the disk, and not its folder")
    facts = facts_of(path)
    return disk_target(path, facts), facts


def image_target(path, size):
    if not size or size % SECTOR:
        raise TargetError(f"{path} has {size} bytes, and an image has full sectors")
    return Target(path, path.name, "image file", size, None)


def disk_target(path, facts):
    if facts["type"] != "disk":
        raise TargetError(f"{facts['kname']} is not a full disk, but: {facts['type']}. "
                          "For a partition such as sdb1, give the disk sdb")
    if int(facts["log-sec"]) != SECTOR:
        raise TargetError(f"{facts['kname']} does not have sectors of {SECTOR} bytes")
    model = (facts["model"] or "").strip() or "model unknown"
    return Target(path, facts["kname"], model, int(facts["size"]), facts["maj:min"])


def examine_disk(facts, accepts_fixed=False):
    """Refuse each disk that is possibly not a stick, or that a program uses."""
    name = facts["kname"]
    if facts["ro"]:
        raise TargetError(f"{name} has write protection")
    examine_reader(facts, accepts_fixed)
    for part in (facts, *facts.get("children", ())):
        examine_use(name, part, is_disk=part is facts)


def examine_reader(facts, accepts_fixed):
    name = facts["kname"]
    if facts["rm"]:
        return
    if facts["tran"] != "usb" and not name.startswith(STICK_READER):
        raise TargetError(f"{name} is not a removable disk")
    if not accepts_fixed:
        raise TargetError(f"{name} does not tell that it is removable. A USB hard disk does the same. "
                          "If you are sure that this is your stick, add --fixed-reader")


def examine_use(name, part, is_disk):
    places = [place for place in part["mountpoints"] if place]
    for place in places:
        if not place.startswith(USER_PLACES):
            raise TargetError(f"the system uses {part['kname']} as {place}, so {name} is not a stick")
    if places:
        raise TargetError(f"{part['kname']} is mounted at {places[0]}. Unmount it first")
    has_other_use = part["type"] != ("disk" if is_disk else "part") or (
        not is_disk and part.get("children"))
    if has_other_use or part["fstype"] not in (None, "vfat"):
        raise TargetError(f"{part['kname']} has data that no Memory Stick has: "
                          f"{part['fstype'] or part['type']}")


@contextlib.contextmanager
def open_target(target, writes=False):
    """For a write, the kernel refuses a disk that is mounted, and nobody can mount it until the end."""
    flags = os.O_RDWR if writes else os.O_RDONLY
    if writes and target.device:
        flags |= os.O_EXCL
    descriptor = os.open(target.path, flags | os.O_CLOEXEC)
    try:
        examine_opened(target, os.fstat(descriptor))
        yield descriptor
    finally:
        os.close(descriptor)


def examine_opened(target, state):
    """A different disk can get the same name after the first check."""
    if target.device:
        is_same = f"{os.major(state.st_rdev)}:{os.minor(state.st_rdev)}" == target.device
    else:
        is_same = stat.S_ISREG(state.st_mode) and state.st_size == target.size
    if not is_same:
        raise TargetError(f"{target.name} changed during the check")
