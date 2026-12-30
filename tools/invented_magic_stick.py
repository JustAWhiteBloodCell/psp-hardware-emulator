#!/usr/bin/env python3
"""Make the image of a magic Memory Stick with an invented loader. No console starts it.

See docs/magic-memory-stick.md#test-in-the-emulator.
"""
import hashlib
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ipl_blocks
import magic_stick
from fat_volume import SECTOR, Layout, write_volume
from stick_image import boot_record

# The smallest number of clusters of a FAT32 volume is 65,525.
CLUSTERS, RESERVED = 66_000, 32
FAT_SECTORS = -(-(CLUSTERS + 2) * 4 // SECTOR)
FILES = {"TM": {"config.txt": b'L = "NAND";\n'}, "an invented file.bin": bytes(range(256)) * 40}
LOAD = 0x84000000
NOTHING = 0
# With these empty instructions, the program needs three blocks.
MARK_CODE = [NOTHING] * 2000 + [
    0x3C08A400,  # lui t0, 0xA400
    0x24091234,  # addiu t1, zero, 0x1234
    0xAD091000,  # sw t1, 0x1000(t0)
    0x1000FFFF, NOTHING,  # Wait here
]


def make_loader():
    return ipl_blocks.make_blocks(struct.pack(f"<{len(MARK_CODE)}I", *MARK_CODE), LOAD, LOAD)


def make_stick(path, first):
    """Make a FAT32 volume that starts at the sector `first`."""
    form = Layout(bits=32, sectors=RESERVED + 2 * FAT_SECTORS + CLUSTERS, cluster_sectors=1,
                  reserved=RESERVED, fat_sectors=FAT_SECTORS, root_entries=0, hidden=first,
                  maker=b"INVENTED")
    with path.open("xb") as file:
        file.truncate((form.hidden + form.sectors) * SECTOR)
        file.write(boot_record(form))
        file.seek(form.hidden * SECTOR)
        write_volume(form, FILES, file)


def volume_hash(path, first):
    with path.open("rb") as file:
        file.seek(first * SECTOR)
        return hashlib.file_digest(file, "sha256").digest()


def make_magic_stick(folder, first):
    """Use the script as a person does, and make sure that the volume stays equal."""
    folder.mkdir(parents=True, exist_ok=True)
    image, loader, saved = (folder / name for name in ("stick.img", "loader.bin", "saved.bin"))
    make_stick(image, first)
    loader.write_bytes(make_loader())
    before = volume_hash(image, first)
    code = magic_stick.main(["add", str(image), str(loader), str(saved)], ask=lambda _: image.name)
    if code or volume_hash(image, first) != before:
        raise SystemExit("invented_magic_stick: the script failed, or it changed the files")


if __name__ == "__main__":
    make_magic_stick(Path(sys.argv[1]), int(sys.argv[2]))
