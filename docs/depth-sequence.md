# Sequence of the depths

This page describes a change of the emulator, and proposes a measurement on a console. The GE of a PSP stores depths in a [special sequence](hardware/graphics-memory.md#sequence-of-the-depths), and our emulator does not. The [first two steps](#proposed-change) of the change are complete. The third step waits for the measurement, which did not run.

## What differs

Our emulator stores a depth at its simple place L, for each format and each [width T](hardware/graphics-memory.md#address-translation). It has the [four ranges](hardware/graphics-memory.md#emulation) for the CPU, the DMA copy, the copy of the GE, the color conversion and textures.

| A program does this | A console | Our emulator |
|---|---|---|
| It uses the depths only for the depth test, with one format size and one T | Correct | Correct. The sequence is not visible |
| The CPU, a DMA copy, a copy of the GE or a texture uses the second, third or fourth range for colors or other data | It works | Correct |
| One of them reads or writes depths through the range that removes the change | The sequence of the pixels | The bytes of other pixels, with a warning at the first access. The depths are at their simple place, and the range changes the sequence |
| A palette, vertices, indices or commands of the GE are in one of these ranges | Not known | The emulator stops with a fault |
| A texture or the CPU reads the depths in the first range | The sequence of the GE | The sequence of the pixels, **with no message** |
| It draws colors into the bytes of the depth buffer, and then tests with them | The GE finds them in its sequence | The sequence of the pixels, **with no message** |
| It uses one depth buffer with formats of 16 and 32 bits | The depths are at other pixels after the change | The depths stay at their pixels, **with no message** |
| It changes T while it needs the old depths | The same | The same as above, but the change of T gives a warning |
| A depth buffer does not start or end at a block of 16 * T bytes | Depths are also outside the buffer | Depths are only in the buffer, **with no message** |

**Games.** Public reports about a different emulator show that games need this:

- [A list of games](https://github.com/hrydgard/ppsspp/issues/13256) that read a depth buffer as a texture, mostly through `0x042xxxxx`. They make fog, blur or shadows from it.
- [A game](https://github.com/hrydgard/ppsspp/issues/17878) that copies prepared depths from the main RAM. A [change of that emulator](https://github.com/hrydgard/ppsspp/pull/22435) tells that the GE copies them through one of the ranges.
- [A game](https://github.com/hrydgard/ppsspp/issues/15885) that draws into the depth buffer as colors, and reads it through the second range.
- [A game](https://github.com/hrydgard/ppsspp/issues/23301) that writes its videos through the second range.

Before the change, an access to the other ranges stopped the emulator. The missions that we use for the measurements did not stop there. That is no evidence for the accesses with no message.

**Firmware.** We found no access of the firmware to the other ranges, in the modules that we [searched](hardware/graphics-memory.md#address-translation). The menus of 1.50 and 6.61 did not stop at such an access in our runs before the change. Before a sleep, `ge.prx` copies the first range with the translation off. The CPU sees the same bytes in this range for all T, so this copy is correct with the change and without it.

## Proposed change

**One module has the rule.** The file `graphics_memory/width.rs` in `crates/psp-core` changes an address for a range and a T. No other code calculates with these bits.

| Part | Change | Complete |
|---|---|---|
| `graphics_memory.rs` | A write to `0x70` or `0x80` gives T to `Memory` | Yes |
| `graphics_memory.rs` | Before a change of T, the renderer must write its depths back, because their place depends on the old T | No |
| `memory.rs` | An access from `0x04200000` to `0x047FFFFF` finds its bytes with the rule. Only the slow path does this, where the access was a fault before | Yes |
| Accesses to many bytes | `Memory::slice` cannot give one slice for bytes that are apart. The functions `read_range` and `write_range` copy parts of 32 bytes. The DMA copy, the copy of the GE and the color conversion use them | Yes |
| `texture_memory.rs` | A texture can start in each range | Yes |
| `depth_target.rs` | It reads and writes each part of 32 bytes at the place of the GE. The target keeps T and the size of the color format | No |
| `kept_targets.rs` | A target fits a draw only with the same T and the same format size. If not, it is written back and read again | No |
| `changes.rs` | The area of a depth buffer starts and ends at a block of 16 * T bytes, or `0x800` for T = 0 | No |

**The area is the difficult part.** A larger area can touch a color buffer directly before or after the depth buffer. This opens the closed memory more often, and each time costs a wait. Buffers that start at a multiple of 16 KiB do not have this problem with T = `0x400`. For others, the area must be a list of parts. Count these openings in the mission before the change is complete.

**Sequence of the work.** Each step has its own tests and its own commit:

1. The module with the rule, and T in `Memory`. The examples of the hardware page are the tests. This step is complete.
2. The four ranges for the CPU, the DMA, the copy of the GE, the color conversion and textures. This changed only accesses that were a fault before, and textures past the end with the translation on. This step is complete.
3. The depths of the renderer. This changes the bytes in the memory for each program, so do this step after the measurement.

Step 3 changes the files of the renderer, so it must also wait for the present work there.

### Speed

Only the first line is a measurement. The others are expectations:

- **CPU:** no measurable cost of steps 1 and 2. Without the renderer, 60 frames of a mission took 6.98 seconds with the change and 7.08 seconds without it. 60 frames of the menu took 0.75 seconds each time. The means are from three alternate runs, and equal programs differ by approximately 0.1 seconds in the mission.
- **Renderer:** no cost while the depths stay on the GPU. In our [frames of the mission](speed.md#kept-targets), no target moved between the memory and the GPU.
- **Each load or write-back:** one calculation for each 32 bytes. A depth buffer of 512 x 272 pixels has 8,704 such parts.
- **A program that changes the format size** in each frame gets two more transfers for each change. The console does the same thing with the bytes, so we cannot omit them.
- **A texture from the second or fourth range** needs a copy of its bytes for each comparison with the kept textures.

### Saved states

- **T is already in the state**, in the two registers of the graphics memory control. `Memory` gets it from them after a load, so there is no new field.
- **The bytes of old states have a different meaning.** In them, the depths are in the sequence of the pixels. Step 3 must change the version of the section, so that a load can see this.
- **The load of an old version converts one depth buffer:** the one in the registers of the GE. The registers also give its stride, scissor area and format size. The load gives a warning, because the state does not tell if there are other depth buffers. Depths that a program clears at the start of its next frame are correct after that.

## Measurement

This is one more run of the GE division recorder, `./ge_division_record.prx depths`. The program is in [`tools/ge_division_record/`](../tools/ge_division_record/README.md#sequence-of-the-depths). Its section `ORDER` already draws points with known depths, but only with T of the console and 16 bits. The new run did not start on a console.

**Effect on the console:** the run changes the picture, 192 KiB of the graphics memory from `0x04100000`, and the width T. It restores T at the end, also after an error. If this fails two times, the screen and the file tell it. It does not use the flash memory or the kernel. It writes one file to the computer. A run on a console needs the permission of its owner each time.

**Buffers:** the color buffer is at `0x04100000`, and the depth buffer is at `0x04180000`. Each one has 512 x 64 pixels. The depths have 64 KiB, which is one complete block for the largest T.

| Section | What the run does | Result if our page is correct |
|---|---|---|
| `WIDTH` | It sets T to 0 and records the old value that the function returns | `0x400` on 6.60. This is a `guess` from 6.61 |
| `PLACES` | For each T (0, `0x200`, `0x400`, `0x800`, `0x1000`) and each format size, it draws 32,768 points. The depth of a pixel is its number + 1. The CPU then reads the first range | The [sequence of the depths](hardware/graphics-memory.md#sequence-of-the-depths) |
| `RANGES` | After each draw, the CPU reads the depths through the three other ranges | The sequence of the pixels in `0x04200000` for 16 bits, and in `0x04600000` for 32 bits |
| `FORMAT` | With T = `0x400`, it draws the depths with 16 bits. Then it draws with 32 bits and the depth test "equal" | Only pixels where the two sequences have the same depth pass |
| `COPY` | With T = `0x400`, the CPU writes a number into each 32 bits of the first range. The GE copies them from each range, and to each range | The rule of the ranges, for the source and the destination |
| `TEXTURE` | The same numbers as a texture with 32 bits, from each range | The rule of the ranges |
| `PALETTE` | The same numbers as a palette, from each range | Not known |

**Records.** The program does not record each pixel. For each 32 bytes, it records the first number, and one bit that tells if the other numbers follow it. That is 2,048 records of 32 bits for each read of 64 KiB. `PLACES` and `RANGES` have 40 reads, so the complete file has approximately 430 KB.

**Time.** We expect 1 to 3 seconds for the draws and the reads, but this is a `guess`. The CPU makes more than one million accesses to the graphics memory without its cache, and we do not know the time of one access. The program examines the clock before each draw. After 20 seconds, it starts no new draw, restores T and ends the file. It waits not more than 2 seconds for each draw. The transfer to the computer comes after this, and is not in this time.

**Test before the run.** One model in `test_depths_ge.c` has the rule of our page, and three others have the usual sequence in one part. The reader accepts the first one and refuses the others. This shows that the measurement can find a difference. The run also got to its end [in our emulator](../tools/ge_division_record/README.md#results).

After the run, change the label of each fact that agrees to `verified`, with the model and the firmware. If a value is different, record the two values.
