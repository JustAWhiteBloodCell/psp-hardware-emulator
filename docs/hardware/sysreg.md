# System registers

## Summary

The system registers control the parts of the CPU chip. They reset devices, switch clocks on and off, and connect devices to pins. They also hold the memory size, the chip version and the non-maskable interrupts (NMI). The block starts at `0x1C100000`.

We did not verify these facts on our console. This page describes the PSP-1000.

## Registers

All addresses are physical. Each register has 32 bits. Access is R/W for all rows, because the drivers read and write most of them. We do not know which bits are read-only, but the table shows the known ones.

| Address | Name | Function | Evidence |
|---|---|---|---|
| `0x1C100000` | NMI state | Bits 0 to 15 and 16 to 31. See [NMI](#nmi) | `documented` [1] |
| `0x1C100004` | NMI flags | Write 1 to a bit to clear that NMI | `documented` [1] |
| `0x1C10000C` to `0x1C100034` | NMI control | One register for each NMI. See [NMI](#nmi) | `documented` [1] |
| `0x1C10003C` | Unknown | iplsdk sets bit 0 for its display timer. `sysreg.prx` 1.50 also changes bit 0 for `display.prx` | `documented` [3] |
| `0x1C100040` | Memory size and version | See [Memory size and version](#memory-size-and-version) | `documented` [1] |
| `0x1C100044` | CPU interrupt | Write 1 to bit 0 to send an interrupt to the other CPU | `documented` [1] |
| `0x1C100048` | CPU semaphore | See [Two CPUs](#two-cpus) | `documented` [1] |
| `0x1C10004C` | Reset | See [Reset](#reset) | `documented` [1] |
| `0x1C100050` | Bus clock enable | See [Bus clock](#bus-clock) | `documented` [1] |
| `0x1C100054` | Device clock enable 1 | See [Device clock](#device-clock) | `documented` [3] |
| `0x1C100058` | Device clock enable 2 | See [Device clock](#device-clock) | `documented` [3] |
| `0x1C10005C` | Unknown | Bits 0 and 1, and bits 2 and 3, are one field for each of two devices. Bits 4 and 5 are a third field, with the values 0 to 2. Possibly clocks for the ATA and the Memory Stick, because `ata.prx` and `mscm.prx` use it | `inferred` from `sysreg.prx` and `mscm.prx` of 1.00 and 1.50 |
| `0x1C100060` | Clock select | See [Clock select](#clock-select) | `documented` [3] |
| `0x1C100064` | SPI clock select | Three bits for each port, at bit 4 × port | `documented` [2] |
| `0x1C100068` | PLL frequency | See [Clock select](#clock-select) | `documented` [4] |
| `0x1C100070` | Unknown | The driver of the Media Engine sets bit 2 after it switches on the AVC power | `inferred` from [5] |
| `0x1C100074` | Memory Stick connection | See [Memory Stick connection](#memory-stick-connection) | `inferred` from `sysreg.prx` of 1.00 and 1.50 |
| `0x1C100078` | I/O enable | See [I/O enable](#io-enable) | `documented` [1] |
| `0x1C10007C` | GPIO enable | One bit for each pin | `documented` [1] |
| `0x1C100080` | Memory Stick state, and unknown bits | Bits 0 to 4 are the [USB connection](usb.md#connection). PSPTEK has a different function for bits 0 to 2: 7 possibly stops the exceptions of the memory protection. For the other bits, see [Memory Stick connection](#memory-stick-connection) | `inferred` from `usb.prx` of 1.50, and `documented` [1] for the text of PSPTEK |
| `0x1C100088`, `0x1C1000A0`, `0x1C1000A4`, `0x1C1000E0`, `0x1C1000E4` | NMI control | See [NMI](#nmi) | `documented` [1] |
| `0x1C100090`, `0x1C100094` | Fuse ID | See [Fuse ID](#fuse-id) | `documented` [6] |
| `0x1C100098` | Fuse configuration | See [Fuse configuration](#fuse-configuration) | `documented` [3] |
| `0x1C1000FC` | PLL multiplier | Bits 8 to 15. See [PLL multiplier](#pll-multiplier) | `inferred` from `sysreg.prx` of 1.00 and 1.50 |

## Behavior

### Reset

`0x1C10004C`. 1 keeps the device in reset. 0 lets it operate. `documented` [1]

| Bit | Device | Evidence |
|---|---|---|
| 0 | The full chip ("Top") | `documented` [1] |
| 1 | Main CPU (SC) | `documented` [1] |
| 2 | Media Engine CPU (ME) | `documented` [1] |
| 3 | Graphics (AW) | `documented` [1] |
| 4 | VME | `documented` [1] |
| 5 | AVC | `documented` [1] |
| 6 | USB | `documented` [1] |
| 7 | ATA, for the UMD drive | `documented` [1] |
| 8 and 9 | Memory Stick interfaces 0 and 1 | `documented` [1] |
| 10 | KIRK | `documented` [1] |
| 11 | ATA HDD in iplsdk only | `documented` [3] |
| 12 | ATA HDD, or USB host in iplsdk | `documented` [1] |
| 13 | USB host | `documented` [1] |
| 14 and 15 | Unknown. Possibly for the Memory Stick | `documented` [1] |
| 16 | Unknown. Possibly read-only | `documented` [1] |

### CPU reset

Bit 1 resets the CPU that runs the code. The 2.60 IPL and iplsdk use it to remove the boot ROM:

1. Write a jump instruction to the SRAM at `0x1FD00000`.
2. Set bit 1 of the reset register.
3. Wait in an endless loop. The CPU then starts at the reset vector and finds the jump instruction.

This sequence is `inferred` from [7] and [8]. After the reset, the SRAM is at `0x1FC00000`. `documented` [9] [boot.md](boot.md) gives the effect on the boot sequence.

- The code after the reset does not clear bit 1. Thus the hardware clears it, or the bit only starts a reset. `inferred` from [7] and [8]
- The code after the reset writes `0xFFFFFFFF` to `0x1C100004`. `inferred` from [7] and [8]
- The SRAM keeps its contents during this reset. `inferred` from [7] and [8]
- Data that is only in the cache is lost. `documented` [9]

### Bus clock

`0x1C100050`. 1 switches the clock on. `documented` [1]

| Bit | Device | Evidence |
|---|---|---|
| 0 | Media Engine | `documented` [1] |
| 1 | Graphics, register block A | `documented` [1] |
| 2 | Graphics, register block B | `documented` [1] |
| 3 | Graphics memory | `documented` [1] |
| 4 | DMACplus | `documented` [1] |
| 5 and 6 | DMA controllers 0 and 1 | `documented` [1] |
| 7 | KIRK | `documented` [1] |
| 8 | ATA | `documented` [1] |
| 9 | USB | `documented` [1] |
| 10 and 11 | Memory Stick interfaces 0 and 1 | `documented` [1] |
| 12 | DDR memory controller | `documented` [3] |
| 13 | NAND | `documented` [1] |
| 14 | Peripheral bus (APB) | `documented` [3] |
| 15 and 16 | Audio 0 and 1 | `documented` [1] |
| 17 | ATA HDD | `documented` [3] |
| 18 | USB host | `documented` [3] |

### Device clock

1 switches the clock on. PSPTEK does not describe these two registers.

`0x1C100054`:

| Bit | Device | Evidence |
|---|---|---|
| 0 | ATA | `documented` [3] |
| 1 | ATA HDD | `documented` [3] |
| 2 | USB | `documented` [3] |
| 4 to 7 | Unknown. `usb.prx` sets and clears bits 4 and 7. See [usb.md](usb.md#start-of-the-driver) | `inferred` from the 1.50 drivers |
| 8 and 9 | Memory Stick interfaces 0 and 1 | `documented` [3] |
| 12 | DDR memory controller | `documented` [3] |
| 16 | USB host | `documented` [3] |

`0x1C100058`:

| Bit | Device | Evidence |
|---|---|---|
| 0 to 5 | SPI 0 to 5 | `documented` [3] |
| 6 to 11 | UART 0 to 5 | `documented` [3] |
| 12 to 15 | Peripheral bus timers 0 to 3 | `documented` [3] |
| 16 and 17 | Audio 0 and 1 | `documented` [3] |
| 18 | LCD controller | `documented` [3] |
| 19 | PWM | `documented` [3] |
| 21 | I2C | `documented` [3] |
| 22 | SIRCS (infrared) | `documented` [3] |
| 23 | GPIO | `documented` [3] |
| 24 | Audio clock output | `documented` [3] |

### I/O enable

`0x1C100078`. 1 connects the device to its pins. This table uses the iplsdk positions. PSPTEK moves most devices, as [Where the sources disagree](#where-the-sources-disagree) shows.

| Bit | Device | Evidence |
|---|---|---|
| 1 | NAND | `documented` [3] |
| 2 | USB | `documented` [3] |
| 3 | ATA | `documented` [3] |
| 4 and 5 | Memory Stick interfaces 0 and 1 | `documented` [3] |
| 6 | LCD controller | `documented` [3] |
| 7 and 8 | Audio 0 and 1 | `documented` [3] |
| 9 | I2C | `documented` [3] |
| 10 | SIRCS (infrared) | `documented` [3] |
| 11 | Audio clock output | `documented` [3] |
| 12 | Unknown. Possibly a keypad | `documented` [3] |
| 13 | PWM | `documented` [3] |
| 14 | ATA HDD | `documented` [3] |
| 16 to 21 | UART 0 to 5 | `documented` [3] |
| 24 to 29 | SPI 0 to 5 | `documented` [3] |

Three other drivers agree with these positions. Boot ROM code uses bit 1 for the NAND [10]. The 6.61 audio functions use bits 7, 8 and 11 [11]. The uOFW Memory Stick code uses bit 4 [12].

### Memory Stick connection

The driver has functions for two interfaces, N = 0 and N = 1. All facts here are `inferred` from `sysreg.prx` and `mscm.prx` of 1.50.

| Register | Bit | Function |
|---|---|---|
| `0x1C100074` | 4 × N | The start of the driver sets it for interface 0. We do not know its function |
| `0x1C100074` | 1 + 4 × N | We do not know its function. The restart sets it |
| `0x1C100080` | 8 + 8 × N | The state of the stick. 1 is a connected stick. The driver starts a stick only if the bit is 1 |
| `0x1C100080` | 9 + 8 × N and 10 + 8 × N | Two changes of the state. Write 1 to a bit to clear it. They cause [two interrupts](memory-stick.md#interrupts). The order of insertion and removal in these two bits is a `guess` |

The [restart](memory-stick.md#restart) sets the two bits of interface 0 while it stops the clock and the power. Thus they possibly disconnect the interface from its pins, which is a `guess`.

In the emulator, only interface 0 exists. The two bits of interface 0 in `0x1C100074` only keep their values. An insertion sets bits 8 and 9 of `0x1C100080`, and a removal clears bit 8 and sets bit 10. Interrupt 60 is active while bit 9 is 1, and interrupt 61 is active while bit 10 is 1. That each interrupt waits for its own bit is a `guess`, but the 1.50 driver clears the two bits for each interrupt. If the stick is there before the start of the machine, bit 9 is also 1, which is a `guess`. The register accepts only a write that clears the changes of interface 0.

### Clock select

`0x1C100060` selects the source of some clocks.

| Bits | Function | Evidence |
|---|---|---|
| 0 to 15 | Peripheral bus timers 0 to 3. Each one has three bits, at bit 4 × timer | `documented` [3] |
| 16 and 17 | Audio 0 and 1. One bit each. The start of `audio.prx` sets bit 16. The two sources are unknown | `inferred` from `sysreg.prx` and `audio.prx` of 1.50 |
| 18 | Unknown. A 6.61 audio function changes it | `documented` [11] |
| 20 to 22 | LCD controller | `documented` [3] |

`0x1C100068` controls the PLL, which supplies the main clock. The DDR start code writes a value with bit 7 set. `inferred` from [3] Our `guess` is that bit 7 starts the change, and that bits 0 to 3 contain the frequency index. Change the index on a console and measure the frequency to answer this. The meaning of the upper 16 bits is unknown.

These index values have a known frequency. `documented` [6]

| Index | MHz | Index | MHz |
|---|---|---|---|
| 0 | 37 | 8 | 19 |
| 1 | 148 | 9 | 74 |
| 2 | 190 | 10 | 96 |
| 3 | 222 | 11 | 111 |
| 4 | 266 | 12 | 133 |
| 5 | 333 | 13 | 166 |

### PLL multiplier

`0x1C1000FC`. The IPL and `sysreg.prx` of 1.50 calculate the PLL frequency as 37 MHz x the multiplier x a factor. The multiplier is in bits 8 to 15 of this register, and the PLL index selects the factor. `inferred` from the two programs

For example, the factor of index 5 is 1, and the factor of index 0 is 1/9. The table above gives 333 MHz and 37 MHz for them, so the multiplier is 9. The other indexes in the table also agree with 9. `inferred`

The emulator returns 9 in bits 8 to 15. All other bits are 0, which is a `guess`. A write is a fault.

### Memory size and version

`0x1C100040`:

| Bits | Function | Evidence |
|---|---|---|
| 0 and 1 | Main memory size. 0 is 16 MiB, 1 is 32 MiB, 2 is 64 MiB and 3 is 128 MiB | `documented` [1] |
| 2 and 3 | Unknown. The IPL of 6.61 writes 2 for a short time | `inferred` from that IPL at `0x88603C50` |
| 11 | Unknown. Read-only | `documented` [1] |
| 24 to 31 | Version of the CPU chip. Read-only | `documented` [1] |

The 1.50 kernel writes the size at its start, and keeps the other bits. It selects 1 or 2. `inferred` from the kernel code that the 1.50 IPL starts

The emulator always has 32 MiB. It accepts only the size 1, and all other sizes are faults. The size is 1 after power-on, which is a `guess`. A write does not change the version.

Part 3 of the 6.61 IPL uses bits 2 and 3 in this sequence. `inferred` from its code at `0x88603C2C` to `0x88603CC8`

1. It sets bit 1 of `0x1C100078` and bit 13 of `0x1C100050`. It writes 2 to the bits 2 and 3 of `0x1C100040`, and keeps the memory size.
2. It reads 16 bits [at `0x11800000`](#the-chip-at-0x11800000), and compares them with `0x4B54`, `0x4644` and `0x4654`. For the last two, it selects 115,200 baud for the UART at `0x1E4C0000`, and 250,000 baud for all other values.
3. It writes the old values back to the three registers.

Thus the field has no effect on the memory size. Possibly it controls access to a chip on a debug unit, but this is a `guess`. The emulator accepts only 0 and 2, gives the value back for a read, and shows a warning. This is a `guess`.

Drivers call the version the Tachyon version. They move the field right by 8 bits. If the field is 0, they use `0x00100000`. `documented` [3]

| Version | PSP-1000 board | Evidence |
|---|---|---|
| `0x00140000` | TA-079 v1 to v3 | `documented` [3] |
| `0x00200000` | TA-079 v4 and v5 | `documented` [3] |
| `0x00300000` | TA-081 | `documented` [3] |
| `0x00400000` | TA-082 and TA-086 | `documented` [3] |

PSPTEK gives `0x40` in this field for a PSP-1001. `documented` [1] Our own console can have a different value.

iplsdk identifies the model from this version and two versions from syscon. `inferred` from [3] Thus the emulator must use values from the same board.

The emulator uses `0x14`, for the board TA-079 v1. The syscon versions are from the same board, see [syscon.md](syscon.md#emulation). The choice of this board is a `guess`, because we do not know the board of our console. The table of iplsdk has no board with the version 0. `documented` [3], `src/model`

#### The chip at 0x11800000

The IPL of 6.61 is the only program that we know that reads this address. In the memory, the three values that it compares are the ASCII letters `TK`, `DF` and `TF`. They are possibly names of debug units. This is a `guess`.

The emulator gives 0 for this read, and shows a warning. This is a `guess`, because no source gives the value of a normal console. The IPL then selects 250,000 baud for its debug UART, and the value has no other effect. `inferred` from the code at `0x88603C78` to `0x88603CC8`. Each other access to this address is a fault. The module is `crates/psp-core/src/debug_chip.rs`.

### Fuse ID

`0x1C100090` has the low 32 bits, and `0x1C100094` has the high 32 bits. `inferred` from `sysreg.prx` 1.50 at `0x2F0` The number identifies the console, so never commit it. `documented` [6]

The emulator always gives `0x0000123456789ABC`. This number is invented, and it is not the number of a console. The first read gives a warning. The registers are read-only.

- **Sleep.** `power.prx` 1.50 hides the address for the wake-up with the fuse ID, and the IPL calculates the address again. Each value is correct if the two programs read the same one. `inferred` from `power.prx` at `0x1074` and from the 1.50 IPL, part 2, at `0x4000774`
- **Data of a real console.** In the kernel modules of 1.50 that we unpacked, only `power.prx` uses the number. `inferred` from their imports and their code Thus our `guess` is that it has no other effect in 1.50. But other firmware or an image with the data of a real console can need the real number, for example if the firmware encrypts or examines data with it. There is no option for the real number yet.

### Fuse configuration

`0x1C100098`. The programs use two fields to select voltages:

| Bits | Use | Evidence |
|---|---|---|
| 8 to 10 | The voltage of the main memory | `documented` [3] |
| 11 to 13 | The voltage that the IPL sends to syscon for a PSP-1000. It reads this field from chip version `0x14` | `inferred` from the 1.50 IPL |

The emulator returns 0. This is a `guess`, and the value is possibly different for each console. Read the register on a console, but do not commit the value before you know that it does not identify the console.

### Two CPUs

The PSP has a main CPU and a Media Engine CPU. The two CPUs use the registers `0x1C100044` and `0x1C100048` for communication.

- A write of 1 to `0x1C100044` causes an interrupt on the other CPU. `documented` [1] On the main CPU, this is interrupt 31. `documented` [1]
- To lock the semaphore, a CPU writes its bit and reads the register again. The main CPU uses bit 0 and the Media Engine uses bit 1. `inferred` from the 6.61 `lowio.prx`, as [11] describes it
- If the other CPU has the lock, the write has no effect. `inferred` from the same code
- To unlock the semaphore, a CPU writes 0. `inferred` from the same code

The driver stops the Media Engine when it sets reset bit 2 and clears bus clock bit 0. `inferred` from [5] The opposite steps start it. The start code of the Media Engine reads `0x1C100000` first. If the value is not zero, the code jumps to an NMI handler. `inferred` from [5]

### NMI

There are 16 NMIs. The control register of each NMI has this address:

| NMI | Address | Evidence |
|---|---|---|
| 0 to 7 | `0x1C100034` − 4 × number | `documented` [1] |
| 8 | `0x1C100010` | `documented` [1] |
| 9 | `0x1C100014` | `documented` [1] |
| 10 | `0x1C1000A0` | `documented` [1] |
| 11 | `0x1C1000A4` | `documented` [1] |
| 12 | `0x1C10000C` | `documented` [1] |
| 13 | `0x1C100088` | `documented` [1] |
| 14 | `0x1C1000E0` | `documented` [1] |
| 15 | `0x1C1000E4` | `documented` [1] |

No source tells which event causes each NMI. The kernel handler does these steps, which are `inferred` from [13]:

1. Read `0x1C100000`. The number of the lowest bit that is 1 gives the NMI.
2. If the bit is in the upper half, subtract 16 from the number.
3. Read the control register of that NMI. Bit 31 goes to the handler as a parameter.
4. Write the value from step 1 to `0x1C100004`.

Thus `0x1C100000` shows active NMIs, and it is not only a mask. The boot ROM and the Media Engine code also use it to find if an NMI caused the entry. `inferred` from [5] and [10]

Usual interrupts use a different block at `0x1C300000`. The NAND is interrupt 20, KIRK is interrupt 24 and the system registers are interrupt 31. `documented` [1]

### Values after a power-on reset

No source gives these values. The boot ROM clears the reset bits of graphics and KIRK, and enables the clocks that it needs. `inferred` from [10] Thus these devices are possibly in reset, with no clock, after power-on. This is a `guess`. The boot ROM of a PSP-1001 supports it, because it ends these two resets. For a start from the Memory Stick, it also ends the reset of that controller. `inferred` from the [boot ROM of a PSP-1001](boot-rom-psp-1001.md#hardware) Dump all registers in the first code that runs on a console to answer this.

`0x1C100000` must be zero after a power-on reset. If not, the boot ROM does not start the IPL. `inferred` from [10]

### Devices in reset or without a clock

No source tells what a register of a stopped device returns. The emulator must log an access to a device that is in reset or has no bus clock. As a `guess`, the access has no effect. Read a KIRK register with bus clock bit 7 at 0 to answer this.

## Differences between models

- From version `0x00500000`, the chip is in a PSP-2000 or later. `documented` [3]
- Bits 0 and 1 of `0x1C100040` are 1 on a console with 32 MiB. Later models have 64 MiB and can use 2. `documented` [4]

## What we do not emulate

The module is `crates/psp-core/src/system_registers.rs`.

- The reset, clock, I/O enable and GPIO enable registers keep their value, but they have no effect on other devices. A device in reset still operates.
- A write to a bit that has no function on this page is a fault. An unknown register is also a fault.
- The CPU reset is a request that the machine reads. Bit 1 then reads as 0. This is a `guess`.
- A change of the PLL ends immediately, and bit 7 then reads as 0. This is a `guess`.
- The PLL index is 3 after power-on, which is 222 MHz. This is a `guess`. The index and the [clock ratio](clock-ratio.md) give the speed of the main CPU.
- For each index with a frequency in the table, the emulator uses the factor from `sysreg.prx`, for example 4/7 x 333 MHz for index 2. For each other index, the CPU keeps its old speed, and there is a warning.
- The bus always has 111 MHz. Thus each index that is not 3 gives a warning.
- There are no NMIs. `0x1C100000` reads as 0, and a write to `0x1C100004` has no effect. The NMI control registers are faults.
- `0x1C100044` and `0x1C100048` operate as [Two CPUs](#two-cpus) describes. The module is `crates/psp-core/src/cpu_link.rs`. A read of `0x1C100044`, and a different value in one of the two registers, are faults.
- A write of 0 to the semaphore also has no effect if the other CPU has the lock. This is a `guess`.
- The fuse ID is artificial. See [Fuse ID](#fuse-id).
- All registers are 0 after power-on, except the PLL index, the memory size and the version. This is a `guess`. It does not agree with our `guess` that some devices start in reset, but the boot ROM sets the bits that it needs.
- The machine supplies the chip version. See [Memory size and version](#memory-size-and-version).

The emulator must not contain a real fuse ID.

## Open questions

- **Which I/O enable positions are correct?** On a console, clear bit 0 and then bit 1, and read a NAND page after each change.
- **Which reset bits are ATA HDD and USB host?** Log bits 11 to 13 if firmware changes them. The name of the driver function then shows the device.
- **What are the values after power-on?** Dump all registers as early as possible.
- **Does reset bit 1 read as 1 after a CPU reset?** Read it in the first instructions after the reset.
- **Which registers does a CPU reset change?** Dump the block before and after the reset.
- **What is the PLL index after power-on?** In our run, firmware 1.50 does not write it before the VSH starts the system again. Read `0x1C100068` on a console with firmware 1.50.
- **What do the upper 16 bits of `0x1C100068` mean?** The boot ROM examines them. Read the register on a console and after a change of the frequency.
- **Which event causes each NMI?** Enable one NMI at a time on a console.
- **What do bits 2 and 3 of `0x1C100040` do?** Read the register after power-on. Then write 2 to the field, with the clock and the pins of the 6.61 IPL, and compare a read of `0x11800000` before and after it.
- **What does a normal console give at `0x11800000`?** Do the sequence of the 6.61 IPL on a console, and read 16 bits there.
- **What is the version of our PSP-1001?** Read bits 24 to 31 of `0x1C100040`.
- **What do `0x1C10005C` and `0x1C100074` do?** The 1.50 IPL also contains code for `0x5C`. Log the values that the firmware writes, and read the registers on a console.

### Where the sources disagree

| Subject | First value | Second value |
|---|---|---|
| `0x1C100000` | PSPTEK: a mask that enables NMIs [1] | The uOFW kernel handler reads the active NMIs from it [13] |
| Reset, ATA HDD | PSPTEK and the uOFW driver: bit 12 [1] [14] | iplsdk: bit 11 [3] |
| Reset, USB host | PSPTEK and the uOFW driver: bit 13 [1] [14] | iplsdk: bit 12 [3] |
| I/O enable, NAND to audio | PSPTEK: bits 0 to 7 [1] | iplsdk: bits 1 to 8 [3] |
| I/O enable, I2C and SIRCS | PSPTEK: bits 8 and 9 [1] | iplsdk: bits 9 and 10 [3] |
| I/O enable, PWM | PSPTEK: bit 12 [1] | iplsdk: bit 13 [3] |
| I/O enable, UART | PSPTEK: bits 13 to 18 [1] | iplsdk: bits 16 to 21 [3] |
| I/O enable, SPI | PSPTEK: bits 19 to 24 [1] | iplsdk: bits 24 to 29 [3] |
| Device clock 2, LCD controller | iplsdk header: bit 18 [3] | iplsdk function: bit 2 [3] |
| Device clock 2, PWM | iplsdk header: bit 19 [3] | iplsdk function: bit 3 [3] |
| Device clock 2, I2C | iplsdk header: bit 21 [3] | iplsdk function: bit 5 [3] |
| Version when the field is 0 | iplsdk: `0x00100000` [3] | uOFW: `0x10` [15] |

For the I/O enable register, we use the positions of iplsdk. The 1.50 IPL and the boot ROM set bit 1 before they use the NAND, which agrees with iplsdk. `inferred` from the 1.50 IPL and [10]

For the device clock, we use the header. The functions use bits that the same header gives to SPI, and the LCD driver of iplsdk uses the header.

**An error in a source.** uOFW `dmacman.c` changes bits 5 and 6 of `0x1C100000`, `0x1C100010` and `0x1C100080`. These bits are the DMA controllers in the bus clock register. Decimal 80 is `0x50`, so the correct address is probably `0x1C100050`. `inferred` from [16]

## Sources

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), "PSP System Controller" and "PSP Interrupt Management Controller"
2. uOFW, [`src/debug/sysreg.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/debug/sysreg.c)
3. iplsdk, [`src`](https://github.com/DaveeFTW/iplsdk/tree/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src): `sysreg`, `lcdc`, `display`, `emcddr` and `model`
4. uOFW, [`include/common/hardware.h`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/include/common/hardware.h)
5. uOFW, [`src/kd/me_wrapper`](https://github.com/uofw/uofw/tree/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/me_wrapper)
6. uOFW, [`include/lowio_sysreg.h`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/include/lowio_sysreg.h)
7. uOFW, [`src/ipl/ipl.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/ipl/ipl.c)
8. iplsdk, [`src/crt/crt0.S`](https://github.com/DaveeFTW/iplsdk/blob/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src/crt/crt0.S)
9. iplsdk, [`make_ipl.py`](https://github.com/DaveeFTW/iplsdk/blob/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/make_ipl.py). It contains keys. Do not copy them.
10. uOFW, `src/preipl/loader.S` and `src/preipl/payload.S`. The author of our boot ROM must not open them.
11. PPSSPP, [`Core/HLE/sceSysreg.cpp`](https://github.com/hrydgard/ppsspp/blob/96a3b9134c58dc2760afe3b9f7fe12bd8efe0580/Core/HLE/sceSysreg.cpp) and [`Core/HW/MeMMIO.cpp`](https://github.com/hrydgard/ppsspp/blob/96a3b9134c58dc2760afe3b9f7fe12bd8efe0580/Core/HW/MeMMIO.cpp)
12. uOFW, [`src/debug/memstk.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/debug/memstk.c)
13. uOFW, [`src/kd/exceptionman/excep.S`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/exceptionman/excep.S)
14. uOFW, [`src/kd/lowio/sysreg_driver.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/lowio/sysreg_driver.c)
15. uOFW, [`src/reboot/unk.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/reboot/unk.c)
16. uOFW, [`src/kd/dmacman/dmacman.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/dmacman/dmacman.c)
