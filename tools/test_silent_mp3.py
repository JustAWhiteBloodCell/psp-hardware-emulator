"""Tests for silent_mp3.py. The expected numbers come from the source in docs/formats/silent-mp3.md."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import silent_mp3


def frames(sound):
    """Cut the sound with the padding bit of each header."""
    found = []
    while sound:
        size = 418 if sound[2] & 2 else 417
        found.append(sound[:size])
        sound = sound[size:]
    return found


class SilentMp3(unittest.TestCase):
    def test_each_frame_is_a_header_and_zeros(self):
        for frame in frames(silent_mp3.sound(100)):
            self.assertIn(frame[:4], (b"\xff\xfb\x90\x00", b"\xff\xfb\x92\x00"))
            self.assertEqual(frame[4:], bytes(len(frame) - 4))

    def test_the_first_frame_has_no_padding(self):
        self.assertEqual(silent_mp3.sound(1)[2], 0x90)

    def test_the_padding_keeps_the_bitrate(self):
        length = 0
        for number, frame in enumerate(frames(silent_mp3.sound(1000)), 1):
            length += len(frame)
            exact = number * 1152 / 44100 * 128000 / 8
            self.assertTrue(exact - 1 < length <= exact, number)

    def test_the_last_frame_can_be_longer_than_the_time(self):
        self.assertEqual(silent_mp3.frames_for(1), 39)
        self.assertEqual(silent_mp3.frames_for(8), 307)


if __name__ == "__main__":
    unittest.main()
