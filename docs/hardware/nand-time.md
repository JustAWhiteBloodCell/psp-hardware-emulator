# Measurement of the NAND time

## Summary

This page is a proposal for a small program that measures how long the [NAND](nand.md) needs to read a page. **The program does not exist yet, and nobody did this test.**

The first start of firmware 1.52 needs a NAND that is not too fast. See [Time in the drivers](nand.md#time-in-the-drivers). The numbers that we have are for a different chip.

## Safety rules

- The program only reads the chip. It contains no command to write or erase: not `0x60`, `0x80`, `0x10` or `0xD0`, and not `0x303` in the DMA control register.
- It never permits writes. If bit 7 of the status register shows at the start that writes are possible, the program ends.
- It reads only the first 64 blocks of the flash file system, from page 2048. These blocks have the files of the firmware. The program never reads the ID storage, the IPL area or the settings.
- It does not save or show the data that it reads, and also no checksum. The output has only times, counts and the values of the control, status and interrupt registers and of `0x1D101200`.
- It does not change `0x1D101200` or a clock.
- Each wait has a limit of 10 ms, and the full program has a limit of 60 s. After a limit, it restores the registers, releases the driver and ends.

These rules make a change of the flash improbable. They do not make it impossible, because a program in kernel mode can have an error. Thus the program must first run in the emulator, with a test that finds no change in the NAND.

## Method

The program is a kernel module for custom firmware 6.60. It takes the lock of the NAND driver, so no other thread uses the chip.

| Part | What it does | What it answers |
|---|---|---|
| 1 | Reads 2048 pages with the function of the driver, 32 pages in each call | The usual speed, with the work of the driver |
| 2 | Reads 1024 pages with the registers. It stops the interrupts of the CPU for one page only, and reads the Count register until bit 0 of the DMA control is 0 | The time of one transfer |
| 3 | As part 2, but it also examines bit 0 of the status register in the same loop | Whether the chip is busy during a transfer, and for how long |
| 4 | Sends the command `0x50` for 1024 pages, and measures the first read of the serial data and the three that follow | How long the controller holds the CPU |
| 5 | Compares the Count register with the system timer for one second | The number of counts for each microsecond |

Before part 2, the program stops the two interrupts of the controller. After part 4, it clears their events and restores the initial values.

For each part, the output gives the minimum, the median and the maximum, and a table with the number of results for each microsecond.

## How to use the result

| Result of part 2 | Conclusion |
|---|---|
| 30 to 45 µs | The numbers of the data sheet are good for the PSP |
| Longer | The controller is slower than the chip. Use the measured value |
| Shorter | The chip is different from the K9F5608U0C. Use the measured value |

The result is `verified` only for a PSP-1001 with this chip. The test does not measure a write or an erase, because these change the flash. Their times stay a `guess`.

## Before the owner starts it

1. Charge the battery and connect the charger.
2. Start the program with PSPLINK. It ends by itself.
3. Do not use the power switch while it runs. The lock of the driver possibly stops the sleep mode.

## Open questions

- **Which functions of the 6.60 driver can a module use?** The numbers of the functions can be different in each firmware. Examine this before you write the program.
- **Is the time of the first page in a block different?** Compare it with the other pages in part 2.
- **Does the CPU clock change the time?** Do the test a second time with a different clock. This is not a part of the first test.

## Sources

This page is a proposal, so it has no results. The numbers for the comparison come from the data sheet of the K9F5608U0C and from the driver. The page about the [NAND](nand.md#sources) gives these sources.
