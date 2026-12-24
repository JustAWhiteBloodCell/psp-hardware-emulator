# UMD drive

## Summary

A controller connects the CPU and the UMD drive. Its registers start at `0x1DF00000`. A separate ATA controller at `0x1D600000` connects the chip of the drive, which is called Lepton. This page tells what the driver uses when there is no disc. We did not verify these facts on our console.

All facts on this page are `inferred` from `umdman.prx` and `ata.prx` of 1.50, if the row gives no other label.

## Registers

All addresses are physical.

### UMD controller

| Offset | Name | Access | Function |
|---|---|---|---|
| `0x00` | Unknown | R | The driver has a function that reads it. The start does not use it |
| `0x08` | Reset | R/W | If it is 0, the driver writes 1 to bit 0. The name is a `guess` |
| `0x10` | Command | R/W | Bits 0 to 3 are the command, from 1 to 12. Bit 8 is 1 in each write, and probably starts the command |
| `0x14` | Cancel | R/W | The driver writes 1 to bit 0 to stop a command, and then waits until the register is 0 |
| `0x18` | Mode | R/W | If bits 0 to 8 are `0x111`, the driver uses a second mode. If bit 4 is 0, it uses the usual mode |
| `0x1C` | State | R | Bit 0 is 1 while a command is active. If the register is not 0 at the start, the driver does not send command 11 |
| `0x20` | Active interrupts | R | See [Interrupts](#interrupts) |
| `0x24` | Clear interrupts | W | 1 clears the interrupt |
| `0x28` | Enable interrupts | R/W | 1 enables the interrupt |
| `0x2C` | Disable interrupts | W | 1 disables the interrupt |
| `0x30` | Error | R | The result of a command. 0 is no error. The driver knows the errors 1 to 13 |
| `0x38` | Unknown | R/W | The driver sets bit 2 after command 11 |
| `0x40` to `0x5C` | Output buffers | W | Four pairs of a physical address and a length |
| `0x60` to `0x8C` | Input buffers | W | Six pairs of a physical address and a length |
| `0x90` | Size | R | The driver uses it to calculate a time limit for command 10 |

The directions of the buffers are a `guess`. Before command 1, the driver puts data in the memory of the input buffers, and the memory of the output buffers contains zeros.

The driver reads `0x24` and `0x2C` before it writes them, and adds one bit to the value.

### ATA controller

`0x1D600000` contains the identity of the controller. The driver continues only if the value is `0x00010033`.

The start of the driver writes each of these registers with one constant value. We do not know their functions.

| Address | Value |
|---|---|
| `0x1D600004` | `0x04028002` |
| `0x1D600010` | 1. A later function reads this register to find if the controller operates |
| `0x1D600014` | `0x01050A01` |
| `0x1D60001C` | `0x00020A0C` |
| `0x1D600034` | 0. The driver reads it first |
| `0x1D600044` | `0xFECC0000` |

### ATA drive

The registers of the drive start at `0x1D700000`. They have the sequence of a usual ATA drive. All have 8 bits, but the data register has 16.

| Offset | Function |
|---|---|
| `0x00` | Data |
| `0x01` | Error or features |
| `0x02` to `0x05` | Parameters of a command. During a packet, bits 0 and 1 of `0x02` show the phase. See [Packets](#packets). After a reset, the driver continues only if they contain `0x01`, `0x01`, `0x14` and `0xEB`, which is the signature of an ATAPI drive |
| `0x06` | Drive selection. Bit 4 is the number of the drive |
| `0x07` | Status or command. Bit 7 is 1 while the drive is busy. Bit 0 is an error |
| `0x08` | Unknown. The driver writes 0 after it sent the 12 bytes of a packet |
| `0x0E` | Alternate status, with the bits of `0x07`, or device control |

## Behavior

### Interrupts

The UMD controller uses interrupt 6. The handler reads `0x20`. For each active bit it disables the interrupt, calls a second handler and clears the interrupt.

| Bit of `0x20` | Second handler | Effect in the driver |
|---|---|---|
| 0 | 1 | A command ended with no error. The waiting thread continues |
| 1 | 2 | The waiting thread continues, as for bit 0 |
| 4 to 7 | 3 to 6 | The driver sets a different flag for each bit |
| 16 to 19 | 7 | An error. The driver reads `0x30`. For the errors 6 and 7 it sends command 12, and then the waiting thread continues |

The handler does not examine the mode register `0x18`.

### Commands

| Command | When the driver sends it | What the driver does after it |
|---|---|---|
| 11 | At the start, after the reset | It does not wait. It reads `0x20` and `0x30` |
| 1 | After command 11. The two buffer tables have a first length of 28 bytes, and all other lengths are 0 | It waits for bit 0, 1 or 16 to 19 of `0x20`, with no time limit. Then it reads `0x30` |
| 2 | When Lepton operates, if the state is less than 17 | It waits for the same bits, with a time limit |
| 3, 4, 5, 8, 9, 10 | Not in a start with no disc | |

If command 1 gives no interrupt, its thread waits forever and the kernel does not load the next modules.

We do not know the work of the commands. The bits of `0x30` and the input data make us think that they authenticate the drive. This is a `guess`.

### Start

1. The driver sets bit 0 of `0x08`.
2. It enables the interrupts and sends command 11.
3. It sets bit 2 of `0x38`, writes the buffers and sends command 1.
4. It waits until GPIO pin 24 is 1. The names in the driver call this signal "LeptonAlive". It reads the pin about 1,000,000,000 times before it stops with an error.
5. It sends command 2.
6. It starts the ATA controller.
7. It waits until the drive is not busy, and reads the identity and the signature.

If the ID storage has the leaf `0x102`, the driver reads it and sends the packet INQUIRY. It does this also if there is no disc.

### Packets

The start uses only this packet. The driver polls the status registers, and switches the interrupt of the drive off.

1. The driver writes `0x0A` to `0x0E`, 0 to `0x01` to `0x04` and to `0x06`, `0x40` to `0x05`, and the packet command `0xA0` to `0x07`.
2. It waits until the drive asks for the packet. Then it writes 12 bytes to the data register, with 16 bits for each access, and 0 to `0x08`.
3. It waits until the drive has data, and reads it with 16 bits for each access.
4. It waits for the end.

| Phase | `0x02` | Status |
|---|---|---|
| The drive waits for the packet | 1 | Bit 3 is 1 |
| The drive sends data | 2 | Bit 3 is 1 |
| End | 3 | Bit 3 is 0 |

Linux gives the same functions to these bits, and to bit 6 of the status, which is 1 when the drive is ready. `documented` [1]

### INQUIRY

The packet is `0x12` with a length of 56 bytes. The driver keeps only the bytes 36 to 55. A later function compares the bytes 36 to 40 with the text `1.090`. If they are equal, it sends one more command to the drive. If they are different, it does nothing. Thus these bytes are probably the version of the drive, which is a `guess`. The driver ignores all other bytes.

### No disc

GPIO pin 26 shows if there is a disc. The names in the driver call this signal "UMDDetect". If the pin is 0, the driver reports that there is no disc. If it is 1, the driver starts the disc. The start of the kernel is the same for the two values, up to the driver of the Memory Stick.

## Emulation

The modules are `umd.rs`, `ata.rs` and `ata_drive.rs` in `crates/psp-core/src/`.

- There is no disc, so GPIO pin 26 is always 0.
- Pin 24 is 1 while syscon gives power to Lepton. On a console, the chip probably needs some time first. This is a `guess`.
- The commands 1 and 2 end immediately with no error and with bit 0 of `0x20`. Command 11 gives no interrupt. These results are a `guess`.
- The three commands do no work, so the output buffers do not change. Each of these commands gives a warning, which the program shows at the end.
- All other commands are faults.
- The mode and the state are always 0. This is a `guess`.
- `0x24` and `0x2C` read as 0. This is a `guess`.
- Each register is 0 at the start. This is a `guess`.
- The drive has its signature and is never busy. Before the first packet, all its status bits are 0. This is a `guess`, because a usual drive also shows that it is ready.
- The drive accepts only the packet INQUIRY. Its answer is a `guess` and gives a warning: byte 0 is 5, which is the type of an optical drive in Linux [2], and all other bytes are 0. The driver accepts this answer.
- Each other packet, and each other value in a register, is a fault.
- A write of an unknown bit is a fault. For the ATA controller, each value that is not on this page is a fault.

A disc needs more packets of the ATA drive, the commands for its data and a source of sectors. These parts do not exist yet.

## Open questions

- **What do the commands 1, 2 and 11 calculate?** Dump the output buffers on a console after each command.
- **Does command 11 give an interrupt?** Read `0x20` on a console some time after the command.
- **What are the mode and the state after each command?** Read `0x18` and `0x1C` on a console, with and without a disc.
- **How long after the power does pin 24 change?** Measure the time on a console.
- **What does the drive answer to INQUIRY?** Send the packet on a console with no disc, and read the 56 bytes. Do not commit them if they identify the console.
- **What is the status of the drive with no disc?** Read `0x1D700007` on a console after the start.
- **What do the ATA registers do?** Read them on a console before and after the start of `umdman`.

## Sources

1. Linux 6.12, [`include/linux/ata.h`](https://github.com/torvalds/linux/blob/v6.12/include/linux/ata.h)
2. Linux 6.12, [`include/scsi/scsi_proto.h`](https://github.com/torvalds/linux/blob/v6.12/include/scsi/scsi_proto.h)
