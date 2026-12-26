#!/usr/bin/env python3
"""Tests for ppm_png.py."""
import struct
import sys
import unittest
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ppm_png as tool
from ppm_png import Picture

RED, GREEN, BLUE, GRAY = b"\xff\0\0", b"\0\xff\0", b"\0\0\xff", b"\x80\x80\x80"
SQUARE = Picture(2, 2, RED + GREEN + BLUE + GRAY)


def read_png(data):
    """Give the picture of a PNG file without filters, and examine each checksum."""
    assert data[:8] == b"\x89PNG\r\n\x1a\n"
    parts, at = {}, 8
    while at < len(data):
        size, name = struct.unpack_from(">I4s", data, at)
        content = data[at + 8:at + 8 + size]
        assert struct.unpack_from(">I", data, at + 8 + size)[0] == zlib.crc32(name + content)
        parts[name], at = content, at + 12 + size
    width, height, depth, colors = struct.unpack_from(">IIBB", parts[b"IHDR"])
    assert (depth, colors) == (8, 2) and b"IEND" in parts
    lines = zlib.decompress(parts[b"IDAT"])
    line = width * 3 + 1
    assert not any(lines[::line]), "a line has a filter"
    pixels = b"".join(lines[at + 1:at + line] for at in range(0, len(lines), line))
    return Picture(width, height, pixels)


class PictureTest(unittest.TestCase):
    def test_reads_a_ppm_file(self):
        self.assertEqual(tool.read_ppm(b"P6\n2 2\n255\n" + SQUARE.rgb), SQUARE)

    def test_refuses_a_different_or_incomplete_file(self):
        for data in [b"", b"P5\n2 2\n255\n" + bytes(4), b"P6\n2 2\n255\n" + SQUARE.rgb[:-1]]:
            with self.assertRaises(tool.PictureError):
                tool.read_ppm(data)

    def test_a_png_file_has_the_same_pixels(self):
        self.assertEqual(read_png(tool.png(SQUARE)), SQUARE)

    def test_cuts_the_top_left_part(self):
        self.assertEqual(tool.cut(SQUARE, 1, 2), Picture(1, 2, RED + BLUE))
        with self.assertRaises(tool.PictureError):
            tool.cut(SQUARE, 3, 1)

    def test_makes_each_pixel_larger(self):
        expected = (RED * 2 + GREEN * 2) * 2 + (BLUE * 2 + GRAY * 2) * 2
        self.assertEqual(tool.enlarge(SQUARE, 2), Picture(4, 4, expected))

    def test_puts_pictures_in_rows_with_a_white_gap(self):
        white = b"\xff\xff\xff"
        dots = [Picture(1, 1, color) for color in (RED, GREEN, BLUE)]
        expected = RED + white + GREEN + white * 3 + BLUE + white * 2
        self.assertEqual(tool.sheet(dots, 2, 1), Picture(3, 3, expected))


if __name__ == "__main__":
    unittest.main()
