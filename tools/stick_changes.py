"""Read a Memory Stick image with its changes. See docs/formats/stick-image.md#changes."""
import hashlib
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fat_read
from fat_names import FatError

SECTOR = 512
MAGIC, VERSION, HASH_SIZE = b"PSPMSCHG", 1, 20
HEADER = struct.Struct("<8sII20sI")
CHANGE = struct.Struct(f"<I{SECTOR}s")
FIRST_PARTITION = 446 + 8


class ChangesError(Exception):
    pass


def apply(image, changes):
    """Give the contents of the stick after the run."""
    if hashlib.sha1(changes[:-HASH_SIZE]).digest() != changes[-HASH_SIZE:]:
        raise ChangesError("the file with the changes is damaged")
    if len(changes) < HEADER.size + HASH_SIZE:
        raise ChangesError("the file with the changes is too short")
    magic, version, sectors, old_hash, count = HEADER.unpack_from(changes)
    body = changes[HEADER.size:-HASH_SIZE]
    if (magic, version, len(body)) != (MAGIC, VERSION, count * CHANGE.size):
        raise ChangesError("the file has a different format")
    new = dict(CHANGE.iter_unpack(body))
    if sectors * SECTOR != len(image) or any(at >= sectors for at in new):
        raise ChangesError("the changes are for an image with a different size")
    old = [image[at * SECTOR:(at + 1) * SECTOR] for at in (0, *new)]
    if hashlib.sha1(b"".join(old)).digest() != old_hash:
        raise ChangesError("the changes are for a different image")
    result = bytearray(image)
    for at, data in new.items():
        result[at * SECTOR:(at + 1) * SECTOR] = data
    return bytes(result)


def read_files(data):
    """Give the contents of each file, with its path, of the first partition."""
    if len(data) < SECTOR:
        raise ChangesError("the stick has no partition")
    start, = struct.unpack_from("<I", data, FIRST_PARTITION)
    try:
        return fat_read.read_volume(memoryview(data)[start * SECTOR:])
    except (FatError, struct.error, UnicodeDecodeError) as error:
        raise ChangesError(f"cannot read the files of the stick: {error}") from None
