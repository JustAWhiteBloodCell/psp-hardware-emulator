"""Read the files of a FAT12 volume. It uses only the values in the volume."""
import struct

from fat_image import (ENTRY, FIRST_END_MARK, FOLDER, LAST_PART, LONG, LONG_NAME, FatError,
                       checksum)

FIELDS = struct.Struct("<HBHBHHBH")
VOLUME_LABEL = 0x08
DELETED = 0xE5


class Volume:
    def __init__(self, data):
        if len(data) < 512 or data[510:512] != b"\x55\xaa":
            raise FatError("the volume has no boot sector")
        sector, cluster, reserved, fats, entries, _, _, fat = FIELDS.unpack_from(data, 11)
        self.data = memoryview(data)
        self.fat = reserved * sector
        self.root = self.fat + fats * fat * sector
        self.first = self.root + entries * 32
        self.cluster = cluster * sector

    def next_cluster(self, number):
        pair, = struct.unpack_from("<H", self.data, self.fat + number * 3 // 2)
        return pair >> 4 if number % 2 else pair & 0xFFF

    def chain(self, number):
        content, seen = [], set()
        while number < FIRST_END_MARK:
            at = self.first + (number - 2) * self.cluster
            if number < 2 or number in seen or at + self.cluster > len(self.data):
                raise FatError(f"a chain has an incorrect cluster {number}")
            seen.add(number)
            content.append(self.data[at:at + self.cluster])
            number = self.next_cluster(number)
        return b"".join(content)

    def file(self, cluster, size):
        content = self.chain(cluster) if size else b""
        if len(content) < size:
            raise FatError("a chain is too short for its file")
        return content[:size]


def list_folder(entries):
    """Give the name, attributes, first cluster and size of each entry."""
    parts = []
    for at in range(0, len(entries), 32):
        entry = bytes(entries[at:at + 32])
        if not entry[0]:
            return
        if entry[0] == DELETED:
            parts = []
        elif entry[11] == LONG_NAME:
            parts.append(LONG.unpack(entry))
        else:
            short, attributes, _, cluster, size = ENTRY.unpack(entry)
            if not attributes & VOLUME_LABEL and entry[0] != ord("."):
                yield full_name(short, parts), attributes, cluster, size
            parts = []


def full_name(short, parts):
    if not parts:
        base, extension = short[:8].decode().rstrip(), short[8:].decode().rstrip()
        return f"{base}.{extension}" if extension else base
    numbers = [part[0] for part in parts]
    expected = [len(parts) | LAST_PART, *range(len(parts) - 1, 0, -1)]
    if numbers != expected or any(part[4] != checksum(short) for part in parts):
        raise FatError(f"the long name of {short!r} is incorrect")
    text = b"".join(part[1] + part[5] + part[7] for part in reversed(parts))
    return text.decode("utf-16-le").split("\0")[0]


def read_folder(volume, entries, prefix):
    files = {}
    for name, attributes, cluster, size in list_folder(entries):
        if attributes & FOLDER:
            files |= read_folder(volume, volume.chain(cluster), f"{prefix}{name}/")
        else:
            files[prefix + name] = volume.file(cluster, size)
    return files


def read_volume(data):
    volume = Volume(data)
    return read_folder(volume, volume.data[volume.root:volume.first], "")
