# Silent MP3

`tools/silent_mp3.py` makes an MP3 file with silence, for a test of the sound decoder. The tool is our own. It has no tables and no code of an encoder, so it cannot make a tone.

## Use

```bash
python3 -I tools/silent_mp3.py ONE.MP3 --seconds 8
```

- Without `--seconds`, the sound has 10 seconds.
- The tool does not write over a file. The same options give the same bytes.

Put the file into `PSP/MUSIC` of a folder, and make a [Memory Stick image](stick-image.md#make-an-image-from-a-folder) from this folder.

## Layout

All facts of this section are `documented` [1]. The file contains only frames, with no tag before or after them.

| Offset in the frame | Size | Contents |
|---|---|---|
| 0 | 4 | The header |
| 4 | 32 | The side information, with all bits 0 |
| 36 | 381, or 382 with padding | Zeros |

The header is `FF FB 90 00`, or `FF FB 92 00` with padding:

| Field | Value |
|---|---|
| Format | MPEG 1, Layer III |
| Checksum | None |
| Bitrate | 128 kbit/s |
| Frequency | 44.1 kHz |
| Channels | Stereo |

- **Length.** A frame has 1,152 samples for each channel. The sum of the frames can be a part of a frame longer than the time that you give.
- **Padding.** With this bitrate, a frame needs 417.96 bytes. Thus most frames have one more byte than 417, and the first one has not. The length of all frames together is less than 1 byte below the exact value.
- **Silence.** The side information gives the number of bits for the values of the frequencies. It is 0, and values that are not in the frame are 0. It is `inferred` from this that the sound is silence.

## What this file does not prove

- **Tones.** A decoder that gives 0 for all inputs plays this file correctly. Thus a correct silence does not tell if the tables, the inverse quantization or the filters are correct.
- **Other forms.** The file does not use the codes for the values, a different bitrate, joint stereo, a tag, or data in an earlier frame.

Firmware 1.50 does not play the file to its end in the emulator. See [Media files with 1.50](../targets.md#media-files-with-150).

## Sources

1. M. Sieler and R. Sperschneider, [MPEG-Layer3, Bitstream Syntax and Decoding](https://mp3guessenc.sourceforge.io/MPEG%20Layer3%20Bitstream%20Syntax%20and%20Decoding.pdf), issue 1.2, 1997. Sections 4.1 and 4.2 have the fields, and section 4.3 has the length of a frame
