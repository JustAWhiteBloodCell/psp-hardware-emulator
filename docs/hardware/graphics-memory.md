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

## Emulation

The module is `crates/psp-core/src/graphics_memory.rs`. It emulates the registers that the boot ROM uses, and those that `ge.prx` of firmware 1.50 uses when it starts.

- The reset ends immediately and does not change the memory. This is a `guess`.
- The graphics memory also operates before the reset. On a console, it probably does not. This is a `guess`.
- The device permits only the values of the table below. All other values and registers are faults.
- The registers at `0x20` and `0x70` keep their value. A read before the first write is a fault, because we do not know the start value.
- The register at `0x90` is write-only here, because the driver does not read it.

| Offset | Permitted value |
|---|---|
| `0x10` | All values |
| `0x20` | `0x6C4` |
| `0x40` | 1 |
| `0x70` | 1, which is no address translation |
| `0x90` | 3 |

The driver of firmware 1.50 uses more registers and values after its start. `inferred` from `ge.prx`. These accesses are faults:

- To set the address translation, it writes `0x80` and writes 0 to `0x70`.
- To change the refresh, it uses `0x00`, `0x20`, `0x30` and `0x40`.
- To save and restore its registers, it also uses `0x00`, `0x30` and `0x80`.

## Open questions

- **What does the memory contain after the reset?** Write a pattern on a console, start the reset and read the memory.

## Sources

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), "PSP GraphicsEngine 3D Video"
2. uOFW, [`src/kd/ge/ge.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/ge/ge.c)
