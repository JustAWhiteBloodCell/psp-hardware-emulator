# Memory protection

## Summary

The block at `0x1C000000` holds the access permissions for the main memory and for the devices. The kernel uses it to keep user programs away from its memory and from most devices. We did not verify these facts on our console.

"The 1.50 kernel" on this page is the first kernel code that part 3 of the 1.50 IPL starts, at `0x88000000`.

## Registers

All addresses are physical. Each register has 32 bits.

| Address | Function | Evidence |
|---|---|---|
| `0x1C000000` to `0x1C00000C` | Permissions for the first 8 MiB of the main memory. Each register has 2 MiB | `documented` [1] |
| `0x1C000010` to `0x1C00002C` | Permissions for the next 16 MiB. PSPTEK is not sure of their regions | `documented` [1] |
| `0x1C000030` | Permissions for the devices from `0x1C000000` | `inferred` from the 1.50 kernel |
| `0x1C000034` | Permissions for the devices from `0x1D000000` | `inferred` from the 1.50 kernel |
| `0x1C000038` | Permissions for the devices from `0x1E000000` | `inferred` from the 1.50 kernel |
| `0x1C00003C` | Permissions for the devices from `0x1E400000` | `inferred` from the 1.50 kernel |
| `0x1C000040` | Permissions for other regions | `inferred` from the 1.50 kernel |
| `0x1C000044` | Unknown. The 1.50 kernel clears bits 5 and 6 at its start. Later, `sysreg.prx` sets bit 6 for `ge.prx`. See [kernel-start-1.50.md](kernel-start-1.50.md#first-steps) | `inferred` from the 1.50 kernel |
| `0x1C000048` | Unknown. The function of the 6.61 kernel that sets all permissions at its start also writes this register. It writes 0 if its second argument is not 0, and 1 if it is 0. The argument is the sum of three numbers from a table of the kernel. No older kernel that we started uses it, and no public page that we read describes it | `inferred` from the 6.61 kernel, at `0x8800A3C4` and `0x8800A4B4` |
| `0x1C000050` | Unknown. `sysreg.prx` has a function that changes bits 0 to 2 or 4 to 6 as one number. `usb.prx` sets bit 17. See [usb.md](usb.md#start-of-the-driver) | `inferred` from the 1.50 drivers |

### Registers from 0x1C000040

The start program of ARK-4 writes `0xFFFFFFFF` to the 16 registers from `0x1C000040` to `0x1C00007C`. ARK-4 operates on consoles, so this write does not stop a console. `inferred` from ARK-4. That a console does not keep the unknown bits is a `guess`. We also do not know if there is a register at each address.

The write also sets the known bits, for example bit 6 of `0x1C000044`, which `sysreg.prx` uses for `ge.prx`, and bit 17 of `0x1C000050`, which `usb.prx` uses. In the emulator this has no effect: no device that we emulate reads this block.

### Main memory

Each register has 8 regions of 256 KiB, with 4 bits for each region. The lowest bits are for the lowest region. `documented` [1]

| Bit | A program with this level | Can |
|---|---|---|
| 0 | User | Read |
| 1 | User | Write |
| 2 | Kernel | Read |
| 3 | Kernel | Write |

A function of the 1.50 kernel uses the same layout: it divides an address by 256 KiB and changes 4 bits. `inferred` from the 1.50 kernel

### Devices

Each region has two bits: the lower bit is for a read, and the higher bit is for a write. A function of the 1.50 kernel examines an address range and tests these bits. All rows are `inferred` from this function.

| Register | Region of bits 2N and 2N+1 | Values of N that the kernel uses |
|---|---|---|
| `0x1C000030` | `0x1C000000` + N x 1 MiB | 0 to 6, and 8 to 10 |
| `0x1C000034` | `0x1D000000` + N x 1 MiB | 0 to 8, 14 and 15 |
| `0x1C000038` | `0x1E000000` + N x 256 KiB | 0, 1, 4, 5, 8 to 10, 12 and 13 |
| `0x1C00003C` | `0x1E400000` + N x 256 KiB | 0 to 15 |

| Bits of `0x1C000040` | Region |
|---|---|
| 0 and 1 | `0x1FC00000` |
| 4 and 5 | `0x1FE00000` |
| 6 and 7 | `0x1FF00000` |
| 8 and 9 | `0x10000000` |

PSPTEK describes only bits 8 and 9 of `0x1C000030`, and calls them profiler bits. This agrees with the table, because the profiler is at `0x1C400000`.

### Start of the 1.50 kernel

The main CPU writes these values. `inferred` from the 1.50 kernel

| Address | Value | Effect |
|---|---|---|
| `0x1C000000`, `0x1C000004` | `0xCCCCCCCC` | Only the kernel can use the first 4 MiB |
| `0x1C000008`, `0x1C00000C` | `0xFFFFFFFF` | All programs can use the next 4 MiB |
| `0x1C000030`, `0x1C000034`, `0x1C000040` | 0 | |
| `0x1C000038` | `0x00000400` | A read of the region at `0x1E140000`, the LCD controller |
| `0x1C00003C` | `0x04000000` | A read of the region at `0x1E740000`, the display timer |

It does not write to `0x1C000010` to `0x1C00002C`. A different path of the code writes there, and also writes other values to `0x1C000030` and `0x1C000034`. The CPU uses that path if its coprocessor register 22 is not 0. This is probably the Media Engine.

## Emulation

The module is `crates/psp-core/src/memory_protection.rs`.

- **The protection has no effect.** The registers keep their values, but the emulator does not examine the accesses of the CPU. A program that uses forbidden memory continues, but a console stops it. A firmware that uses this error does not operate correctly.
- A write to a bit that has no region on this page is a fault below `0x1C000040`. From there to `0x1C00007C`, the emulator ignores such a bit and gives a warning. Thus `0x1C000044` keeps only bits 5 and 6, `0x1C000048` only bit 0, and `0x1C000050` keeps only bit 17.
- The registers `0x1C000010` to `0x1C00002C` are faults for the main CPU, because we did not see it use them. The [Media Engine](media-engine.md#private-registers) has its own block, and there these registers keep all bits.
- All registers are 0 at the start. This is a `guess`.

- A read of a register without a function on this page is a fault, also after a write.

## Open questions

- **Does a 1 permit or forbid the access to a device?** The values at the start of the kernel make sense only if a 1 permits it, and PSPTEK agrees. But the function that examines an address refuses it if the bit is 1. Set and clear bits 8 and 9 of `0x1C000030` on a console, and read the profiler from a user program.
- **What occurs after a forbidden access?** Read kernel memory from a user program on a console, and record the exception.
- **What does `0x1C000044` do?** Read it on a console before the kernel starts.
- **What does `0x1C000048` do?** Read it on a console with 6.61. Change bit 0, and then read and write each permission register again.
- **Which bits from `0x1C000040` to `0x1C00007C` does a console keep?** Write `0xFFFFFFFF` to each register on a console, and read it.
- **What does `0x1C000050` do?** Copy data with USB on a console, and measure the speed with bit 17 set and clear. Read the register before the USB driver starts.
- **What are the values after power-on?** Dump the block as early as possible.

## Sources

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), "PSP Memory Management Controller"
