# GE division recorder

This program runs on a PSP with PSPLINK. It draws points and small triangles with the graphics engine (GE), reads the pixels, and writes them to a file. We use the file to find how the GE divides by W. The present rules are on the [page of the GE](../../docs/hardware/graphics-engine.md#division-by-w).

We did not run this program on a console. We only tested it with a [model](#tests), and all three runs got to their end [in the emulator](#test-in-the-emulator).

## For the owner of the console

[The evening of the measurement](../../docs/measurement-evening.md) has one sequence for all measurements, with a block of commands for each one.

What the program does:

- It writes one file into its own folder on the computer: `short.bin`, `full.bin` or `depths.bin`. If the file is there from a previous run, the program replaces it.
- It uses its own memory, the graphics memory from `0x04100000` to `0x041FFFFF`, and the GE. The screen shows a text. The old contents of these bytes and of the picture below the text do not come back.
- It saves the settings of the GE at the start and restores them at the end. It then shows the earlier picture again.
- Only the run `depths` changes the width of the address translation of the graphics memory. It restores the old width before it writes the file, also after an error, and tries this two times. A restart of the console also sets the width again. `inferred` from [`ge.prx` of 6.61](../../docs/hardware/graphics-memory.md#address-translation)
- It prevents the sleep mode during the run.

What the program does not do:

- It does not use the flash memory, the Memory Stick, the clock or the settings of the console. It refuses to start if it is not on `host0:`.
- It is a usual program in user mode, with no access to the kernel.
- It does not read data that identifies you or your console. The file contains only our inputs and the pixels.

**Time.** We expect some seconds, but we did not measure it. After 90 seconds, the program draws no more lists. It waits not more than 2 seconds for each list. If the GE does not answer, the program cancels the list and ends with "ERROR". The run `depths` starts no new draw after 20 seconds, so the width is different for less than 25 seconds. We expect 1 to 3 seconds, but this is a `guess`: the CPU reads and writes the graphics memory more than one million times, and we do not know the time of one access. After 110 seconds, the program starts no more writes, and the last text stays for 3 seconds. Thus a run ends in less than two minutes. One write to the computer has no time limit, so do not remove the cable during the run. If a write stops, see [If the run fails](#if-the-run-depths-fails).

### Start through PSPLINK

The [block below](#start-the-run-depths) does this section for you. Without it, start `usbhostfs_pc` in a folder that has only `ge_division_record.prx`, in a terminal of its own. Then use these commands in `pspsh`, in a second terminal:

| Command | Function | Size of the file |
|---|---|---|
| `./ge_division_record.prx short` | One of 16 measurements | 505,316 bytes |
| `./ge_division_record.prx full` | All measurements | 6,111,716 bytes |
| `./ge_division_record.prx depths` | The [sequence of the depths](#sequence-of-the-depths) | 434,960 bytes |
| `modstun UID` | Removes the program from the memory after a run. `modlist` shows its UID | |

The screen shows "Complete" for 3 seconds. Then the program ends, and PSPLINK continues to operate. Do the short run first, and [examine its file](#examine-the-file) before the full run.

If the console does not react, hold the power switch up until it goes off. Do not put the files in git.

### Start the run `depths`

This block needs the [build](#build) and PSPLINK on the console, with the USB cable connected. Copy it into a terminal, in the folder of this repository. It starts the run, waits not more than two minutes for the file, and shows the result:

```bash
mkdir -p firmware/ge-depths && cp tools/ge_division_record/ge_division_record.prx firmware/ge-depths/
(cd firmware/ge-depths && rm -f depths.bin && exec ~/pspdev/bin/usbhostfs_pc < /dev/null) > firmware/ge-depths/usb.log 2>&1 &
sleep 3
timeout 20 ~/pspdev/bin/pspsh -e "host0:/ge_division_record.prx depths" < /dev/null
timeout 120 sh -c 'until python3 -I tools/ge_division_record/depths.py firmware/ge-depths/depths.bin > firmware/ge-depths/depths.txt 2>&1; do sleep 2; done'
cat firmware/ge-depths/depths.txt
kill $!
```

- **What it changes:** one setting of the graphics memory, which it restores, and the picture in the graphics memory.
- **What it does not change:** the flash memory, the firmware, the settings and the Memory Stick.
- **How long it runs:** less than two minutes. We expect some seconds, but this is a `guess`.

The console shows this text for a good run:

```text
GE division recorder 1

Do not remove the cable.

All reads are complete.
Complete.
```

The last line on the computer is `complete`. Reads that are `DIFFERENT` are a result, and not an error of the run. Send us `depths.txt`.

For the runs `short` and `full`, replace `depths` in the block with the name of the run, and `depths.py` with `measurement.py`. These two runs do not change the width of the address translation.

### If the run `depths` fails

| Text or problem | What to do |
|---|---|
| `RESTART THE CONSOLE` | The setting of the graphics memory did not come back. Hold the power switch up until the console goes off, and start it again. The file tells this too |
| `The time was over.` | The file is good, but it has fewer reads. Send it to us |
| `ERROR: the GE stopped.` | The file has the reads before that. Send it to us |
| `ERROR: the file is not complete.` | The connection stopped. Start the block again |
| `ERROR: start the program from host0.` | Start `usbhostfs_pc` in the folder of the program |
| No text on the console, and `No such file` on the computer | PSPLINK did not answer. Look at `firmware/ge-depths/usb.log`. It must have the line `Connected to device` |
| The first text is there, but no `Complete.` after two minutes | A write to the computer stopped. The setting is already back at that time. Hold the power switch up until the console goes off, and start it again. Then start the block again |
| The console does not react | Do the same. The program changes nothing that stays |

Do not put the files in git.

## Build

You need pspdev in `~/pspdev`. Git ignores the results.

```bash
PSPDEV=~/pspdev PATH=$PATH:~/pspdev/bin make -C tools/ge_division_record
```

## Examine the file

This command compares the file with a division that has no error:

```bash
python3 -I tools/ge_division_record/measurement.py full.bin
```

Each line shows a section, the number of its measurements, and how often each difference occurs. `+0` is no difference. A depth has steps of 1, and a location has steps of 1/16 pixel. The last line tells if the file is complete.

To compare the file with the table that our renderer uses, add `--table crates/psp/shaders/reciprocal.glsl`. The table has no effect on the measurement. Do this comparison last.

Examine these results first:

- `ORDER` must have the usual sequence. If not, the program reads the depth from an incorrect address, and the depths are not in the correct sequence.
- If all locations of a section have the same difference, the rule for the pixels is different from our prediction.
- `NOT CLEAR` counts the shapes that have no pixels, or pixels in more than one place.

## Sections

The numbers of the GE have 16 bits, so there are 32,768 of them from 1 to 2. The full run uses all of them as W.

| Section | Measurement |
|---|---|
| `ORDER` | The depth of each pixel is its number + 1. This finds the sequence of the depths in the memory |
| `W 2^0`, `W 2^1`, `W 2^-1`, `W 2^7`, `W 2^-12` | All W from this power of 2. Z is the power of 2, and the depth is Z / W * 65536. Thus the depth has all 16 bits of 1 / W |
| `HALF` | The same with a scale of 32768, so W = 1 also has a depth |
| `NEGATIVE Z` | The same as the first one, but Z and the scale are negative |
| `CENTER` | Z is -1, and the scale and the center are 32768. This shows how the GE rounds the sum |
| `PRODUCT` | Random W, Z, scales and centers |
| `X`, `Y` | Points at random locations from 2048 to 4014, with a center of 0 |
| `X CENTER`, `Y CENTER` | Points on the two sides of a center of 2048 |
| `NEW CORNER` | Triangles that the GE cuts at the plane Z = -W. The two new corners have the same X, so their side is vertical |
| `NEGATIVE W` | Triangles with two corners that have a negative W. The GE does not cut them, because Z is more than -W |

A pixel shows only a location of 16 steps. Thus the program draws each location 16 times, and the screen offset moves it by 1/16 pixel each time. The number of times that the shape is in the next pixel gives the step.

## Sequence of the depths

The run `depths` finds where the GE stores each depth, and what the four address ranges of the graphics memory show. The [page of the graphics memory](../../docs/hardware/graphics-memory.md) has the present rule and its sources.

This command compares the file with the rule:

```bash
python3 -I tools/ge_division_record/depths.py depths.bin
```

The first lines show the outcome of the program and its time. Then each line shows one read, and `equal` or the number of different parts. The exit code is 0 if the file is complete, also if a read is different.

The color buffer is at `0x04100000`, and the depth buffer is at `0x04180000`. The two have 512 x 64 pixels. T is the width of the address translation.

| Section | Measurement | Records |
|---|---|---|
| `RESULT` | The outcome: 0 for all reads, 1 for the time limit, 2 for a GE that stopped, 3 for a width that is not back. Then the time of the measurement in microseconds | 1 of 2 words |
| `WIDTH` | The value of T before the run | 1 |
| `PLACES` | The depth of each pixel is its number + 1, for T = 0, `0x200`, `0x400`, `0x800` and `0x1000`. Each T has colors of 16 bits and then of 32 bits. The CPU reads the first range | 10 reads of 2,048 |
| `RANGES` | After each draw, the CPU reads the same depths through the second, third and fourth range | 30 reads of 2,048 |
| `FORMAT` | T = `0x400`. The depths of a draw with 16 bits, and then the depth test "equal" with 32 bits | 2,048 |
| `COPY` | T = `0x400`. The GE copies numbers from each range to the color buffer, and then from the color buffer to each range | 8 reads of 2,048 |
| `TEXTURE` | T = `0x400`. A texture with the same numbers, from each range | 4 reads of 2,048 |
| `PALETTE` | T = `0x400`. A palette with the same numbers, from each range | 4 reads of 32 |

Each other record is one word for 32 bytes: the first number, and bit 31. The bit is 1 if each subsequent number is larger by 1. The numbers have 16 bits for depths and 32 bits for all others. A record of `FORMAT` has one bit for each of 16 pixels, and bit 0 is the first one.

If the GE stops or the time ends, the file has all reads that are complete, and `RESULT` has the reason. A file without the section `END` is not complete.

**`PALETTE` has no evidence.** The program compares it with the rule of the ranges. If the result is different, that is a new fact and not an error of the run.

## What the program does not prove

- It does not show 1 / W directly for a negative W, because the GE does not draw a point with a negative W. `NEGATIVE W` gives only X / W, in steps of 1/16 pixel.
- It does not show the bits of a new corner directly. The location after the division is the only result, so different bits can give the same result. We do not measure its Y, Z, color or texture.
- It does not measure infinity, numbers that are not a number, a W of 0, or numbers near the limits of the exponent.
- It does not show which diagonal the GE uses when it cuts a triangle.
- It measures one console. Other models can be different.
- The model of the GE in the tests has our rules. It can find an error in the program, but it cannot show that the rules are correct.

## Test in the emulator

This build is only for our emulator. It starts from the Memory Stick, and does only the run in `STICK_TEST`, which is `short`, `full` or `depths`. The file is beside the program:

```bash
PSPDEV=~/pspdev PATH=$PATH:~/pspdev/bin make -C tools/ge_division_record STICK_TEST=depths
```

Put `ge_division_record-depths-test.elf` on a stick in the [two folders for 1.50](../../docs/guest-programs.md#form-for-150). The build omits `PALETTE` for the second, third and fourth range, because the emulator stops there with a fault.

All files of this build have `-test` in their names. Thus the program for the console, `ge_division_record.prx`, never has a part of it, in each sequence of the two builds.

The emulator keeps the depths in the sequence of the pixels, so `PLACES`, `RANGES` and `FORMAT` must be different from the rule. `COPY`, `TEXTURE` and the first read of `PALETTE` must be equal.

### Results

On 2026-12-28, each run got to its end on an invented console with firmware 1.50, and the console went back to its menu. The emulator had the main program of commit `80e84ac`, and that of `718842d` for `depths`.

| Run | Commit of the recorder | Time | Result |
|---|---|---|---|
| `depths` | `bc59644` | 149,998 microseconds, or 33.3 million ticks at 222 MHz | All 108,576 records are equal to a model with the four ranges and the usual sequence of the depths |
| `short` | `c949f4c` | Less than 1 second | The file is complete, and no shape is `NOT CLEAR` |
| `full` | `c949f4c` | Approximately 3 seconds | The same |

- **T:** the translation was off before `depths` (T = 0), and its register shows that it was off again after the run.
- **`ORDER`:** `short` and `full` show `DIFFERENT SEQUENCE` in the emulator, and thus large differences for all depths. The reason is the usual sequence of our depths. We sorted the depths of `full` with the numbers of `ORDER`. With `--table`, all depths and locations then have the difference 0. Only `NEW CORNER` has others, because the reader calculates a new corner without the exact steps of the GE.

The first runs found these errors, which are now corrected:

- The lists had unknown commands, for example `0x29`.
- The GE removed all triangles of `NEGATIVE W`, and one of 32 triangles of `NEW CORNER`.
- The reader of `depths` did not start with `-I`.

**What this does not show:**

- The time on a console. The GE of the emulator needs no time, so these times are only the CPU and the Memory Stick.
- That a console has the sequences and the division of our pages. The emulator has our rules.
- PSPLINK, the transfer through USB, the block of commands and a different firmware. We did not try them.
- The change from an old T that is not 0, and the messages for an error. Only the model examines them.

## File format

All numbers have 32 bits, with the low byte first.

| Part | Contents |
|---|---|
| Start | `GEDIV01` and a zero byte |
| Section | The name in 16 bytes, the number of records, the number of words in a record, the records, a CRC-32 of all these bytes |
| End | A section with the name `END` and no records |

| Record | Words |
|---|---|
| `ORDER` | The depth |
| All sections of the run `depths` | See [Sequence of the depths](#sequence-of-the-depths) |
| Depths, from `W 2^0` to `PRODUCT` | W, Z, scale, center, depth. The depth is 0 if there is no pixel |
| Points, from `X` to `Y CENTER` | X or Y, W, scale, center, the expected location in 1/16 pixel, 16 groups of 16 pixels |
| Triangles, `NEW CORNER` and `NEGATIVE W` | X and W of the pair, X and W of the single corner, slope and constant of Z, scale, the expected location, 16 groups of 32 pixels |

The first four words of a point or a depth, and the first seven words of a triangle, are bits in floating point. Z of a triangle is slope * W + constant. In a group of pixels, bit 0 is the first pixel, and 1 is a drawn pixel. Pixel 8 of a point and pixel 16 of a triangle are at the expected location for the first group. Each subsequent group is 1/16 pixel more to the right or down.

## Tests

`test_measurement.py` tests the reader. It also builds the program for the computer with `test_ge.c`, a small model of the GE, and compares the results with the prediction. `main.c`, which has all functions of the PSP, has only the [runs in the emulator](#results).

`test_depths.py` does the same for the run `depths`, with `test_depths_ge.c`. This model has the rule, or a usual sequence in one part. The reader must accept the rule and refuse each other model.
