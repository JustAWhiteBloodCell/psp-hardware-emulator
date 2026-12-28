# Graphics memory control

## Summary

These registers start the graphics memory (EDRAM). The block starts at `0x1D500000`. The memory itself is at `0x04000000`. See [memory.md](memory.md). We did not verify these facts on our console.

## Registers

All addresses are physical.

| Address | Name | Access | Function | Evidence |
|---|---|---|---|---|
| `0x1D500000` | Unknown | R/W | Possibly the refresh. The driver changes bits 20 to 23 | `inferred` from [2] |
| `0x1D500010` | Reset | R/W | A write starts the reset. Bit 0 becomes 0 at the end | `documented` [1] |
| `0x1D500020` | Unknown | R/W | Possibly the refresh. The driver writes `0x6C4` at the start | `inferred` from [2] |
| `0x1D500030` | Unknown | R/W | Possibly the refresh. The driver uses 10 bits | `inferred` from [2] |
| `0x1D500040` | Enable | R/W | The driver writes 1 after the reset, and 3 after it changes the refresh | `inferred` from [2] |
| `0x1D500070` | Translation off | R/W | Bit 0 stops the [address translation](#address-translation) | `inferred` from [2] |
| `0x1D500080` | Translation value | R/W | Half of the line width for the address translation | `inferred` from [2] and `ge.prx` |
| `0x1D500090` | Unknown | R/W | The driver writes 3 at the start | `inferred` from [2] |

## Second range

The 2 MiB are visible four times: from `0x04000000`, `0x04200000`, `0x04400000` and `0x04600000`. `documented` [3] and [5] The first and the third range show the same sequence of the bytes. The second and the fourth range have the sequences that the GE uses for [depths](#sequence-of-the-depths).

An address in a range selects a byte of the first range. N is the offset in the range, and T is the [width](#address-translation) of the translation. T is 0 if the translation is off.

| Range | Byte of the first range, T is 0 | Byte of the first range, T is `0x200` or more |
|---|---|---|
| `0x04000000` | N | N |
| `0x04200000` | N XOR `0x600` | N XOR (8 * T + `0x40`) |
| `0x04400000` | N | N |
| `0x04600000` | Exchange bits 9 and 10 of N, and then XOR `0x600` | [Rotate](#the-rotation) N, and then XOR (8 * T + `0x40`) |

All values of the table are `documented` [3] and [5]. Source [5] is a program for a console, with its results. It compares all 2 MiB of the four ranges for each T. We calculated the table with our own program: the 345 single results of [5] and its rules for all 2 MiB are equal to it.

- **The address selects the sequence, and not the kind of the data.** The same rule applies to pictures, and also to accesses of the CPU with 8, 16 and 32 bits. `documented` [5], [6] and [7]
- **Writes use the same rule as reads.** Data that a program writes through a range has the correct sequence when it reads through the same range. `documented` [6] and [7]
- **A copy of the GE uses the rule** for its source and its destination. It can start in one range and end in the next one. `documented` [8] for T = 0
- **A DMA copy and the color conversion of the Media Engine use it for their destination.** `documented` [6]
- **A texture uses it.** Games read a depth buffer in this way. `documented` [3]
- The color buffer always uses the first range: the GE ignores bit 21 of its address. `documented` [9], from a console with 4 MiB in the mode with 2 MiB

A console with 4 MiB of graphics memory has different ranges when a program selects the full size. `documented` [7] This page is about the PSP-1000 series, which has 2 MiB.

### The rotation

The bits from bit 5 to bit log2(T) - 1 move up by one bit, and the highest one of them becomes bit 5. All other bits stay. `documented` [3] and [5] For T = `0x400`, these are bits 5 to 9.

Thus 32 bytes always stay together. This table shows the byte of the first range for some values of N:

| Range and T | N = 0 | `0x20` | `0x40` | `0x200` | `0x400` |
|---|---|---|---|---|---|
| `0x04200000`, T = 0 | `0x600` | `0x620` | `0x640` | `0x400` | `0x200` |
| `0x04600000`, T = 0 | `0x600` | `0x620` | `0x640` | `0x200` | `0x400` |
| `0x04200000`, T = `0x400` | `0x2040` | `0x2060` | `0x2000` | `0x2240` | `0x2440` |
| `0x04600000`, T = `0x400` | `0x2040` | `0x2000` | `0x20C0` | `0x2060` | `0x2440` |

### Textures at the end

The GE reads a texture in blocks of 16 bytes and 8 lines, and only the blocks that a pixel needs. `documented` [4] Thus a picture can be smaller than its texture. The menu of 1.50 does this for the preview of a disc: a picture of 480 x 272 is in a texture of 512 x 512 at `0x0417DF00`. The picture ends before `0x04200000`, but the texture does not. `inferred` from the list of this draw

That a texture continues from the first range into the second one is `inferred`. A copy of the GE does this [8].

## Sequence of the depths

**The GE does not store the depths in the sequence of the pixels, also in the first range.** `documented` [3] The author drew a different depth into each pixel of 512 x 272 pixels, with the four color formats, some addresses and strides, and all T.

A depth has the place L = start of the depth buffer + (y * stride + x) * 2, as an offset in the 2 MiB. The GE writes and reads it at a different byte:

| Color buffer of the draw | Byte of the depth |
|---|---|
| 16 bits for each pixel | The one that `0x04200000 + L` shows |
| 32 bits for each pixel | The one that `0x04600000 + L` shows |

- **The rule uses the full offset** in the 2 MiB, and not the offset in the depth buffer. The stride is only in L.
- **The two ranges remove the change.** A program that reads L through the correct range gets the depths in the sequence of the pixels, for all T.
- **The bytes do not move.** If the format of the color buffer changes between 16 and 32 bits, the GE finds the depths of the earlier draws at the wrong pixels. This is `inferred` from the rule. The same is true for a change of T.
- The bytes stay in a block of 16 * T, or `0x800` for T = 0. For T = `0x400`, a block has 16 KiB. A depth buffer that does not start or end at a block thus also uses bytes before its start or after its end. `inferred` from the rule

**Difference between sources.** The code of PPSSPP that our [page of the GE](graphics-engine.md#depth-buffer) cites puts the lines of the depths one after the other. The documentation of the same project [3] tells that this is not the sequence of a console. Use the rule of [3]. We did not measure it on our console. The [page about this change](../depth-sequence.md) has the measurement and the change of the emulator.

## Address translation

`ge.prx` has a function that sets the translation, in all versions that we examined (1.00 to 2.50 and 6.61). `inferred` from the code

- The line width can be 0, `0x200`, `0x400`, `0x800` or `0x1000`. All other values are an error.
- To set a width, the function writes width / 2 to `0x80`, and then 0 to `0x70`. If the translation is already on, it writes only `0x80`.
- For the width 0, it writes 1 to `0x70` and does not change `0x80`.
- The result is the old width: 0 if bit 0 of `0x70` is 1, and 2 times the value of `0x80` if it is 0.

| Version | Which other module uses the function |
|---|---|
| 1.50 and 2.50 | No module of the updater. A game can use it |
| 6.61 | `display_01g.prx`, two times, always with the width `0x400` |

We recorded all writes to the two registers. `inferred` from runs of the emulator:

| Run | Writes |
|---|---|
| 1.50, from power-on to the menu | None. Before a sleep and after it, it writes the values in [Emulation](#emulation) |
| 6.61 with ARK-4, first start of the kernel | `0x200` to `0x80`, and then 0 to `0x70` |
| 6.61, second start of the kernel for a game | `0x200` to `0x80`. The translation is already on |

**We found no texture for which the limit is important, in small parts of one game.** On 6.61, we recorded each texture read that starts in the first range and continues after `0x04200000`. A test of the emulator with such a texture showed that the record operates.

| Part of the game | Length | Textures past the end |
|---|---|---|
| The menu | 135 frames | None |
| The end of a video, and the time after it | 70 frames | None |
| The first mission | 7 frames | None |

An earlier examination of 642 textures of this game also found none. The search does not cover the remaining game, other games, the menu of 6.61, or the third and fourth ranges. At the time of these runs, a direct access of a program to an address from `0x04200000` stopped the emulator, and no run stopped.

The width changes the [second and the fourth range](#second-range) and the [sequence of the depths](#sequence-of-the-depths). It does not change what the CPU and the picture see in the first range. `documented` [5] for the CPU, and `inferred` for the picture

We searched the modules that we have without encryption. Most of them are from 1.50 and 1.52. Only `ge.prx` has the number of the function. We found no address in the second or fourth range: the numbers that look like one are data, or 1000 as a floating point number. `inferred` The search does not cover all modules of the later versions.

## Emulation

The module is `crates/psp-core/src/graphics_memory.rs`. It emulates the registers that the boot ROM uses, those that `ge.prx` of firmware 1.50 uses when it starts, and those for a change of the refresh.

- The reset ends immediately and does not change the memory. This is a `guess`.
- The graphics memory also operates before the reset. On a console, it probably does not. This is a `guess`.
- The device permits only the values of the table below. All other values and registers are faults.
- A change of the refresh has no effect on the memory.
- The register at `0x00` is 0 at the start, because the driver reads it before its first write. This is a `guess`.
- At the start, `0x70` is 1 and `0x80` is 0. The two values are a `guess`. A console with a different start value shows the second range in a different sequence, also before the first sleep.
- The address translation selects the sequence of the [second and the fourth range](#second-range). `width.rs` in `crates/psp-core/src/graphics_memory/` has the rule, and no other code calculates these places.
- If the translation is on with the width 0, the ranges are the same as with the translation off. This is a `guess`. The driver does not write this combination.
- **Limit:** the depths are in the sequence of the pixels, for each width. The emulator gives a warning with the value of `0x80` when the translation is on. [What differs](../depth-sequence.md#what-differs) tells which programs can see this.
- The registers at `0x20`, `0x30` and `0x40` keep their value. A read before the first write is a fault, because we do not know the start value.
- The register at `0x90` is write-only here, because the driver does not read it.

| Offset | Permitted value |
|---|---|
| `0x00` | Bits 20 to 23 |
| `0x10` | All values |
| `0x20` | Bits 0 to 21 |
| `0x30` | Bits 0 to 9 |
| `0x40` | 1 and 3 |
| `0x70` | 0 and 1 |
| `0x80` | 0, `0x100`, `0x200`, `0x400` and `0x800` |
| `0x90` | 3 |

The driver of firmware 1.50 uses more registers and values after its start. `inferred` from `ge.prx`

- Before a sleep, it reads all registers of the table that it knows, except `0x10` and `0x90`. Then it writes 1 to `0x70` and copies the graphics memory to the main RAM. After the wake-up, it writes 1 to `0x70`, copies the data back and writes the values that it read. See the code at `0xC34` and `0xD64`.

To change the refresh, the driver writes `0x00`, `0x30` and `0x20`. Then it reads `0x40`. For mode 0, it writes 1 to `0x40` if bit 1 is 1. For mode 1, it writes 3 if bit 1 is 0. `inferred` from `ge.prx`

This table shows which parts can use the four ranges. An access can start in one range and continue in the next one. After `0x047FFFFF`, each access is a fault.

| Part | The four ranges | Evidence for a console |
|---|---|---|
| CPU | Yes | `documented` [5] |
| DMA copy, destination | Yes | `documented` [6] |
| DMA copy, source | Yes | `inferred` from the destination |
| DMA of the Memory Stick to the memory | Yes, because it uses the bus as the CPU does | `inferred` from the DMA copy |
| Color conversion, output | Yes | `documented` [6] |
| Copy of the GE, source and destination | Yes | `documented` [8] for T = 0, and `inferred` for other widths |
| Texture | Yes | `documented` [3] |
| Palette, vertices, indices and commands of the GE | No, a fault | None |
| Picture on the screen | No, a fault | None |
| All other devices, and the CPU of the Media Engine | No, a fault | None |

If the bytes of one copied line are also its source, through a different range, the copy of the GE is a fault. We do not know the result of a console.

The first access that starts in the second or the fourth range gives a warning with its address, because [depths are wrong there](../depth-sequence.md#what-differs). A saved state does not have this warning.

An access through a range also gets the pixels that wait on the GPU. See [Closed graphics memory](../design.md#closed-graphics-memory).

## Open questions

- **Does a texture continue in the second range?** On a console, fill the first and the last 4 KiB of the graphics memory with different patterns. Draw a texture that starts 1 KiB before the end, and read the pixels.
- **Does our console have the sequences of the sources?** The [proposed measurement](../depth-sequence.md#measurement) gives the answer.
- **Does a palette, a vertex, an index or a command of the GE use the rule of the ranges?** The same measurement can also read a palette. No source tells it.
- **What are the values of `0x1D500000`, `0x1D500070` and `0x1D500080` at the start?** Read them on a console before the kernel changes them.
- **What does the memory contain after the reset?** Write a pattern on a console, start the reset and read the memory.

## Sources

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), "PSP GraphicsEngine 3D Video"
2. uOFW, [`src/kd/ge/ge.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/ge/ge.c)
3. PPSSPP documentation, [image formats](https://www.ppsspp.org/docs/psp-hardware/gpu/image-formats/), read on 2026-12-28. The author measured this on a console
4. PPSSPP documentation, [texture cache](https://www.ppsspp.org/docs/psp-hardware/gpu/texture-cache/). The author measured this on a console
5. pspautotests, [`edramswizzle.cpp`](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/gpu/ge/edramswizzle.cpp) and its [results](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/gpu/ge/edramswizzle.expected). The CPU writes the first range and reads the others
6. pspautotests, [`cscmirror.c`](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/video/mpeg/cscmirror.c) and its [results](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/video/mpeg/cscmirror.expected). Writes of the color conversion, the CPU and the DMA, with T = `0x400`
7. pspautotests, [`edrammirror.cpp`](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/gpu/ge/kernel/edrammirror.cpp) and its [results](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/gpu/ge/kernel/edrammirror.expected). Accesses of 32 bits, with 2 MiB and 4 MiB
8. pspautotests, [`mirrors.cpp`](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/gpu/transfer/mirrors.cpp) and its [results](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/gpu/transfer/mirrors.expected). Copies of the GE between the ranges, with T = 0
9. pspautotests, [`edramdraw.cpp`](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/gpu/ge/kernel/edramdraw.cpp) and its [results](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/gpu/ge/kernel/edramdraw.expected). Draws at an address after 2 MiB
