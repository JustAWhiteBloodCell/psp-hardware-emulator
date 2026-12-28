# GE time recorder

This program measures how long the graphics engine (GE) of a PSP needs for its lists. A game sends such lists for each picture. In our emulator [a list takes no time](../../docs/hardware/graphics-engine.md#emulation), so some games draw more pictures than on a console. The measurement gives the numbers that we need to change this.

**We did not start the program on a console.** Only the owner of the console starts it.

## For the owner of the console

[The evening of the measurement](../../docs/measurement-evening.md) has one sequence for all measurements, with a block of commands for each one.

What the program does:

- It uses its own memory, the graphics memory and the GE.
- It writes one file into its own folder, for example `short.bin`. If this file is there from a previous run, the program replaces it.
- It shows text on the screen. The part `pixels` switches the picture off two times for a short time.
- It saves the settings of the GE at the start and restores them at the end. It prevents the sleep mode during the run.

What the program does not do:

- It does not write to the flash memory of the console, and it does not change the firmware or the settings. It refuses to write to a device that is not the Memory Stick or the computer.
- It runs as a usual program in user mode, with no access to the kernel.
- It does not read data that identifies you or your console. The file has the version of the firmware, the size of the graphics memory, the clock and the times.

The program has five parts, and each start runs one of them:

| Part | Cases | Contents |
|---|---|---|
| `short` | 24 | The first estimate for the time of a list, with two invented scenes. Start with this part |
| `vertices` | 59 | Commands, vertices, light, bones, triangles and other shapes |
| `pixels` | 25 | Pixels without a texture, the clear, and the effect of the LCD |
| `textures` | 46 | Texture formats, the texture cache, palettes, copies and the two scenes |
| `clock` | 52 | 13 cases with four different clocks. See [Clock](#clock) before you start it |

**Time.** We expect some seconds for each part, but this is a `guess`. After 90 seconds, the program starts no more lists. It waits not more than 2 seconds for each list. At the end, it shows its message for 3 seconds. Thus a part ends in less than two minutes. There is no time limit for a write to the computer, so do not remove the cable during the run.

### Before you start

1. [Build](#build) the program.
2. Start PSPLINK on the console, and connect the console to the computer with the USB cable.

### Start the first part

Copy this block into a terminal, in the folder of this repository. It starts the part `short`, waits not more than two minutes for its file, and shows the results:

```bash
mkdir -p firmware/ge-times && cp tools/ge_time_record/ge_time_record.prx firmware/ge-times/
(cd firmware/ge-times && rm -f short.bin && exec ~/pspdev/bin/usbhostfs_pc < /dev/null) > firmware/ge-times/usb.log 2>&1 &
sleep 3
timeout 20 ~/pspdev/bin/pspsh -e "host0:/ge_time_record.prx short" < /dev/null
timeout 120 sh -c 'until python3 -I tools/ge_time_record/times.py firmware/ge-times/short.bin > firmware/ge-times/short.txt 2>&1; do sleep 2; done'
cat firmware/ge-times/short.txt
kill $!
```

The console shows this text. The line with `flat` is the name of the present case, and it changes:

```text
GE time recorder 1

Do not remove the Memory Stick or the cable.

host0:/short.bin
flat

Complete.
```

The last line on the computer is `complete`. For a different part, replace `short` in the full block with its name. Each part needs its own start, and the parts do not need each other.

Each run stays in the memory of the console until you restart PSPLINK. `modlist` in `pspsh` shows the number of the module, and `modstun NUMBER` removes it.

### If it fails

| Text or problem | What to do |
|---|---|
| `ERROR: the file is not complete.` | A list needed more than 2 seconds, or the time was over. The file has all cases before that. Send us the name of the last case |
| `ERROR: the program is not on the Memory Stick or on host0.` | Start `usbhostfs_pc` in the folder of the program |
| No text on the console, and `No such file` on the computer | PSPLINK did not answer. Look at `firmware/ge-times/usb.log`. It must have the line `Connected to device` |
| `NOT COMPLETE` on the computer, but `Complete.` on the console | Run the last command of the block again |
| The console does not react | Hold the power switch up until the console goes off. The program changes nothing that stays |

Do not put the files in git.

### Clock

The part `clock` does not start with the other parts, and it has its own command. It changes the clock of the console for some seconds. The owner permitted this on 2026-12-27, for the later measurement.

- It calls `scePowerSetClockFrequency`, the usual function of games for this. The CPU and the bus get 222/111, 333/166, 333/111 and 222/166 MHz, one after the other.
- 333 MHz for the CPU and 167 MHz for the bus are the highest values that the function accepts. `documented` in [psppower.h](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/power/psppower.h) of PSPSDK
- After 20 seconds, the part starts no more lists and ends. We expect less than 10 seconds, but this is a `guess`.
- If the console refuses a clock, the file does not have the cases of this clock.
- At its end, the program sets the clock that it found at its start. It also does this after an error. The screen then shows the clock, for example `Clock now: 222/111 MHz`.
- If you started it from the Memory Stick, HOME stops the measurement, and the program sets the old clock first. With PSPLINK, the program does not use HOME. If you stop it with the power switch, the console sets its clock again at the next start. `inferred` from [the start of 1.50](../../docs/hardware/clock-ratio.md#behavior)
- The program does not write the clock into the settings or the flash memory.

### Start from the Memory Stick

A start without an argument runs the part `short`. Copy `EBOOT.PBP` into a new folder in `PSP/GAME`, and start "GE time recorder" from the Game menu. The file `short.bin` is then in this folder. For a different part, build the program with `PART=pixels`, for example.

## Build

You need pspdev in `~/pspdev`. Git ignores the results.

```bash
PSPDEV=~/pspdev PATH=$PATH:~/pspdev/bin make -C tools/ge_time_record
```

`ge_time_record.prx` is for PSPLINK, and `EBOOT.PBP` is for the Memory Stick of a console with custom firmware. For official 1.50, build with `BUILD_PRX=0` and use the [two folders](../../docs/guest-programs.md#form-for-150) of our other programs.

## Method

Each case is one list with settings and a part that does the work. The list calls this part a number of times. More calls give more work with the same settings, so the slope of the times is the cost of the work.

1. The program doubles the number of calls until the list needs 500 microseconds. One step of the clock is then 0.2 %.
2. It measures this size, and the double, four times and eight times of it. It does this five times, and each time it starts with a different size.
3. The file keeps each single time.

The clock is `sceKernelGetSystemTimeLow`, which counts microseconds. The time starts before the program gives the list to the firmware. There are two ends:

- **Finish:** the interrupt of the finish command. The firmware calls a function of the program, and this function reads the clock. The costs come from this time.
- **Done:** the firmware tells that the list is done.

If the time between the two ends grows with the work, the finish command does not wait for the last pixels. The tool then shows "FINISH IS EARLY".

The CPU sleeps while the list runs. The list and the vertices are in the main memory, and the buffers and textures are in the graphics memory, if the case does not tell a different location. The buffer has 480 x 272 pixels with 32 bits.

## Measurements

Each case changes one value of a different case, so the difference of two costs is the cost of this value.

| Group | Question | Cases |
|---|---|---|
| List | What do the start of a list and each command cost? | `empty list`, `no operation`, `change of state`, `call`, two matrices, `stall address` |
| Vertex | What does a vertex cost if no pixel shows? | All corners are at one location. Positions of three sizes, with a color, texture coordinates or a normal, on the screen, with indexes, in the graphics memory |
| Light and bones | What does each one add to a vertex? | 1 to 4 lights, the three types of light, 1 to 8 bones, 2 morph vertices |
| Triangle | What does a triangle cost apart from its vertices? | The same number of triangles as a list, a strip and a fan, with culling, outside the screen, and cut at the near plane |
| Size | Do the vertices and the pixels run at the same time? | `side 1` to `side 32`, the same with 4 lights, and one area in 2 to 2,048 triangles |
| Other shapes | What do rectangles, lines and points cost? | Rectangles of three sizes, lines of two lengths, points |
| Pixel | What does each test and each operation add to a pixel? | `flat`, two other formats, blending, the tests, fog, dither, mask, logic operation |
| Clear | Is a clear faster than a rectangle? | Color, alpha and depth, wide and in strips of 64 pixels |
| LCD | Does the scanout make the GE slower? | `flat` and `8888` without a picture on the LCD |
| Texture | What does a texture add to a pixel? | All 11 formats, the linear filter, two levels, not swizzled, in the main memory |
| Texture cache | What do a clear and a miss cost? | `clear of the cache`, a texture that is always in the cache, steps of 2 to 16 texels, and strips |
| Palette | What does a load cost? | 1, 8 and 32 blocks, from the two memories |
| Copy | What does a pixel of a copy cost? | The four directions, 16 and 32 bits, narrow and wide |
| Scene | Is the time of a list the sum of its costs? | `scene 3D` and `scene 2D`, with invented triangles and textures |

The parts of the GE possibly work at the same time. Then a list needs only the time of its slowest part, and a sum of all costs is too large. For each scene, the tool shows the measured time, the sum, and the time with only the slowest of vertices and pixels.

## Examine the file

```bash
python3 -I tools/ge_time_record/times.py firmware/ge-times/short.bin
```

| Column | Contents |
|---|---|
| cost | Nanoseconds for one unit of work: a vertex, a pixel, a shape or a different one |
| cycles | The same in cycles of the bus clock. That the GE uses this clock is a `guess`. The part `clock` examines it |
| start | Microseconds without work: the start of the line |
| spread | The largest difference between the five times of one size, in microseconds |
| CPU/bus | The clock in megahertz |
| LCD | `off` if the LCD had no picture |
| pixel | One pixel of the color buffer after the case. `80402010` is the clear before each case |

The pixels must be equal to those of our emulator. If not, the GE did not draw what we think. `--pixels FILE` compares them with a file of the same part that the program made in the emulator, and it shows the names of the different cases.

These texts show a problem:

| Text | Meaning |
|---|---|
| `NOT ON A LINE` | A point is more than 3 microseconds and more than 3 % away from the line. The cost is not constant, so do not use it |
| `NO TIME FOR THE WORK` | More work needs no more time. This is usual in our emulator, because its lists take no time |
| `FINISH IS EARLY` | See [Method](#method) |
| `NOT COMPLETE` | The program did not get to its end |

## What the program does not prove

- It measures one console. Other models can be different. The size of the graphics memory only shows if the console is a PSP-1000 (2 MiB) or a newer one. No function in user mode gives the exact model, so write it down.
- The cost of a stall address contains the time of the CPU for the call of the firmware.
- The CPU and the Media Engine do not use the memory during a list. In a game, they make the GE slower.
- The times contain the interrupts of the firmware. The tool uses the middle one of the five times.
- It does not measure curved surfaces, the box test and the other effects of a texture.
- The color buffer is always in the graphics memory, so there is no case with a buffer in the main memory.

## File format

All numbers have 32 bits, with the low byte first.

| Part | Contents |
|---|---|
| Start | `PSPGETM` and a zero byte, the version 1 of the format, the version of the firmware, the size of the graphics memory |
| Case | 228 bytes, and a CRC-32 of these bytes |
| End | A case with the name `END` |

| Bytes of a case | Contents |
|---|---|
| 0 to 23, 24 to 31 | The name of the case and of its unit |
| 32 | The units of work in one call |
| 36, 40 | The clock of the CPU and of the bus, in megahertz |
| 44 | 1 if the LCD had a picture |
| 48 | The color of pixel (1, 1) after the case |
| 52 to 67 | The calls of the four sizes |
| 68 to 227 | Five repeats. Each one has the finish time and the done time of the four sizes, in microseconds |

## Tests

`test_times.py` tests the reader and its calculations with invented times. It also builds the program for the computer with a model of the GE. The model reads each list and adds invented costs, and the reader must find these costs again. It stops at a write outside the areas of the program. `main.c` and `console.c`, which have all functions of the PSP, have no automatic test.

On 2026-12-27, we started each part from a Memory Stick with firmware 1.50 in our emulator, with the main program of commit `862a83a`.

- All five parts got to "Complete", and `times.py` read their files. Only `stall address` had a cost, because the CPU does this work. These times are not a result for a console.
- We stopped the part `clock` with HOME. The file kept the 37 cases before the stop, and the program ended.
- On 2026-12-28, we started `short` again, with the recorder of commit `2e4caea` and the main program of commit `80e84ac`. It got to its end, and the console went back to its menu.
- The test model found no unknown command in the lists of the five parts.
- This does not show the time of a console, because the GE of the emulator needs no time.
- We did not try PSPLINK, the block of commands for the owner, or a different firmware.
