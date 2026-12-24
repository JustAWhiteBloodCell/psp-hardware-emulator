"""Make and read a FAT12 volume. See docs/formats/nand-image.md#fat-parameters."""
import re
import struct

SECTOR = 512
CLUSTER_SECTORS = 32
CLUSTER = CLUSTER_SECTORS * SECTOR
RESERVED = 32
FAT_SECTORS = 32
ROOT_ENTRIES = 512
ROOT_START = RESERVED + 2 * FAT_SECTORS
DATA_START = ROOT_START + ROOT_ENTRIES * 32 // SECTOR
MOST_CLUSTERS = 4084
MEDIA = 0xF8
BOOT = struct.Struct("<3s8sHBHBHHBHHHII3BI11s8s")
ENTRY = struct.Struct("<11sB8x4xHHI")
LONG = struct.Struct("<B10sBBB12sH4s")
DATE = 1 << 5 | 1  # 1980-01-01, so that equal files give equal images.
FOLDER, ARCHIVE, LONG_NAME = 0x10, 0x20, 0x0F
LAST_CLUSTER = 0xFFF
FIRST_END_MARK = 0xFF8
LAST_PART = 0x40
PART = 13
PART_NAME = re.compile(r"[A-Za-z0-9_-][A-Za-z0-9_.-]{0,254}")
SHORT_NAME = re.compile(r"([A-Z0-9_-]{1,8})(?:\.([A-Z0-9_-]{1,3}))?")


class FatError(Exception):
    pass


class Clusters:
    """The data area. Each file has clusters in sequence."""

    def __init__(self, count):
        self.count = count
        self.fat = [0xF00 | MEDIA, LAST_CLUSTER]
        self.data = bytearray(count * CLUSTER)

    def allocate(self, size):
        """Give the first cluster, or 0 if there is no data."""
        if not size:
            return 0
        first = len(self.fat)
        end = first + -(-size // CLUSTER)
        if end - 2 > self.count:
            raise FatError("the volume is full")
        self.fat += [*range(first + 1, end), LAST_CLUSTER]
        return first

    def put(self, first, content):
        at = (first - 2) * CLUSTER
        self.data[at:at + len(content)] = content

    def packed_fat(self):
        entries = self.fat + [0] * (len(self.fat) % 2)
        pairs = (low | high << 12 for low, high in zip(entries[::2], entries[1::2]))
        return b"".join(pair.to_bytes(3, "little") for pair in pairs)


def make_tree(files):
    """Change the paths into dictionaries in dictionaries."""
    tree = {}
    for path, content in files.items():
        *folders, name = path.split("/")
        if not all(PART_NAME.fullmatch(part) for part in (*folders, name)):
            raise FatError(f"the name {path!r} is not safe")
        folder = tree
        for part in folders:
            folder = folder.setdefault(part, {})
            if not isinstance(folder, dict):
                raise FatError(f"{part} is a file and a folder")
        if name in folder:
            raise FatError(f"{name} is a file and a folder")
        folder[name] = content
    return tree


def checksum(short):
    value = 0
    for byte in short:
        value = ((value & 1) << 7 | value >> 1) + byte & 0xFF
    return value


def short_names(names):
    """Give the name of 11 bytes for each name. A name that does not fit gets a number."""
    if len({name.upper() for name in names}) != len(names):
        raise FatError("two names in a folder are different only in upper and lower case")
    found = {}
    for name in names:
        match = SHORT_NAME.fullmatch(name.upper())
        if match:
            found[name] = pad(match[1], match[2] or "")
    used = set(found.values())
    for name in names:
        if name not in found:
            found[name] = numbered_name(name.upper(), used)
            used.add(found[name])
    return found


def pad(base, extension):
    return f"{base:8}{extension:3}".encode("ascii")


def numbered_name(name, used):
    base, _, extension = name.rpartition(".") if "." in name else (name, "", "")
    base = base.replace(".", "")
    for number in range(1, 1_000_000):
        tail = f"~{number}"
        short = pad(base[:min(6, 8 - len(tail))] + tail, extension[:3])
        if short not in used:
            return short
    raise FatError(f"there is no short name for {name}")


def long_entries(name, short):
    """Give the entries of a long name. The last part is first."""
    text = name.encode("utf-16-le")
    if len(name) % PART:
        text += b"\0\0"
        text += b"\xff" * (-len(text) % (2 * PART))
    parts = [text[at:at + 2 * PART] for at in range(0, len(text), 2 * PART)]
    entries = []
    for number, part in enumerate(parts, 1):
        mark = LAST_PART if number == len(parts) else 0
        entries.append(LONG.pack(number | mark, part[:10], LONG_NAME, 0, checksum(short),
                                 part[10:22], 0, part[22:]))
    return b"".join(reversed(entries))


def name_entries(name, short, attributes, cluster, size):
    entry = ENTRY.pack(short, attributes, DATE, cluster, size)
    if short == pad(*name.partition(".")[::2]):
        return entry
    return long_entries(name, short) + entry


def folder_size(names, short):
    return 32 * sum(len(name_entries(name, short[name], 0, 0, 0)) // 32 for name in names)


def folder_entries(folder, own, clusters):
    """Write all that is in a folder. Give the entries of the folder."""
    names = sorted(folder)
    short = short_names(names)
    entries = b""
    for name in names:
        content = folder[name]
        if isinstance(content, dict):
            cluster = write_folder(content, own, clusters)
            entries += name_entries(name, short[name], FOLDER, cluster, 0)
        else:
            cluster = clusters.allocate(len(content))
            if content:
                clusters.put(cluster, content)
            entries += name_entries(name, short[name], ARCHIVE, cluster, len(content))
    return entries


def write_folder(folder, parent, clusters):
    names = sorted(folder)
    own = clusters.allocate(64 + folder_size(names, short_names(names)))
    dots = (ENTRY.pack(b".".ljust(11), FOLDER, DATE, own, 0)
            + ENTRY.pack(b"..".ljust(11), FOLDER, DATE, parent, 0))
    clusters.put(own, dots + folder_entries(folder, own, clusters))
    return own


def boot_sector(sectors, hidden):
    small, large = (sectors, 0) if sectors < 0x10000 else (0, sectors)
    head = BOOT.pack(b"\xeb\x3c\x90", b"FATFMT-0", SECTOR, CLUSTER_SECTORS, RESERVED, 2,
                     ROOT_ENTRIES, small, MEDIA, FAT_SECTORS, 32, 64, hidden, large,
                     0, 0, 0x29, 0, b"NO NAME    ", b"FAT12   ")
    return head.ljust(SECTOR - 2, b"\0") + b"\x55\xaa"


def make_volume(files, sectors, hidden=0):
    """Give the volume. The key of each file is its path, for example kd/a.prx."""
    count = (sectors - DATA_START) // CLUSTER_SECTORS
    if not 0 < count <= MOST_CLUSTERS:
        raise FatError(f"{sectors} sectors do not give a FAT12 volume")
    clusters = Clusters(count)
    root = folder_entries(make_tree(files), 0, clusters)
    if len(root) > ROOT_ENTRIES * 32:
        raise FatError("the root folder is full")
    volume = bytearray(sectors * SECTOR)
    volume[:SECTOR] = boot_sector(sectors, hidden)
    fat = clusters.packed_fat()
    for start, content in ((RESERVED, fat), (RESERVED + FAT_SECTORS, fat),
                           (ROOT_START, root), (DATA_START, clusters.data)):
        volume[start * SECTOR:start * SECTOR + len(content)] = content
    return bytes(volume)
