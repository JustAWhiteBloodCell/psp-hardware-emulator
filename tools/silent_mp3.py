#!/usr/bin/env python3
"""Make an MP3 file with silence. See docs/formats/silent-mp3.md."""
import argparse
from pathlib import Path

BITRATE = 128000
RATE = 44100
SAMPLES = 1152
# MPEG 1, Layer III, no checksum, 128 kbit/s, 44.1 kHz, stereo
HEADER = 0xFFFB9000
PADDING = 0x200


def frame(has_padding):
    """All bytes after the header are 0, so the frame has no values for a frequency."""
    size = SAMPLES // 8 * BITRATE // RATE + has_padding
    return (HEADER | PADDING * has_padding).to_bytes(4, "big").ljust(size, b"\0")


def sound(count):
    """Give this number of frames. The padding keeps the mean bitrate."""
    ends = [number * SAMPLES // 8 * BITRATE // RATE for number in range(count + 1)]
    shortest = ends[1]
    return b"".join(frame(end - start > shortest) for start, end in zip(ends, ends[1:]))


def frames_for(seconds):
    return -(-seconds * RATE // SAMPLES)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--seconds", type=int, default=10)
    options = parser.parse_args()
    with options.out.open("xb") as out:
        out.write(sound(frames_for(options.seconds)))
    print(f"wrote {options.out}")


if __name__ == "__main__":
    main()
