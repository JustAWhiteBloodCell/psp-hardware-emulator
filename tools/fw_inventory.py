#!/usr/bin/env python3
"""List the firmware files the harness recognises. Reads only; prints no contents.

Exit codes: 0 all recognised, 1 a file is malformed, 2 nothing found.
"""
import hashlib
import os
import struct
import subprocess
import sys
from pathlib import Path

NAND_SIZE = 528 * 32 * 2048  # PSP-1000: 32 MiB plus 16 spare bytes per page


def parse_sfo(b):
    magic, _, keys, data, count = struct.unpack_from("<4s4I", b)
    if magic != b"\0PSF":
        raise ValueError("bad PARAM.SFO")
    out = {}
    for i in range(count):
        key, fmt, size, _, off = struct.unpack_from("<HHIII", b, 20 + 16 * i)
        name = b[keys + key:].split(b"\0", 1)[0].decode("ascii")
        raw = b[data + off:data + off + size]
        if fmt == 0x0204:
            out[name] = raw.rstrip(b"\0").decode("utf-8", "replace")
    return out


def check_updater(b):
    if b[:4] != b"\0PBP" or len(b) < 40:
        raise ValueError("not a PBP package")
    offs = [*struct.unpack_from("<8I", b, 8), len(b)]
    if offs[0] < 40 or offs != sorted(offs):
        raise ValueError("bad section table (truncated file?)")
    if b[offs[7]:offs[7] + 4] != b"PSAR":
        raise ValueError("no PSAR archive, so not a firmware updater")
    version = parse_sfo(b[offs[0]:offs[1]]).get("UPDATER_VER")
    return f"updater for firmware {version!r}" if version else "updater, version not stated"


def sized(size, what):
    def check(b):
        if len(b) != size:
            raise ValueError(f"expected {size} bytes, got {len(b)}")
        return what
    return check


def main(root):
    found = [(p, check_updater) for p in sorted((root / "updaters").glob("*"))
             if p.suffix.lower() == ".pbp"]
    found += [(p, sized(NAND_SIZE, "NAND dump")) for p in sorted((root / "nand").glob("*.bin"))]
    if (root / "bootrom.bin").exists():
        found.append((root / "bootrom.bin", sized(4096, "boot ROM dump")))

    bad = False
    for path, check in found:
        data = path.read_bytes()
        try:
            note = f"OK    {path.relative_to(root)}: {check(data)}"
        except (ValueError, struct.error, UnicodeDecodeError) as e:
            bad, note = True, f"BAD   {path.relative_to(root)}: {e}"
        print(note)
        print(f"      sha256 {hashlib.sha256(data).hexdigest()}")
    for name in ("keys.txt", "bootrom.bin"):
        if not (root / name).exists():
            print(f"SKIP  {name}: not present")
    if not found:
        print(f"Nothing to test in {root}. See firmware/README.md.")
        return 2
    return 1 if bad else 0


def default_root():
    """All worktrees share the firmware folder of the main folder."""
    if env := os.environ.get("PSP_FIRMWARE_DIR"):
        return Path(env)
    here = Path(__file__).resolve().parent
    git = subprocess.run(
        ["git", "-C", here, "rev-parse", "--path-format=absolute", "--git-common-dir"],
        capture_output=True, text=True, check=True)
    return Path(git.stdout.strip()).parent / "firmware"


if __name__ == "__main__":
    sys.exit(main(Path(sys.argv[1]) if len(sys.argv) > 1 else default_root()))
