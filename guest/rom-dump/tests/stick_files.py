"""A stick with the form of a real one: FAT32, with its partition at sector 63."""
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools"))
from fat_volume import SECTOR, Layout, write_volume
from stick_image import boot_record

FIRST, RESERVED = 63, 32
CONFIG = b'L = "/TM/DC8/ipl.bin";\r\nR = "/TM/ROMDUMP/ipl.bin";\r\n'
# A volume with fewer clusters is not a correct FAT32 one, but the program does not examine this.
FEW_CLUSTERS, CORRECT_CLUSTERS = 700, 66_000


def layout(clusters, cluster_sectors):
    fat_sectors = -(-(clusters + 2) * 4 // SECTOR)
    return Layout(bits=32, sectors=RESERVED + 2 * fat_sectors + clusters * cluster_sectors,
                  cluster_sectors=cluster_sectors, reserved=RESERVED, fat_sectors=fat_sectors,
                  root_entries=0, hidden=FIRST, maker=b"INVENTED")


def tree(program, dump):
    """The names in the folder need more than one sector, because each long name has 4 entries."""
    others = {f"an other file with a long name {number}": b"x" for number in range(20)}
    ours = {"ipl.bin": program} | ({} if dump is None else {"dump.bin": dump})
    return others | {"TM": {"config.txt": CONFIG, "DC8": {"ipl.bin": b"other"},
                            "ROMDUMP": others | ours}}


def make_stick(path, program, dump, clusters=FEW_CLUSTERS, cluster_sectors=1):
    form = layout(clusters, cluster_sectors)
    with path.open("wb") as file:
        file.truncate((form.hidden + form.sectors) * SECTOR)
        file.write(boot_record(form))
        file.seek(form.hidden * SECTOR)
        write_volume(form, tree(program, dump), file)
    return form


def divide_file(path, form, first, second):
    """Exchange two clusters of a file, with their data. The first cluster must stay."""
    data = bytearray(path.read_bytes())
    fat = (form.hidden + form.reserved) * SECTOR
    entries = list(struct.unpack_from(f"<{form.clusters + 2}I", data, fat))
    exchange = {first: second, second: first}
    entries = [exchange.get(entry, entry) for entry in entries]
    entries[first], entries[second] = entries[second], entries[first]
    struct.pack_into(f"<{len(entries)}I", data, fat, *entries)
    starts = [(form.hidden + form.data_start + (at - 2) * form.cluster_sectors) * SECTOR
              for at in (first, second)]
    parts = [data[at:at + form.cluster] for at in starts]
    for at, part in zip(starts, reversed(parts)):
        data[at:at + form.cluster] = part
    path.write_bytes(data)
