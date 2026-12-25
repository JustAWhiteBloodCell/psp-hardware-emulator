"""Put the layer of our console on modules. See docs/formats/psp-module.md#layer-of-the-console."""
import re
import zlib

from decrypt_psp import MODULE_HEADER, ModuleError, decrypt_module, need
from psp_crypto import aes_cbc, xor

# Invented, and equal to the key of the emulator. See docs/hardware/kirk.md#key-of-the-console
CONSOLE_KEY = b"INVENTED CONSOLE"
FIRST_MAJOR_VERSION = 2
VERSION_FILE = "vsh/etc/version.txt"
LIST_FILE = re.compile(r"kd/psp(btcnf\w*|cnf_tbl)\.txt")
# The marks before a path in the lists. "$" means that the module has the layer.
LIST_LINE = re.compile(rb"[@!#]*([$%]*)/(\S+)")
GZIP = b"\x1f\x8b"
LAYER = slice(0x80, MODULE_HEADER)
LAYER_SIZE = MODULE_HEADER - 0x80
LAST_PART = slice(0x110, MODULE_HEADER)
FIRST_PART = slice(0x80, 0x110)


def major_version(files):
    """The updater supplies the version file, so each complete flash0 has it. If not, give 0."""
    if VERSION_FILE not in files:
        return 0
    match = re.match(rb"release:(\d+)\.\d+:", files[VERSION_FILE])
    if not match:
        raise ModuleError(f"{VERSION_FILE} does not start with a version")
    return int(match[1])


def has_layer(files):
    return major_version(files) >= FIRST_MAJOR_VERSION


def read_list(content, keys):
    text = decrypt_module(content, keys)
    return zlib.decompress(text, 16 + zlib.MAX_WBITS) if text[:2] == GZIP else text


def names_with_layer(files, keys):
    """The lists have the layer, and also the modules that they mark with "$"."""
    lists = {name: content for name, content in files.items() if LIST_FILE.fullmatch(name)}
    if not lists:
        raise ModuleError("there is no list kd/pspbtcnf.txt, so the modules with a layer are unknown")
    lines = [LIST_LINE.match(line) for content in lists.values()
             for line in read_list(content, keys).splitlines()]
    return lists.keys() | {match[2].decode() for match in lines if match and b"$" in match[1]}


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
    names = names_with_layer(files, keys) & files.keys()
    for name in names:
        if files[name][:4] != b"~PSP" or len(files[name]) < MODULE_HEADER:
            raise ModuleError(f"{name} is not a module")
    return {**files, **{name: add_layer(files[name], keys) for name in names}}
