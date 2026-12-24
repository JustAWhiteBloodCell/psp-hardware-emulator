"""Make and read a FAT12 volume. See docs/formats/nand-image.md#fat-parameters."""


class FatError(Exception):
    pass


def make_volume(files, sectors, hidden=0):
    return b""


def read_volume(volume):
    return None
