"""Put the layer of our console on modules. See docs/formats/psp-module.md#layer-of-the-console."""
import re
import struct
import zlib
from pathlib import Path

from decrypt_psp import MODULE_HEADER, ModuleError, decrypt_module, need
from psp_crypto import aes_cbc, xor

# Invented, and equal to the key of the emulator. See docs/hardware/kirk.md#key-of-the-console
CONSOLE_KEY = b"INVENTED CONSOLE"
FIRST_MAJOR_VERSION = 2
VERSION_FILE = "vsh/etc/version.txt"
LIST_FILE = re.compile(r"kd/psp((btcnf\w*|cnf_tbl)\.txt|btcnf\w*\.bin)")
# The marks before a path in the lists. "$" means that the module has the layer.
LIST_LINE = re.compile(rb"[@!#]*([$%]*)/(\S+)")
GZIP = b"\x1f\x8b"
BINARY_LIST = 0x0F803001
BINARY_ENTRY = struct.Struct("<I4xI20x")
BINARY_MARK = 1 << 31
LAYER = slice(0x80, MODULE_HEADER)
# For these versions, a page has the paths, so the key of the list is not necessary.
PAGES = {(6, 61): Path(__file__).resolve().parent.parent / "docs/formats/layer-6.61.md"}
PATHS = re.compile(r"^```text\n(.*?)^```$", re.MULTILINE | re.DOTALL)
LAYER_SIZE = MODULE_HEADER - 0x80
LAST_PART = slice(0x110, MODULE_HEADER)
FIRST_PART = slice(0x80, 0x110)


def version(files):
    """The updater supplies the version file, so each complete flash0 has it. If not, give 0."""
    if VERSION_FILE not in files:
        return 0, 0
    match = re.match(rb"release:(\d+)\.(\d+):", files[VERSION_FILE])
    if not match:
        raise ModuleError(f"{VERSION_FILE} does not start with a version")
    return int(match[1]), int(match[2])


def major_version(files):
    return version(files)[0]


def has_layer(files):
    return major_version(files) >= FIRST_MAJOR_VERSION


def read_list(content, keys):
    text = decrypt_module(content, keys)
    return zlib.decompress(text, 16 + zlib.MAX_WBITS) if text[:2] == GZIP else text


def marked_paths(name, content):
    if name.endswith(".bin"):
        return marked_in_binary(content)
    lines = map(LIST_LINE.match, content.splitlines())
    return [match[2] for match in lines if match and b"$" in match[1]]


def marked_in_binary(content):
    """See docs/formats/psp-module.md#binary-list."""
    try:
        magic, first, count, names = struct.unpack_from("<I28x2I8xI", content)
        entries = [BINARY_ENTRY.unpack_from(content, first + number * BINARY_ENTRY.size)
                   for number in range(count)]
        paths = [content[names + at:content.index(b"\0", names + at)]
                 for at, flags in entries if flags & BINARY_MARK]
    except (struct.error, ValueError) as error:
        raise ModuleError(f"the binary list is damaged: {error}") from None
    if magic != BINARY_LIST:
        raise ModuleError("the binary list has an unknown first word")
    return [path.lstrip(b"/") for path in paths]


def names_from_page(files, page):
    names = set(PATHS.search(page.read_text())[1].split())
    if absent := names - files.keys():
        raise ModuleError(f"these files of flash0 are absent: {', '.join(sorted(absent))}")
    return names


def names_from_lists(files, keys):
    """The lists have the layer, and also the modules that they mark with "$"."""
    lists = {name: content for name, content in files.items() if LIST_FILE.fullmatch(name)}
    if not lists:
        raise ModuleError("there is no list kd/pspbtcnf, so the modules with a layer are unknown")
    marked = {path.decode() for name, content in lists.items()
              for path in marked_paths(name, read_list(content, keys))}
    return lists.keys() | marked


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
    page = PAGES.get(version(files))
    names = names_from_page(files, page) if page else names_from_lists(files, keys) & files.keys()
    for name in names:
        if files[name][:4] != b"~PSP" or len(files[name]) < MODULE_HEADER:
            raise ModuleError(f"{name} is not a module")
    return {**files, **{name: add_layer(files[name], keys) for name in names}}
