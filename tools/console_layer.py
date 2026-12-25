"""Put the layer of our console on modules. See docs/formats/psp-module.md#layer-of-the-console."""
import re

from decrypt_psp import MODULE_HEADER, ModuleError, need
from psp_crypto import aes_cbc, xor

# Invented, and equal to the key of the emulator. See docs/hardware/kirk.md#key-of-the-console
CONSOLE_KEY = b"INVENTED CONSOLE"
FIRST_MAJOR_VERSION = 2
VERSION_FILE = "vsh/etc/version.txt"
LAYER = slice(0x80, MODULE_HEADER)
LAYER_SIZE = MODULE_HEADER - 0x80
LAST_PART = slice(0x110, MODULE_HEADER)
FIRST_PART = slice(0x80, 0x110)


def has_layer(files):
    """The updater supplies the version file, so each complete flash0 has it."""
    if VERSION_FILE not in files:
        return False
    match = re.match(rb"release:(\d+)\.\d+:", files[VERSION_FILE])
    if not match:
        raise ModuleError(f"{VERSION_FILE} does not start with a version")
    return int(match[1]) >= FIRST_MAJOR_VERSION


def add_layer(module, keys):
    first, second = (need(keys, f"module-console-{number}") * (LAYER_SIZE // 16)
                     for number in (1, 2))
    plain = module[LAST_PART] + module[FIRST_PART]
    hidden = xor(aes_cbc(CONSOLE_KEY, xor(plain, second), encrypt=True), first)
    return module[:LAYER.start] + hidden + module[LAYER.stop:]


def add_to_files(files, read_keys):
    """Return the files as a console keeps them. The keys are necessary only for the layer."""
    if not has_layer(files):
        return files
    keys = read_keys()
    changed = dict(files)
    for name, content in files.items():
        if content[:4] != b"~PSP":
            continue
        if len(content) < MODULE_HEADER:
            raise ModuleError(f"{name} is too short for a module")
        changed[name] = add_layer(content, keys)
    return changed
