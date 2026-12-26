"""Print the path and the contents of each file on a stick, with the reader of tools/."""
import mmap
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools"))
import stick_changes
from stick_changes import CHANGE, HASH_SIZE, HEADER, SECTOR

image, changes = map(Path, sys.argv[1:])
with image.open("rb") as file:
    # A large image does not go into memory, and the file does not change.
    stick = mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_COPY)
for at, data in CHANGE.iter_unpack(changes.read_bytes()[HEADER.size:-HASH_SIZE]):
    stick[at * SECTOR:(at + 1) * SECTOR] = data
for path, contents in stick_changes.read_files(stick).items():
    print(path, bytes(contents).hex(), sep="\t")
