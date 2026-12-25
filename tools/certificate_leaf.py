"""Make the leaf of the ID storage with the code of the console, and no data of a console.

See docs/formats/nand-image.md#invented-certificate.
"""
import struct

from ipl_image import PAGE

LEAF, BACKUP = 0x100, 0x120
CERTIFICATE = 0x38
CODE = struct.Struct(">2xHHH")
COMPANY = 1
NORTH_AMERICA = 4
# The mainboards TA-079 and TA-081 of the PSP-1000.
MAINBOARD = 1


def make_leaves():
    """Give the leaf and its backup. No console accepts this certificate."""
    leaf = bytearray(PAGE)
    CODE.pack_into(leaf, CERTIFICATE, COMPANY, NORTH_AMERICA, MAINBOARD)
    return dict.fromkeys((LEAF, BACKUP), bytes(leaf))
