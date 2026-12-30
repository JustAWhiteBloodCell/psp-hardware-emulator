#!/usr/bin/env python3
"""Make the ADPCM data of the suite program `sound-synthesis`. See docs/formats/adpcm.md."""
import sys
from pathlib import Path

SAMPLES = 28
END, LOOP, LOOP_END, LOOP_START = 1, 2, 3, 6
WAVE_LENGTH = 16
# The first samples of `filtered`. They have no rest, so they do not depend on the rounding.
FILTERED = {1: [4096, 3840, 3600], 2: [4096, 7360, 9897], 3: [4096, 6272, 6084], 4: [4096, 7808, 11044]}


def block(samples, shift=0, flags=0, filter_number=0):
    """`samples` are 28 numbers of 4 bits with a sign. Filter 0 gives `sample * 0x1000 >> shift`."""
    if len(samples) != SAMPLES or any(not -8 <= sample <= 7 for sample in samples):
        raise ValueError("a block has 28 samples from -8 to 7")
    halves = [sample & 15 for sample in samples]
    pairs = zip(halves[::2], halves[1::2])
    return bytes([shift | filter_number << 4, flags]) + bytes(low | high << 4 for low, high in pairs)


def flags_at(index, count):
    return END if index == count - 1 else 0


def level(count):
    """Each sample is 0x1000."""
    return b"".join(block([1] * SAMPLES, flags=flags_at(index, count)) for index in range(count))


def wave(count):
    """The samples go from -0x800 to 0x700 in 16 equal steps, and then start again."""
    numbers = [at % WAVE_LENGTH - 8 for at in range(count * SAMPLES)]
    return b"".join(block(numbers[index * SAMPLES:][:SAMPLES], 4, flags_at(index, count))
                    for index in range(count))


def loop(count):
    """The level, with a jump from its end to its start."""
    flags = [LOOP_START] + [LOOP] * (count - 2) + [LOOP_END]
    return b"".join(block([1] * SAMPLES, flags=flag) for flag in flags)


def filtered(number):
    """One pulse after a silent block. The later samples come only from the memory of the filter."""
    silence = [0] * SAMPLES
    return block(silence) + block([1] + silence[1:], filter_number=number) + block(silence, flags=END)


VOICES = {"voice_level": level(64), "voice_wave": wave(64), "voice_short": level(4),
          "voice_loop": loop(4),
          "voice_filters": b"".join(map(filtered, FILTERED))}


def array(name, data):
    lines = [", ".join(f"0x{byte:02x}" for byte in data[at:at + 16]) for at in range(0, len(data), 16)]
    body = ",\n\t".join(lines)
    return f"static u8 __attribute__((aligned(64))) {name}[{len(data)}] = {{\n\t{body}\n}};\n"


def main(argv):
    if len(argv) != 1:
        sys.exit("use: adpcm_data.py HEADER")
    text = "/* From tools/adpcm_data.py. */\n#include <psptypes.h>\n\n"
    pulses = ",\n\t".join("{" + ", ".join(map(str, samples)) + "}" for samples in FILTERED.values())
    text += f"static const short filter_samples[{len(FILTERED)}][3] = {{\n\t{pulses}\n}};\n\n"
    Path(argv[0]).write_text(text + "\n".join(array(*voice) for voice in VOICES.items()))


if __name__ == "__main__":
    main(sys.argv[1:])
