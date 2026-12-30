# Memory Stick

## Summary

The Memory Stick controller starts at `0x1D200000`. It sends packets to the stick, and it can run a small program that sends many packets. The system registers tell if there is a stick. This page tells how the controller operates. For the stick and its commands, see [memory-stick-media.md](memory-stick-media.md).

All facts on this page are `inferred` from `mscm.prx`, `msstor.prx` and `sysreg.prx` of 1.50, if the text gives no other label. We did not verify them on our console. We found no public document for these registers. Jpcsp [1] agrees with the bits that have its number.

## Registers

All addresses are physical. The names are ours. The registers have 16 bits, if the table gives no other width.

| Address | Name | Function |
|---|---|---|
| `0x1D200000` | Program control | See [Program unit](#program-unit) |
| `0x1D200002` | Program address | The position of the next program word, 0 to 127. It is also the start address of a program |
| `0x1D200004` | Program setup | Bit 0 is a reset. Bit 2 enables the interrupt of the program unit. The start sets bits 2, 3, 4, 6 and 9 |
| `0x1D200008` | Program result | Read only in the driver. See [Program result](#program-result) |
| `0x1D200010` | Counter 0 | The number of sectors in a transfer |
| `0x1D200012`, `0x1D200014`, `0x1D200016` | Counter 1, counter 2 and one more value | Only the programs for the old Memory Stick use them |
| `0x1D200020` | Program word | A write puts one word in the program memory. The address then increases by 1 |
| `0x1D200024` | Port A | The program unit reads and writes its small data here. The driver writes the seven bytes of a command here, one byte at a time |
| `0x1D200028` | Port B | 32 bits. The DMA controller moves the sectors through it |
| `0x1D200030` | Packet | See [Packets](#packets). A write starts the packet |
| `0x1D200034` | FIFO | 32 bits. The data of a packet that the CPU starts |
| `0x1D200038` | Status | See [Status](#status) |
| `0x1D20003C` | Interface control | See [Interface control](#interface-control) |
| `0x1D200040` | DMA request | 32 bits. `0x00010000` and bit N permit DMA for a packet with code N. 0 stops it |

### Status

| Bits | Function | Evidence |
|---|---|---|
| 0 to 3 | The last INT of the stick, in parallel mode. Bit 0 is CMDNAK, bit 1 is BREQ, bit 2 is ERR and bit 3 is CED | `inferred` from the conversion to the INT byte in `mscm.prx` |
| 5 | The driver waits for 1 before it starts a packet. The boot ROM does not wait for it | Function unknown. The boot ROM is `inferred` from the [boot ROM of a PSP-1001](boot-rom-psp-1001.md#ipl-from-the-memory-stick) |
| 8 | The stick did not answer in time. The error is `0x80220089` | `inferred`, and Jpcsp [1] |
| 9 | The CRC of a packet is incorrect. The error is `0x80220088`, and the driver tries five more times | `inferred`, and Jpcsp [1] |
| 12 | The packet is complete, and the controller is ready | `inferred`, and Jpcsp [1] |
| 13 | The stick has an INT | `inferred` from the wait after a command |
| 14 | The FIFO is ready. The driver examines it one time for 8 bytes. The boot ROM examines it before each word, so it stays 1 for the second word | `inferred`, and Jpcsp [1]. The second word is `inferred` from the [boot ROM of a PSP-1001](boot-rom-psp-1001.md#ipl-from-the-memory-stick) |

### Interface control

| Bits | Function | Evidence |
|---|---|---|
| 0 to 2 | One field. The start writes 7. The driver writes 0 for a short time while it wakes an old stick | Function unknown |
| 4 | The driver sets it for serial mode and clears it for parallel mode | Function unknown |
| 11 | A write of 1 clears the interrupt of the interface | `inferred`, and Jpcsp [1] |
| 13 | Enables the interrupt of the interface | `inferred` |
| 14 | 1 is serial mode, 0 is parallel mode with four data lines | `inferred` from the order of the mode change |
| 15 | Reset | `inferred`, and Jpcsp [1] |

### Interface 1

The WLAN chip has a second interface of this type, at `0x1D300000`. `wlan.prx` 1.50 has the addresses of its registers, and the offsets are the same as for the stick. `inferred` from `wlan.prx` at `0x69B0`

After a sleep, the driver sets these bits. `inferred` from `wlan.prx` at `0x7038` We do not know the function of bit 5 in the two registers.

| Address | Bits |
|---|---|
| `0x1D30003C` | 5 and 13 |
| `0x1D300040` | 5, 10 and 16 |

## Behavior

### Packets

A packet is a "transfer protocol command" (TPC). Bits 12 to 15 are its code, and bits 0 to 9 are the number of bytes. The codes are in [memory-stick-media.md](memory-stick-media.md#packets).

1. The driver waits until bits 12 and 5 of the status are 1.
2. It writes the packet register.
3. It moves the data through the FIFO, or through a DMA channel. The CPU always moves 8 bytes: it waits for bit 14 of the status, and then uses two words. The first byte is in bits 0 to 7.
4. It waits until bit 12 of the status is 1. Then it examines bits 8 and 9.

### Program unit

The controller has a memory for 128 program words of 16 bits. The driver writes a program, sets the start address, and sets bit 0 of the control register. The program then sends the packets without the CPU.

| Bit of `0x1D200000` | Function |
|---|---|
| 0 | A write of 1 starts the program. It is 1 while the program runs |
| 2 | The interrupt of the program unit is active |
| 3 | A write of 1 clears this interrupt |
| 4 to 7 | `msstor` writes `0xE0` before it reads sectors and `0x90` before it writes sectors. We do not know the function of each bit |

The driver does not start a program while bit 0 of `0x1D200004` is 1.

#### Instructions

We found no document about these instructions. We inferred them from `msstor.prx` of 1.50, which has nine programs. The programs in 1.00 are the same.

The table explains each word of five programs: the three for a Memory Stick PRO, and two for an old stick. Each jump in these five goes to the start of an instruction. The other four are for an old stick, and they have words that we do not know: `0x4500`, `0x6450`, `0x6457`, `0x61BC`, `0x89B4`, `0x8BB4` and `0xA20D`.

We ran the read and write programs in a small model. It gives the correct packets, and it ends with the error numbers that the driver expects. This shows only that the model agrees with the driver.

| Word | Function |
|---|---|
| `001n nnss xxxx xxxx`, packet | Send a packet. `nnn` is the number of words that follow. The first one is the packet, in the format of `0x1D200030`. If bit 10 of the packet is 1, its data goes through port A or B. If more words follow, they are the data, with the first byte in bits 8 to 15 |
| `0x41B4` | Wait for the packet. Put the received byte in bits 8 to 15 of the compare value |
| `0x89B8`, value, mask | Wait for the INT. Put bits 0 to 3 of the status in the compare value. Then compare |
| `0x8900`, value, mask | Compare again, without a wait |
| `0x88B4` and `0x8800`, value, mask | The same two operations, for the received data |
| `0x8460`, value | Decrease counter 0 by 1, and compare it with the value |
| `0x8560`, value | The same operation for counter 1 |
| `0x8640`, value | Increase counter 2 by 1, and compare it with the value |
| `1010 0000 1ooo oooo` | Jump if the last compare was equal |
| `1010 0001 1ooo oooo` | Jump if the last compare was not equal |
| `1010 0010 1ooo oooo` | Jump always |
| `0x03NN` | Unknown. Possibly the time limit for the next wait. The programs use 2, 8, and 9, with 9 for a stick that sleeps |
| `0x000N` | Stop with result N |

- A bit that is 1 in the mask has no effect on the compare.
- The offset `o` has seven bits and a sign. The position of the jump word is its base.
- `ss` in the packet word is the source of the data. 3 is a port. 0 is probably the program and 1 is probably the counters, which is a `guess`.
- If the data goes through a port, bit 7 of the packet word selects port B. In all nine programs, the commands and the extra data of an old stick have 0 there, and the sectors have 1. Without a port, we do not know its function.
- We do not know bits 0 to 6 of the packet word. The five programs use only `0x21`, `0x22` and `0x24`. We also do not know which bits of a wait word select the event.

#### Program result

| Bits of `0x1D200008` | Function |
|---|---|
| 0 to 3 | The result of the stop instruction |
| 5 | The time limit of the program |
| 6 | The program stopped with a stop instruction |
| 7 | A packet had an error. Bits 8 and 9 of the status tell which one |
| 4, 8 and 9 | Unknown. The driver makes an event from each one |

The programs for a Memory Stick PRO use these results:

| Result | Cause |
|---|---|
| 0 | Success |
| 1 | The stick gave an INT with no known bit |
| 5 | CMDNAK, the stick refused the command |
| 6 | ERR, the operation had an error |
| 13 | ERR and CMDNAK during a write. The driver then sees the stick as protected |

### DMA

The driver uses the [DMA controller](dma-controller.md) for sectors. One transfer has a maximum of `0x43BC0` bytes, in items of `0xFF0` words.

| Direction | Configuration | Control, before the size |
|---|---|---|
| Stick to memory | `0x0100D001` and N × 2 | `0x08480000` and the burst size |
| Memory to stick | `0x0100C801` and N × 64 | `0x04480000` and the burst size |

N is the number of the device. It is 0 for port A and 1 for port B and for the FIFO. Interface 1 adds 3.

For a packet through the FIFO, the driver writes the code of the packet to `0x1D200040`. For port B, it does not write to this register. `inferred` from `mscm.prx` 1.50

### Interrupts

| Number | Cause |
|---|---|
| 7 | The controller of interface 0: a packet, an INT of the stick, or the end of a program |
| 8 | The same, for interface 1 |
| 60 | A stick was inserted in interface 0 |
| 61 | A stick was removed from interface 0 |
| 62 and 63 | The same two changes, for interface 1 |

The handler of interrupt 7 reads the status and the program result. It then clears the interrupt with bit 3 of `0x1D200000` or bit 11 of `0x1D20003C`. The handlers of 60 and 61 clear the two changes in the [system registers](sysreg.md#memory-stick-connection).

### Connection

The system registers have the state of the stick. See [sysreg.md](sysreg.md#memory-stick-connection). `mscm` uses no GPIO pin for this. Syscon has its own bit for a stick, but `mscm` does not read it for the connection. See [syscon.md](syscon.md).

`mscm` reads the state at the start and again after each change. After an insertion, it starts the power of the stick through [syscon](syscon.md#switches), waits 20 ms, and reads the state again.

### Start

1. The driver clears the changes of the stick in `0x1C100080`.
2. It sets bit 0 of `0x1C100074`.
3. It sets bit 15 of the control register and waits until the bit is 0. Then it writes 7 to bits 0 to 2 and sets bit 13.
4. It sets bit 0 of the register at `0x04` and waits until the bit is 0. Then it sets the bits of `0x025C`.
5. It reads the state of the stick.

Each wait has a time limit. If the bit stays 1, the driver returns the error `0x80220087`.

The boot ROM only sets bit 15 of the control register and waits. Thus bits 0 to 2 and 13 are not necessary for serial mode. `inferred` from the [boot ROM of a PSP-1001](boot-rom-psp-1001.md#ipl-from-the-memory-stick)

### Restart

The VSH can start the system again. For example, it does this after it repairs the settings. `mscm` then stops the controller. The function starts at `0x0ADC`, and it does not examine if there is a stick:

1. It stops its DMA operations, if there are any.
2. It reads bit 0 of `0x1D200000`. If no program runs, it reads bit 8 of `0x1D200038` for an error. It ignores the result.
3. It writes 0 to `0x1D200040`.
4. It resets the interface through the [system registers](sysreg.md), sets its two [connection bits](sysreg.md#memory-stick-connection), and stops its clocks. If syscon tells that the stick has power, it stops the power.

## Emulation

The module is `crates/psp-core/src/memory_stick.rs`. Its parts are in `crates/psp-core/src/memory_stick/`.

- The program inserts an [image of a stick](../formats/stick-image.md) before the first step. `--remove-memory-stick` removes it at the start of a frame and inserts it again. A stick that comes back has its first registers. The power switch of syscon does not change. For the stick, see [memory-stick-media.md](memory-stick-media.md#emulation).
- A reset is complete immediately. It makes `0x1D200004` 0 and `0x1D20003C` `0x4000`, which is serial mode. A reset of the interface also ends the packet and its interrupt. The driver sets only bits 0 to 2 and 13 after the reset, and then talks to a new stick, which has serial mode. Thus the value of bit 14 is `inferred` from `mscm.prx` 1.50 at `0x42B0`. All other facts here are a `guess`.
- The other bits of `0x1D200004` and bits 0 to 2 and 4 of `0x1D20003C` only keep their values.
- At the start of the machine, each register has its value after a reset, and bits 5 and 12 of the status are 1. This is a `guess`.
- Bit 5 of the status is always 1, because we do not know its function.
- The stick answers only while it has power. At the start of the machine it has none, which is a `guess`. The [service mode](syscon.md#service-mode) is different: the stick has power at the start. The reason is this: the boot ROM uses the stick, but it does not ask syscon for power. `inferred` from the [boot ROM of a PSP-1001](boot-rom-psp-1001.md#ipl-from-the-memory-stick) When syscon stops the power, the stick loses its registers and its command. Then it has serial mode again. The 1.50 driver needs this after a restart, because it starts with serial mode.
- A packet needs no time. Without a stick, a packet ends with bit 8 of the status. A packet to the stick first waits for all its data. This is a `guess`.
- If bit 14 of `0x1D20003C` does not agree with the mode of the stick, a packet is a fault. A console possibly gives an error bit.
- While a packet has data, bit 14 of the status is 1 and bit 12 is 0. A packet from the stick is complete after the CPU reads all its data. That bit 12 waits for the CPU is a `guess`.
- The bytes in the FIFO after the end of a packet from the stick are 0. This is a `guess`.
- Bit 13 of the status is 1 while the INT register of the stick is not 0. Bits 0 to 3 are always 0 in serial mode. This is a `guess`.
- There is never a CRC error.
- The end of a packet sets the interrupt. Bit 13 of `0x1D20003C` lets it go to line 7. The interrupt also waits while this bit is 0, which is a `guess`.
- Bit 11 of `0x1D20003C` is always 0 for a read. This is a `guess`.
- `0x1D200040` accepts 0, or `0x00010000` and the bit of one known packet. While this packet has data, the FIFO requests DMA. A reset of the interface makes the register 0, which is a `guess`.
- Port B requests DMA while a program waits for it. It does not need `0x1D200040`.
- Only device 1 exists. Device 0 is for the old stick.
- These are faults: an unknown register or bit, an unknown packet code, a packet with no data, a packet during a different one, and data that no packet needs. An access that does not have the width of its register is also a fault.

### Program unit in the emulator

The module is `crates/psp-core/src/memory_stick/program.rs`. It runs the [instructions](#instructions) that the table explains, and each other word is a fault that shows the word. It does not know the programs of the driver.

We ran the read and write programs of 1.50 on this code, with a test storage. They moved the correct sectors, and gave the results 0, 5, 6 and 13 of the [table](#program-result). In that trial, the CPU moved the words. The complete driver also runs, see [memory-stick-media.md](memory-stick-media.md#trial-with-firmware-150).

- A program needs no time. The write of the start bit runs it until it stops or until it needs data from a port. The next access to this port continues it. This is a `guess`.
- A packet through port B is complete after the last word moves. A packet through port A is complete after its last byte comes.
- `0x03NN` has no effect, because no operation needs time. Bits 4 to 7 of `0x1D200000` only keep their values.
- A wait for an INT is a fault if the stick gives none. A console waits for a time that we do not know.
- Without an answer from the stick, the program stops with bit 7 of the result and bit 8 of the status. Bit 6 and the four low bits are then 0. This is a `guess`.
- If the stick goes away during a program, the present packet still takes or gives its words. Then the program stops in the same way as without an answer. If it waits for an INT, this is a fault. That a console ends a program in this way is a `guess`.
- The end of a program sets the interrupt of the program unit, but not the interrupt of the interface. This is a `guess`.
- A reset makes the memory, the counters and the ports 0. After word 127, the program address continues at 0. Each of these facts is a `guess`.
- Port A keeps a maximum of 8 bytes. This is a `guess`.
- These are also faults: a program that continues after word 127, and 65,536 instructions without a stop or a wait. While a program runs, a write to its registers or to the packet register is a fault.
- A packet from the stick through port A is a fault, because only the programs for an old stick use it.

### Interface 1 in the emulator

The module is `interface_1.rs`. There is no WLAN chip, so the chip gives no interrupt. The two registers keep the bits of the table in [Interface 1](#interface-1), and they are 0 at the start, which is a `guess`. All other bits and registers are faults, thus a program that starts to use the WLAN stops the machine.

## Open questions

- **What is `0x1D200038` with no stick?** Read it on a console after the start, with and without a stick.
- **How does a packet end with no stick?** Send one packet in each direction on a console. Read the status until it does not change.
- **What does a reset do to the other bits?** Read `0x1D200004` and `0x1D20003C` on a console, before and after each reset.
- **How long is a reset?** Measure the time on a console until the bit is 0.
- **Are the instructions of the program unit correct?** Run small programs on a console. Read the result, the counters and the program address after each one.
- **What do bits 4 to 7 of `0x1D200000` do?** Run the read program on a console with each bit at 0.
- **What does `0x03NN` do?** Measure the time until bit 5 of the result is 1, for different numbers.
- **Does the program memory have a different size?** The driver has a limit of 128 words. Write word 128 on a console and read word 0 through a program.
- **Do the later versions use the same programs?** We examined only 1.00 and 1.50. Compare `msstor.prx` of 2.71, 3.52, 5.50 and 6.61.

## Sources

1. [Jpcsp, `MMIOHandlerBaseMemoryStick.java`](https://github.com/jpcsp/jpcsp/blob/00ac4d6daedd89c0492093ae83fb0d3d819af414/src/jpcsp/memory/mmio/MMIOHandlerBaseMemoryStick.java). It is an emulator, so it is weak evidence for hardware.
