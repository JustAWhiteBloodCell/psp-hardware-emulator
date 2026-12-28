# Memory map

These are physical addresses. We did not measure them on our console.

| Address | Size | Contents | Label |
|---|---|---|---|
| `0x00010000` | 16 KiB | Scratchpad | `documented` [1] |
| `0x04000000` | 2 MiB | Graphics memory | `documented` [3]. See [Differences](#differences-between-sources) |
| `0x08000000` | 32 MiB | Main RAM of the PSP-1000 | `documented` [1] |
| `0x1FC00000` | 4 KiB | Boot ROM until the first CPU reset. After that, the shared RAM of 8 KiB | `documented` [2]. See [Differences](#differences-between-sources) |
| `0x1FD00000` | 8 KiB | Shared RAM until the first CPU reset. After that, nothing | `documented` [2] |

This diagram shows which parts each CPU can use. An arrow is an access. A line without an arrow goes to a part that only this CPU can use. A dotted arrow goes to a different chip. We do not know how many buses the console has, so the diagram has one box for the shared part.

```mermaid
flowchart LR
    cpu["Main CPU"] --- scratchpad["Scratchpad"]
    cpu --> vram["Graphics memory"]
    cpu --> bus["Shared addresses"]
    me["Media Engine"] --> bus
    me --- local["Local RAM"]
    me --- vme["VME"]
    bus --> ram["Main RAM"]
    bus --> shared["Shared RAM and boot ROM"]
    bus --> devices["Device registers"]
    devices -. "serial port" .-> syscon["Syscon"]
    devices -. "I2C port" .-> codec["Audio codec"]
```

The pages [Media Engine](media-engine.md#memory), [Syscon](syscon.md) and [Audio](audio.md) have the evidence.

The bus also has these rules:

- A write to the boot ROM is a fault. The effect on a console is a `guess`. A test on a console can give the answer.
- An access to a device register must be 32 bits wide. This is a `guess`. Correct it when a firmware uses a different width.
- Main RAM starts with all bits 0. On a console, the contents are probably random. This is a `guess`.

## Differences between sources

| Subject | Values | What we use |
|---|---|---|
| Graphics memory | 8 MiB [1]. 2 MiB that shows 4 times, and copies 2 and 4 have a different pixel sequence [3]. The [results of a console](graphics-memory.md#second-range) agree with [3] | 2 MiB that shows 4 times, as in [3]. [Some parts](graphics-memory.md#emulation) can use only the first range |
| Shared RAM after the CPU reset | 2 MiB [1]. The uOFW code that we searched uses only the first 4 KiB. `exceptionman.prx` 1.50 writes code to `0x1FC01000`, and different code to `0x1FC00000`, so there are more than 4 KiB. `inferred` | 8 KiB, which is a `guess` |

An access after the end of our regions is a fault, so we will see if a firmware uses more. A test on a console can give the correct sizes.

## Sources

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), memory map
2. moonlight, [custom IPL sample](https://forums.ps2dev.org/viewtopic.php?t=8850), 2007
3. PPSSPP, [Core/MemMap.h](https://github.com/hrydgard/ppsspp/blob/29f0a23d470b160606fe0c25f0f663baa3b8d226/Core/MemMap.h)
