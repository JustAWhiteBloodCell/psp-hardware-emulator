#!/usr/bin/env python3
"""Tests for adpcm_data.py. The decoder here follows the public description, and not the tool."""
import re
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import adpcm_data as tool


FACTORS = ((0, 0), (60, 0), (115, -52), (98, -55), (122, -60))


def decode(data):
    samples, old, older = [], 0, 0
    for at in range(0, len(data), 16):
        shift, factors = data[at] & 15, FACTORS[data[at] >> 4]
        assert shift <= 12
        for byte in data[at + 2:at + 16]:
            for half in (byte & 15, byte >> 4):
                sample = (half - 16 * (half > 7)) * 0x1000 >> shift
                sample += (old * factors[0] + older * factors[1]) // 64
                old, older = max(-0x8000, min(0x7FFF, sample)), old
                samples.append(old)
    return samples


class Block(unittest.TestCase):
    def test_the_first_sample_is_in_the_low_bits(self):
        block = tool.block([1, 2] + [0] * 26, shift=3, flags=5)
        self.assertEqual(block, bytes([3, 5, 0x21]) + bytes(13))

    def test_a_negative_sample_has_its_sign(self):
        self.assertEqual(decode(tool.block([-8, 7] * 14, shift=0)), [-0x8000, 0x7000] * 14)

    def test_a_wrong_number_of_samples_is_an_error(self):
        with self.assertRaises(ValueError):
            tool.block([0] * 27)

    def test_a_sample_out_of_the_range_is_an_error(self):
        for value in (-9, 8):
            with self.assertRaises(ValueError):
                tool.block([value] + [0] * 27)


class Voices(unittest.TestCase):
    def test_the_level_is_constant(self):
        self.assertEqual(set(decode(tool.level(3))), {0x1000})

    def test_the_wave_repeats_after_16_samples(self):
        samples = decode(tool.wave(4))
        self.assertEqual(samples[:16], [(at - 8) * 0x100 for at in range(16)])
        self.assertEqual(samples, [samples[at % 16] for at in range(4 * 28)])

    def test_only_the_last_block_has_the_end(self):
        self.assertEqual(list(tool.level(3)[1::16]), [0, 0, tool.END])

    def test_a_loop_has_a_start_and_an_end(self):
        self.assertEqual(list(tool.loop(3)[1::16]), [tool.LOOP_START, tool.LOOP, tool.LOOP_END])


class Filters(unittest.TestCase):
    def test_the_first_samples_are_exact(self):
        """Without a rest in the division by 64, the result does not depend on the rounding."""
        for number, factors in enumerate(FACTORS[1:], 1):
            samples = decode(tool.filtered(number))[28:31]
            self.assertEqual(samples, tool.FILTERED[number])
            self.assertEqual(samples[0], 0x1000)
            self.assertEqual(samples[1] * 64, samples[0] * factors[0])
            self.assertEqual(samples[2] * 64, samples[1] * factors[0] + samples[0] * factors[1])

    def test_the_block_before_the_filter_is_silent(self):
        self.assertEqual(decode(tool.filtered(4))[:28], [0] * 28)


class Header(unittest.TestCase):
    def test_the_header_has_the_bytes_of_each_voice(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "voices.h"
            tool.main([str(path)])
            text = path.read_text()
        for name, data in tool.VOICES.items():
            found = re.search(rf"{name}\[{len(data)}\] = \{{(.*?)\}};", text, re.S)
            self.assertEqual(bytes(int(byte, 16) for byte in found[1].split(",") if byte.strip()), data)


if __name__ == "__main__":
    unittest.main()
