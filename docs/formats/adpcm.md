# ADPCM sound data

`tools/adpcm_data.py` makes sound data for the suite program [`sound-synthesis`](../feature-suite.md#sound-synthesis). All sounds are invented. The format is that of a VAG file without its header. It is the ADPCM format of the PlayStation. `documented` [1] PSPSDK tells that `sceSas` plays this data. `documented` [3]

## Blocks

A block has 16 bytes and gives 28 samples of 16 bits. `documented` [1]

| Byte | Contents |
|---|---|
| 0 | Bits 0 to 3 are the shift. Bits 4 to 7 are the number of the filter |
| 1 | The flags |
| 2 to 15 | 28 numbers of 4 bits with a sign. The first one of each byte is in bits 0 to 3 |

The flags are `documented` [2]:

| Flags | Meaning |
|---|---|
| 0 | A usual block |
| 1 | The last block of the voice |
| 2 | A block in a loop |
| 3 | The end of the loop. The voice continues at its start |
| 6 | The start of the loop |

## Samples

With filter 0, a sample is `number * 0x1000 >> shift`. The other filters add a part of the two samples before it. `documented` [1]

| Filter | Part of the last sample | Part of the sample before that |
|---|---|---|
| 1 | 60 / 64 | 0 |
| 2 | 115 / 64 | -52 / 64 |
| 3 | 98 / 64 | -55 / 64 |
| 4 | 122 / 64 | -60 / 64 |

The sources tell that each decoder has its own rounding for these divisions. `documented` [2] We do not know the rounding of the PSP. Thus the tool gives the expected values only for samples without a rest:

| Filter | Samples after a silent block, for the numbers 1, 0, 0 |
|---|---|
| 1 | 4096, 3840, 3600 |
| 2 | 4096, 7360, 9897 |
| 3 | 4096, 6272, 6084 |
| 4 | 4096, 7808, 11044 |

## Use

The Makefile of the program starts the tool. It writes a C header with the voices and with the expected samples:

```bash
python3 -I tools/adpcm_data.py adpcm.h
```

## Sources

1. FFmpeg, [`libavcodec/adpcm.c`](https://github.com/FFmpeg/FFmpeg/blob/0c42b2267e925d9396d1bcb6d275f12dffdf2929/libavcodec/adpcm.c#L2831-L2871)
2. vgmstream, [`src/coding/psx_decoder.c`](https://github.com/vgmstream/vgmstream/blob/cd98dc3337de202a7bf641a3e6e718546f1ecb99/src/coding/psx_decoder.c#L239-L262)
3. PSPSDK, [`pspsascore.h`](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/sascore/pspsascore.h)
