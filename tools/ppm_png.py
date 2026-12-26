"""Change the PPM pictures of the emulator to PNG files for the documents."""
import re
import struct
import zlib
from dataclasses import dataclass

PPM = re.compile(rb"P6\n(\d+) (\d+)\n255\n")
RGB = 3
WHITE = b"\xff" * RGB


class PictureError(Exception):
    pass


@dataclass(frozen=True)
class Picture:
    width: int
    height: int
    rgb: bytes

    def lines(self):
        size = self.width * RGB
        return [self.rgb[at:at + size] for at in range(0, len(self.rgb), size)]


def read_ppm(data):
    header = PPM.match(data)
    if not header:
        raise PictureError("the file is not a PPM picture of the emulator")
    width, height, rgb = int(header[1]), int(header[2]), data[header.end():]
    if len(rgb) != width * height * RGB:
        raise PictureError("the PPM picture does not have all pixels")
    return Picture(width, height, rgb)


def png(picture):
    """The byte before each line tells that the line has no filter."""
    header = struct.pack(">IIBBBBB", picture.width, picture.height, 8, 2, 0, 0, 0)
    lines = b"".join(b"\0" + line for line in picture.lines())
    parts = [(b"IHDR", header), (b"IDAT", zlib.compress(lines, 9)), (b"IEND", b"")]
    return b"\x89PNG\r\n\x1a\n" + b"".join(part(name, content) for name, content in parts)


def part(name, content):
    checksum = zlib.crc32(name + content)
    return struct.pack(">I", len(content)) + name + content + struct.pack(">I", checksum)


def cut(picture, width, height):
    """Give the top left part."""
    if width > picture.width or height > picture.height:
        raise PictureError(f"the picture is smaller than {width} x {height} pixels")
    lines = picture.lines()[:height]
    return Picture(width, height, b"".join(line[:width * RGB] for line in lines))


def enlarge(picture, scale):
    lines = []
    for line in picture.lines():
        pixels = (line[at:at + RGB] for at in range(0, len(line), RGB))
        lines += [b"".join(pixel * scale for pixel in pixels)] * scale
    return Picture(picture.width * scale, picture.height * scale, b"".join(lines))


def sheet(pictures, columns, gap):
    """Put pictures of one size in rows. An empty location is white."""
    width, height = pictures[0].width, pictures[0].height
    empty = Picture(width, height, WHITE * width * height)
    full = pictures + [empty] * (-len(pictures) % columns)
    all_width = columns * (width + gap) - gap
    rows = [row_of(full[at:at + columns], gap) for at in range(0, len(full), columns)]
    rgb = (WHITE * all_width * gap).join(rows)
    return Picture(all_width, len(rgb) // (all_width * RGB), rgb)


def row_of(pictures, gap):
    lines = zip(*(picture.lines() for picture in pictures))
    return b"".join((WHITE * gap).join(line) for line in lines)
