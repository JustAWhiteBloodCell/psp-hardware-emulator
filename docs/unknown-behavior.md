# Behavior that real programs need and we do not know

This page is for a person who wants to correct the emulator or to measure a console. It lists the behavior that the emulator does not have, or that we do not know, if a real program uses it. The most important entries are first.

## How we made the list

The emulator gives a warning for an access that it does not know, and it stops if it cannot continue. On 2026-12-28 and 2026-12-29, we recorded each warning and each stop of these runs, with the program and the count:

| Firmware | What we did |
|---|---|
| 1.50 | The first start, the setup, and all columns of the menu |
| 1.50 | The dialogs for messages, the keyboard, saves and loads |
| 6.61 with ARK-4 | The start, all columns of the menu, and the start of a program from a disc |
| 6.61 with ARK-4 | 200 to 480 frames of three scenes of that program, one with a save |
| 6.61 with ARK-4 | The menus and settings of the browser, with two pages of our own on the Memory Stick |
| 6.61 with ARK-4 | Pictures in 7 formats and a WAV sound from a Memory Stick, the USB screen, and the network programs until they need a connection |

All consoles were invented, and the renderer used the software driver of Vulkan. The list does not have:

- **Behavior without a message.** The page about the [depths](depth-sequence.md#what-differs) has examples.
- **Scenes that did not run.** These are longer runs, video and compressed sound from a Memory Stick (except a [silent MP3](formats/silent-mp3.md) with 1.50, 2.50 and 6.61), a real network, and the versions 1.00, 2.71, 3.52 and 5.50. The page about the targets has the media files with [1.50](targets.md#media-files-with-150), [2.50](targets.md#media-files-with-250) and [6.61](targets.md#media-files-with-661).

## It stops the firmware

| Behavior | Program | What the emulator does |
|---|---|---|
| [Operations of the MP3 decoder](#operations-of-the-mp3-decoder) | The program of the Media Engine, on 1.50, 2.50 and 6.61 | It stops if the possible functions give different results |

### Operations of the MP3 decoder

**What we saw.** The MP3 decoder uses ten operations of the VME that no other program of ours uses. The [VME page](hardware/vme.md#what-the-uses-tell-about-the-operations) tells what the program shows about them. For eight of the ten, more than one function is possible.

**What occurs now.** The emulator calculates each possible function. It continues only if all of them give the same result, and it shows a warning for each of these operations. If not, it stops and tells the operation and its inputs. A [silent MP3](formats/silent-mp3.md) plays with 1.50 in this manner. An MP3 with real sound can stop.

**Measurement.** Run each code on a console with known inputs that are not 0. The [smallest tests](hardware/vme.md#smallest-tests-for-the-mp3-decoder) have the inputs and the possible results.

## It can change a picture, the sound or the time

All programs in this table are parts of 6.61, except in the last row. "Count" is the number for one start.

| Behavior | Program | Count | What the emulator does |
|---|---|---|---|
| [Data cache](#data-cache) | `sceHVUI_Module` of the internet browser | 1 | It reads a matrix as commands, and no picture changed |
| [Sequence of the depths](#sequence-of-the-depths) | `ge.prx` | 1 | It keeps each depth at a simple place |
| [Ratio of the bus clock](#speed-of-the-bus) | The program of the Media Engine | 1 | The bus keeps 111 MHz |
| [PLL with 333 MHz](#speed-of-the-bus) | The start code | 1 | Only the CPUs become faster |
| [Texture without memory](#texture-without-memory) | The keyboard, menus and settings of the internet browser | 129 to 2004 | The texels are 0, and no picture changed |
| [Start of output 1 with no words](#start-of-output-1-with-no-words) | The music player, with a WAV file of 11,025 or 32,000 Hz | 1 for each change of the rate | It waits for one word, and the track can lose 1,024 samples |
| [Values of the macroblocks](#values-of-the-macroblocks) | The program of the Media Engine, on 1.50 and 6.61 | 77 | It gives 0 |

### Data cache

**What we saw.** The browser of 6.61 writes a matrix over a list of the graphics engine. `sceHVUI_Module` does these steps in our run:

1. It writes a list for the graphics engine at `0x49090800`, which goes around the [cache](hardware/cpu.md#address-segments).
2. It writes a matrix of 64 bytes at `0x09090800`, with the cache. The two addresses are the same place in the memory.
3. It starts the list. Between step 1 and step 3, no `cache` instruction writes these 64 bytes back.

**What we think.** The matrix has the size of one [line of the cache](hardware/boot-rom.md#caches). The emulator has [no cache](hardware/cpu.md#cache), so the matrix always replaces the first 16 commands. In a [trial with a cache](data-cache.md), the engine read the correct list 93 times. In list 94, an interrupt between step 2 and step 3 moved the matrix to the memory too early. A console can have the same problem. This is `inferred` from the trial.

**What occurs now.** The engine reads the matrix as commands. Some of them write a [value after the end of a matrix](hardware/graphics-engine.md#values-after-the-end-of-a-matrix), which stopped the emulator before. Now the browser runs, and its pictures were equal with and without a cache. We compared 19 pictures, without a network.

**Measurement.** Write one value to a line through the address without the cache, and then a different one with the cache. Read the line without the cache. Then write it back, and read it again. We expect the first value, and then the second one.

### Sequence of the depths

`ge.prx` switches the address translation on. The graphics engine then [stores the depths in a special sequence](hardware/graphics-memory.md#sequence-of-the-depths), which is `documented`. The emulator does not do this. We saw no access to depths through a different range. The [proposed measurement](depth-sequence.md#measurement) tells if our console agrees.

### Speed of the bus

6.61 sets the PLL to 333 MHz, and the program of the Media Engine writes the ratio 1/2 to the [register of the bus](hardware/clock-ratio.md#registers). With the `inferred` formula of that page, the bus has 83 MHz. The emulator keeps 111 MHz. No device of the emulator uses this speed, so there is no known effect now.

**Measurement.** Copy 1 MiB with the DMA, and measure the time with the microsecond clock. Do it with the PLL index 3 and 5, and with the ratios 1/1 and 1/2.

### Texture without memory

In the browser of 6.61, the keyboard for an address, the menus and the settings draw surfaces with a texture at address 0. Before, this stopped the emulator at "Address Entry" in the menu "File". Now the [texels are 0](hardware/graphics-engine.md#texture-without-memory), with a warning. That a console continues is `inferred`, and the value 0 is a `guess`. It has no known effect: with texels of `0xFF`, 79 pictures were equal. The page of the graphics engine has the measurement in its open questions.

### Start of output 1 with no words

**What we saw.** Two of seven WAV files lost their first 1,024 samples on 6.61. The audio driver starts output 1 with an empty queue when the rate changes. The emulator gives the interrupt "no more data" after the time of one word. The [music player](hardware/audio.md#lost-buffer-after-a-change-of-the-rate) can give its first buffer before this interrupt, and the driver then removes the buffer.

**What occurs now.** We changed nothing, because we do not know the time on a console. In a trial with an immediate interrupt, the same files lost nothing at their start.

**Measurement.** Start output 1 with an empty queue at 11,025 Hz and at 44,100 Hz, and read the interrupt state in a loop. Measure the time to the interrupt with the microsecond clock.

### Values of the macroblocks

A decoder of the host makes the pictures of a video. It does not give the [values of the macroblocks](hardware/video-decoder.md#values-that-are-not-real), so the video unit gives 0. This is `inferred` to be correct for the program of 6.61. A different program can need the values. To measure them, we need our own program for the Media Engine.

## It has no known effect

The programs continue correctly with these answers. The label is for our answer, and not for the use. Each page has the test in its open questions, if there is one.

| Behavior | Firmware | What the emulator does | Label |
|---|---|---|---|
| [Command `0x5B`](hardware/media-engine.md#copies-with-lines) of the VME DMA with a word that is not 0. No program did this until now | None | It copies the low 8 bits, and gives a warning | `guess` |
| [Command `0x1D`](hardware/vme.md#command-0x1d) of the VME DMA | 1.50, 6.61 | The run does no work, and the buffers become unknown | `inferred` |
| [Single vertex](hardware/graphics-engine.md#single-vertex) with only zeros | 1.50, 6.61 | It draws nothing | `guess` |
| Start of [output 1](hardware/i2c.md#start-in-661) of the audio codec | 6.61 | It ignores the output | `inferred` |
| [UMD commands](hardware/umd.md#commands) 1 to 5, 9 and 11 | 1.50, 6.61 | No work | `guess` |
| [UMD command](hardware/umd.md#emulation) 8 | 1.50, 6.61 | It gives the regions of the disc, and 0 for the other bytes | `guess` |
| [Packets](hardware/umd.md#emulation) `0x12`, `0x5A`, `0xAD` and `0xF0` of the UMD drive | 1.50, 6.61 | It invents the unknown parts of the answer | `guess` |
| [Packet](hardware/umd.md#emulation) `0xFC` | 6.61 | It gives 256 bytes of 0 | `guess` |
| [Packets](hardware/umd.md#emulation) `0x55` and `0xF7` | 1.50, 6.61 | No work | `guess` |
| [Key of the console](hardware/kirk.md#key-of-the-console) for KIRK commands 5 and 8 | 1.50, 6.61 | It uses an invented key | `guess` |
| [Fuse ID](hardware/sysreg.md#fuse-id) | 6.61 | It gives an invented number | `guess` |
| Bits 2 and 3 beside the [memory size](hardware/sysreg.md#memory-size-and-version) | 6.61 | It keeps the value | `guess` |
| [Chip at `0x11800000`](hardware/sysreg.md#the-chip-at-0x11800000) | 6.61 | It gives 0 | `guess` |
| [Memory protection](hardware/memory-protection.md#registers-from-0x1c000040) from `0x1C000040` | 6.61, ARK-4 | It ignores the unknown bits | `guess` |

An invented key or fuse ID is correct for an invented console, because the same number writes and reads the data. It is not correct for the data of a real console.

## Sources

All facts without a link to a different page come from our runs of 2026-12-28 and 2026-12-29.
