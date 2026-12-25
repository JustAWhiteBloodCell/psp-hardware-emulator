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
| `0x1D500070` | Translation off | R/W | Bit 0 stops the address translation | `inferred` from [2] |
| `0x1D500080` | Translation value | R/W | The line width for the address translation | `inferred` from [2] |
| `0x1D500090` | Unknown | R/W | The driver writes 3 at the start | `inferred` from [2] |

## Second range

The addresses from `0x04200000` show the same 2 MiB again, with a different sequence of the bytes. `documented` [3] It was measured with depth buffers, not with other data.

- If the address translation is off, the address bits 9 and 10 change their value: an access to `0x04200000 + N` uses the byte at `0x04000000 + (N XOR 0x600)`. `documented` [3]
- If it is on, other bits change also. In our run, no program of 1.50 writes its registers before the first sleep.
- `0x04400000` shows the memory with no change, and `0x04600000` has a third sequence. `documented` [3]

The GE reads a texture in blocks of 16 bytes and 8 lines, and only the blocks that a pixel needs. `documented` [4] Thus a picture can be smaller than its texture. The menu of 1.50 does this for the preview of a disc: a picture of 480 x 272 is in a texture of 512 x 512 at `0x0417DF00`. The picture ends before `0x04200000`, but the texture does not. `inferred` from the list of this draw

That a texture continues from the first range into the second one is `inferred` from the two facts.

## Emulation

The module is `crates/psp-core/src/graphics_memory.rs`. It emulates the registers that the boot ROM uses, those that `ge.prx` of firmware 1.50 uses when it starts, and those for a change of the refresh.

- The reset ends immediately and does not change the memory. This is a `guess`.
- The graphics memory also operates before the reset. On a console, it probably does not. This is a `guess`.
- The device permits only the values of the table below. All other values and registers are faults.
- A change of the refresh has no effect on the memory.
- The register at `0x00` is 0 at the start, because the driver reads it before its first write. This is a `guess`.
- The address translation is always off: `0x70` is always 1 and `0x80` is always 0. The two start values are a `guess`. A console with a different start value shows the second range in a different sequence, also before the first sleep.
- The registers at `0x20`, `0x30` and `0x40` keep their value. A read before the first write is a fault, because we do not know the start value.
- The register at `0x90` is write-only here, because the driver does not read it.

| Offset | Permitted value |
|---|---|
| `0x00` | Bits 20 to 23 |
| `0x10` | All values |
| `0x20` | Bits 0 to 21 |
| `0x30` | Bits 0 to 9 |
| `0x40` | 1 and 3 |
| `0x70` | 1, which is no address translation |
| `0x80` | 0 |
| `0x90` | 3 |

The driver of firmware 1.50 uses more registers and values after its start. `inferred` from `ge.prx`

- To set the address translation, it writes `0x80` and writes 0 to `0x70`. These two writes are faults.
- Before a sleep, it reads all registers of the table that it knows, except `0x10` and `0x90`. Then it writes 1 to `0x70` and copies the graphics memory to the main RAM. After the wake-up, it writes 1 to `0x70`, copies the data back and writes the values that it read. See the code at `0xC34` and `0xD64`.

To change the refresh, the driver writes `0x00`, `0x30` and `0x20`. Then it reads `0x40`. For mode 0, it writes 1 to `0x40` if bit 1 is 1. For mode 1, it writes 3 if bit 1 is 0. `inferred` from `ge.prx`

Only a texture that starts in the first range can use the [second range](#second-range). The code is `texture_memory.rs` in `crates/psp-core/src/graphics_engine/`. All other accesses after the end are a fault. We keep a depth buffer with no changed bits, so a texture that shows a depth buffer through the second range has the wrong sequence.

## Open questions

- **Does a texture continue in the second range?** On a console, fill the first and the last 4 KiB of the graphics memory with different patterns. Draw a texture that starts 1 KiB before the end, and read the pixels.
- **What are the values of `0x1D500000`, `0x1D500070` and `0x1D500080` at the start?** Read them on a console before the kernel changes them.
- **What does the memory contain after the reset?** Write a pattern on a console, start the reset and read the memory.

## Sources

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), "PSP GraphicsEngine 3D Video"
2. uOFW, [`src/kd/ge/ge.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/ge/ge.c)
3. PPSSPP documentation, [image formats](https://www.ppsspp.org/docs/psp-hardware/gpu/image-formats). The author measured this on a console
4. PPSSPP documentation, [texture cache](https://www.ppsspp.org/docs/psp-hardware/gpu/texture-cache/). The author measured this on a console
