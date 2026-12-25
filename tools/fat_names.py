"""The names and folder entries of a FAT file system."""
import re
import struct

ENTRY = struct.Struct("<11sB8xH2xHHI")
LONG = struct.Struct("<B10sBBB12sH4s")
DATE = 1 << 5 | 1  # 1980-01-01, so that equal files give equal images.
FOLDER, ARCHIVE, LONG_NAME = 0x10, 0x20, 0x0F
LAST_PART = 0x40
PART = 13
SHORT_NAME = re.compile(r"([A-Z0-9_-]{1,8})(?:\.([A-Z0-9_-]{1,3}))?")


class FatError(Exception):
    pass


def make_tree(files, is_name):
    """Change the paths into dictionaries in dictionaries."""
    tree = {}
    for path, content in files.items():
        *folders, name = path.split("/")
        if not all(is_name(part) for part in (*folders, name)):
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
    base, extension = (re.sub("[^A-Z0-9_-]", "_", re.sub("[ .]", "", part))
                       for part in (base, extension))
    for number in range(1, 1_000_000):
        tail = f"~{number}"
        short = pad(base[:min(6, 8 - len(tail))] + tail, extension[:3])
        if short not in used:
            return short
    raise FatError(f"there is no short name for {name}")


def long_entries(name, short):
    """Give the entries of a long name. The last part is first."""
    text = name.encode("utf-16-le")
    if len(text) % (2 * PART):
        text += b"\0\0"
        text += b"\xff" * (-len(text) % (2 * PART))
    parts = [text[at:at + 2 * PART] for at in range(0, len(text), 2 * PART)]
    entries = []
    for number, part in enumerate(parts, 1):
        mark = LAST_PART if number == len(parts) else 0
        entries.append(LONG.pack(number | mark, part[:10], LONG_NAME, 0, checksum(short),
                                 part[10:22], 0, part[22:]))
    return b"".join(reversed(entries))


def short_entry(short, attributes, cluster, size):
    return ENTRY.pack(short, attributes, cluster >> 16, DATE, cluster & 0xFFFF, size)


def name_entries(name, short, attributes, cluster, size):
    entry = short_entry(short, attributes, cluster, size)
    if SHORT_NAME.fullmatch(name):
        return entry
    return long_entries(name, short) + entry


def folder_size(names, short):
    return sum(len(name_entries(name, short[name], 0, 0, 0)) for name in names)
