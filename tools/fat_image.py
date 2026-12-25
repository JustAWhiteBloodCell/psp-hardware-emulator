"""Make a FAT12 volume for the NAND. See docs/formats/nand-image.md#fat-parameters."""
import io
import re

from fat_names import FatError, make_tree
from fat_volume import SECTOR, Layout, write_volume

MOST_CLUSTERS = 4084
NAME = re.compile(r"[A-Za-z0-9_-][A-Za-z0-9_.-]{0,254}")


def make_volume(files, sectors, hidden=0):
    """Give the volume. The key of each file is its path, for example kd/a.prx."""
    layout = Layout(bits=12, sectors=sectors, cluster_sectors=32, reserved=32, fat_sectors=32,
                    root_entries=512, hidden=hidden, maker=b"FATFMT-0")
    if not 0 < layout.clusters <= MOST_CLUSTERS:
        raise FatError(f"{sectors} sectors do not give a FAT12 volume")
    out = io.BytesIO(bytes(sectors * SECTOR))
    write_volume(layout, make_tree(files, NAME.fullmatch), out)
    return out.getvalue()
