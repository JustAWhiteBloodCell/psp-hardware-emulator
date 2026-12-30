#!/usr/bin/env python3
"""Tell which names firmware/keys.txt has. It shows no value. See firmware/README.md#keys."""
import argparse
import sys
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from decrypt_psp import KEY_LINE, ModuleError, key_size, open_firmware

ALL_SLOTS = frozenset(f"kirk7-{slot:02x}" for slot in range(0x80))


def with_slots(*tables):
    """A table needs the KIRK key with the number at the end of its name."""
    return frozenset(tables) | {f"kirk7-{table[-2:]}" for table in tables}


# We read the files of each version, and these are the names that the tools used.
UPDATER = frozenset({"kirk1", "kirk7-55"}) | with_slots("module-0e000000-51")
FILES_1_50 = with_slots("module-00000000-42", "module-02000000-45", "module-03000000-46",
                        "module-0b000000-4e")
FILES_2_00 = with_slots("module-4467415d-59", "module-207bbf2f-5a", "module-3ace4dce-5b")
# The firmware brings the tables of its modules. The setup reads only their list.
FILES_2_71 = with_slots("module-16d59e03-62")
# The updater program has this table, and one block of its IPL has an ECDSA signature.
FILES_5_50 = with_slots("module-0b000000-4e") | {"kirk1-ecdsa", "psar-names-550"}
# The updater program has this table and ECDSA signatures. The firmware brings the other tables.
FILES_6_61 = with_slots("module-0b000000-4e") | {"kirk1-ecdsa", "kirk17-curve", "psar-names-661"}
CONSOLE = frozenset({"module-console-1", "module-console-2"})


@dataclass(frozen=True)
class Use:
    title: str
    names: frozenset
    is_firmware: bool = False


USES = (
    Use("firmware 1.50 to 1.52", UPDATER | FILES_1_50, True),
    Use("firmware 2.00 to 2.50", UPDATER | FILES_2_00 | CONSOLE, True),
    Use("firmware 2.71", UPDATER | FILES_2_71 | CONSOLE | ALL_SLOTS, True),
    Use("firmware 3.52", UPDATER | CONSOLE | ALL_SLOTS, True),
    Use("firmware 5.50", UPDATER | FILES_5_50 | CONSOLE | ALL_SLOTS, True),
    Use("firmware 6.61",
        UPDATER | FILES_6_61 | CONSOLE | ALL_SLOTS, True),
    Use("programs with an ECDSA signature", frozenset({"kirk1-ecdsa"})),
    Use("all key numbers of KIRK commands 4 and 7", ALL_SLOTS),
    Use("the certificate of one console", frozenset({"kirk18"})),
)
EFFECTS = (
    ("kirk1-ecdsa", "The emulator stops at a program with such a signature"),
    ("kirk17-curve", "The emulator stops when 6.61 examines a module"),
    ("kirk18", "The emulator refuses the certificate. The menu does not need it"),
    ("kirk1", "No tool can decrypt a file, and the emulator does not start"),
    ("kirk7-51", "No tool can read the archive of the updater"),
    ("kirk7-55", "No tool can read the archive of the updater"),
    ("module-0e000000", "No tool can read the archive of the updater"),
    ("module-0b000000", "No tool can get the IPL from the updater"),
    ("kirk7-4e", "No tool can get the IPL from the updater"),
    ("kirk7-", "The emulator stops when a program uses this key number"),
    ("module-console-", "No tool can make the NAND image of this version"),
    ("module-", "No tool can decrypt the modules with this tag"),
    ("psar-names-", "No tool can give the files of the archive their names"),
)


def is_known_form(name):
    return bool(KEY_LINE.fullmatch(f"{name} = {'00' * key_size(name)}"))


def effect(name):
    return next(text for start, text in EFFECTS if name.startswith(start))


def show(use, keys):
    absent = sorted(use.names - keys)
    print(f"{'not complete' if absent else 'complete':<14}{use.title}")
    for name in absent:
        print(f"    absent: {name}. {effect(name)}")


def main(argv):
    argparse.ArgumentParser(description=__doc__).parse_args(argv)
    try:
        keys = open_firmware().keys()
    except (ModuleError, OSError, UnicodeDecodeError) as error:
        print(f"check_keys: {error}", file=sys.stderr)
        return 1
    for use in USES:
        show(use, keys)
    others = len(keys - frozenset().union(*(use.names for use in USES)))
    if others:
        print(f"{others} {'name has' if others == 1 else 'names have'} no use in this list")
    return 0 if any(use.is_firmware and use.names <= keys for use in USES) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
