#!/usr/bin/env python3
"""Make a NAND image that contains only an IPL. See docs/formats/nand-image.md."""


class ImageError(Exception):
    pass


def spare_ecc(data):
    return 0


def make_image(ipl):
    return b""


def main(argv):
    return 0
