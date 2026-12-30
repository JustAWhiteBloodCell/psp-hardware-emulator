# UMD drive

## Summary

A controller connects the CPU and the UMD drive. Its registers start at `0x1DF00000`. A separate ATA controller at `0x1D600000` connects the chip of the drive, which is called Lepton. This page tells how the driver starts with no disc, and how it finds, authenticates and reads a disc. We did not verify these facts on our console.

All facts on this page are `inferred` from `umdman.prx` and `ata.prx` of 1.50, if the row gives no other label.

## Registers

All addresses are physical.

### UMD controller

| Offset | Name | Access | Function |
|---|---|---|---|
| `0x00` | Unknown | R | The driver has a function that reads it. The start does not use it |
| `0x08` | Reset | R/W | If it is 0, the driver writes 1 to bit 0. The name is a `guess` |
| `0x10` | Command | R/W | Bits 0 to 3 are the command, from 1 to 12. Bit 8 is 1 in each write, and probably starts the command |
| `0x14` | Cancel | R/W | The driver writes 1 to bit 0 to stop an active command, and then waits until the register is 0. It also reads it when no command is active |
| `0x18` | Mode | R/W | If bits 0 to 8 are `0x111`, the driver uses a second mode. If bit 4 is 0, it uses the usual mode |
| `0x1C` | State | R | Bit 0 is 1 while a command is active. If the register is not 0 at the start, the driver does not send command 11 |
| `0x20` | Active interrupts | R | See [Interrupts](#interrupts) |
| `0x24` | Clear interrupts | W | 1 clears the interrupt |
| `0x28` | Enable interrupts | R/W | 1 enables the interrupt |
| `0x2C` | Disable interrupts | W | 1 disables the interrupt |
| `0x30` | Error | R | The result of a command. 0 is no error. The driver knows the errors 1 to 13. See [Refusal](#refusal) |
| `0x38` | Unknown | R/W | The driver sets bit 2 after command 11 |
| `0x40` to `0x5C` | Output buffers | W | Four pairs of a physical address and a length |
| `0x60` to `0x8C` | Input buffers | W | Six pairs of a physical address and a length |
| `0x90` | Size | R/W | The size that the drive sends for commands 8 and 10. The driver also uses it for the time limit of command 10 |
| `0x94` | Unknown | W | The driver writes 1 before commands 8 and 10. Possibly it connects the data of the drive to the controller, which is a `guess` |

Commands 8 and 10 write to the output buffers. Command 9 reads the input buffers.

The driver reads `0x24` and `0x2C` before it writes them, and adds one bit to the value.

### ATA controller

`0x1D600000` contains the identity of the controller. The driver continues only if the value is `0x00010033`.

The driver writes each of these registers with one constant value, except `0x1D600010`. It writes `0x38` and `0x40` before the commands 8 and 10, and the others at the start. We do not know their functions.

| Address | Value |
|---|---|
| `0x1D600004` | `0x04028002` |
| `0x1D600010` | 1 at the start, and 0 before a sleep. A later function reads this register to find if the controller operates |
| `0x1D600014` | `0x01050A01` |
| `0x1D60001C` | `0x00020A0C` |
| `0x1D600034` | 0. The driver reads it first |
| `0x1D600038` | `0x00010100` |
| `0x1D600040` | 1 in bit 0. The driver reads the register first, and does not write it if bit 1 is 1. Possibly bit 0 starts a transfer and bit 1 shows that it is active, which is a `guess` |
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
| 3, 4, 5, 8, 9 | When there is a disc. See [Authentication](#authentication) | It waits for the same bits, with a time limit |
| 10 | To read sectors. See [Sectors](#sectors) | It waits for the same bits, with a time limit that depends on the size |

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

A start with no disc uses only the packet INQUIRY. This is the sequence of a packet with data. The driver polls the status registers, and switches the interrupt of the drive off.

1. The driver writes `0x0A` to `0x0E`, 0 to `0x01` to `0x04` and to `0x06`, `0x40` to `0x05`, and the packet command `0xA0` to `0x07`.
   The two registers `0x04` and `0x05` are the number of bytes in a transfer for a packet. `documented` [1] 1.50 gives `0x4000`. For its reads of sectors, 2.50 gives `0x8000`. `inferred` from `umdman` of 2.50 at `0x880F2434` in the RAM. The emulator ignores this number, because each answer to the CPU is much smaller.
2. It waits until the drive asks for the packet. Then it writes 12 bytes to the data register, with 16 bits for each access, and 0 to `0x08`.
3. It waits until the drive has data, and reads it with 16 bits for each access.
4. It waits for the end.

| Phase | `0x02` | Status |
|---|---|---|
| The drive waits for the packet | 1 | Bit 3 is 1 |
| The drive sends data | 2 | Bit 3 is 1 |
| End | 3 | Bit 3 is 0 |

Linux gives the same functions to these bits, and to bit 6 of the status, which is 1 when the drive is ready. `documented` [1]

### Software reset

When the VSH starts the system again, the driver resets the drive:

1. It writes 4 to `0x0E`. Bit 2 is the software reset of an ATA drive. `documented` [1]
2. It waits in a loop of 6,000 turns, and writes 0 to `0x0E`.
3. It waits in a loop of 200,000 turns. Then it waits until the drive is not busy.
4. It sends TEST UNIT READY and REQUEST SENSE. It repeats this until the drive reports key 2, code `0x3A` and qualifier 2, which means that there is no disc. If the drive is ready, the driver asks again. It stops after 10 seconds, and the restart waits for all this time. `inferred` from `umdman.prx` 1.50 at `0xcd98`

### Disc power

The driver uses GPIO pin 25 as an output:

- It sets the pin to 1 before it starts a disc. Then it waits for 10 ms and sends TEST UNIT READY. `inferred` from `umdman.prx` 1.50 at `0xcaac`
- It sets the pin to 0 before the [software reset](#software-reset) of a restart. After this reset, it waits until the drive reports that there is no disc, also if there is one. `inferred` from the pins and packets of a start with a disc

Thus the drive finds a disc only while the pin is 1. We do not know the function of the pin on the board. That it is a switch for the power of the disc motor or of the laser is a `guess`. To get the answer, measure the pin and the voltage of the drive on a console.

### Sleep of the drive

If the drive operates when the console goes to sleep, the driver of 1.50 first makes the drive sleep:

1. It sends the packet `0x4A` with `0x01` in byte 1, 4 in byte 4 and 8 in byte 8. Linux calls it GET EVENT STATUS NOTIFICATION. `documented` [5] The bit in byte 4 selects the power events. This function of the bit is a `guess` from the values that follow.
2. It reads 8 bytes. Byte 5 is the state: the driver accepts 1 to 4, and continues.
3. It sends the packet `0x1B` with `0x01` in byte 1 and `0x50` in byte 4. Linux calls it START STOP UNIT. `documented` [5]
4. It sends packet `0x4A` again until bits 0 to 3 of byte 4 are 1 and byte 5 is 4 or 5.
5. It waits until GPIO pin 24 is 0.

All steps are `inferred` from `umdman.prx` 1.50 at `0x9250` and `0x9628`. In our runs, the driver did this only in the second sleep, and not in the first sleep after a cold start.

### Errors

If a packet has an error, bit 0 of the status is 1 at its end. Bits 4 to 7 of `0x01` are then the sense key. `documented` [6] The packet REQUEST SENSE gives the sense key in byte 2 and the sense code in byte 12. See [Refusal](#refusal) for the values that the driver knows.

### INQUIRY

The packet is `0x12` with a length of 56 bytes. The driver keeps only the bytes 36 to 55. A later function compares the bytes 36 to 40 with the text `1.090`. If they are equal, it sends one more command to the drive. If they are different, it does nothing. Thus these bytes are probably the version of the drive, which is a `guess`. The driver ignores all other bytes.

### No disc

GPIO pin 26 shows if there is a disc. The names in the driver call this signal "UMDDetect". If the pin is 0, the driver reports that there is no disc. If it is 1, the driver starts the disc. The start of the kernel is the same for the two values, up to the driver of the Memory Stick.

### Removal

The driver sees an insertion and a removal through the same interrupt:

1. It registers a handler for pin 26 of the GPIO interrupt 4. `inferred` from `umdman.prx` 1.50 at `0x9eec`, and the name `_sceUmdManEnableUMDDetectIntr` in the same code
2. It selects interrupt mode 4 for the pin (`0xa424`). In `gpio.prx` 1.50 (`0x2f8`), this mode sets the bit of the pin in the registers `0x14` and `0x18`, which are the two edges. See [gpio.md](gpio.md#registers). `inferred`
3. The handler (`0xa024`) examines if there is a disc. If there is one, it starts task 2. If there is none, it sets GPIO pin 25 to 0 in some conditions, sends an event to the other modules and starts task 1. `inferred`

With `--remove-disc`, the menu of 1.50 showed an insertion after the start, a removal and a second insertion. We also removed the disc in 18 different frames while the driver started it. The firmware did not stop, and it showed the disc again after the insertion. None of these removals came during a transfer, because a transfer needs almost no time in the emulator.

The user can also move the disc during a sleep of the console. After the wake-up, the menu of 1.50 showed the correct state for a removal and for an insertion during the sleep. A disc that stayed inside also showed again.

If the disc is inside at the start, and the console has its settings already, the emulator stops near frame 290 at the register `0x1C` of the VME DMA. The same run without the disc in the first 799 frames does not stop. Thus 1.50 probably starts the disc automatically, and shows the animation that needs the sound decoder. This is `inferred` from these two runs only. Use `--remove-disc 1 799` to show the menu.

### Disc

We found the sequence with a temporary version of the emulator, which accepted each step and logged it. It used the start of 1.50 with the data of an ID storage. The answers of the drive in this test were ours, or were from Jpcsp [3]. Thus the test shows what the driver needs, and not what a console sends.

The driver starts a disc if pin 26 is 1 at the start. It also starts a disc when pin 26 changes from 0 to 1 later. The driver uses the [interrupt of the pin](#removal) for this.

The driver needs the leaf `0x102` of the ID storage. With no ID storage, it sends no packet, so it cannot start a disc.

| Packet | Name | Bytes that the driver sends | What the driver needs |
|---|---|---|---|
| `0x00` | TEST UNIT READY | | No error |
| `0x03` | REQUEST SENSE | Byte 4: length 18 | Byte 2, bits 0 to 3: sense key. Byte 12: sense code |
| `0xAD` | READ STRUCTURE | Byte 9: length 32, or 36 for 2.50 | The length and 4 bytes more. See the text below |
| `0xF0` | Unknown | Byte 1: 1 | One byte, `0x08` or `0x47`. Jpcsp also lists `0x48` and `0x50` [3], so other versions possibly accept them |
| `0xF0`, new form | Unknown | Byte 1: 0. Bytes 2 and 3: number of sectors. Bytes 4 to 7: first physical sector | 2 bytes. The first one is a type, as in the old form |
| `0xF1` | Unknown | Byte 1: 1, or 0 for 2.50. Byte 2: `0x10`. Byte 7: 8, the number of sectors | Data for command 8 |
| `0xF7` | Unknown | Byte 2: `0x40` | No error |
| `0x5A` | MODE SENSE | Byte 1: 8. Byte 2: page `0x1A`. Byte 8: length 28 | 28 bytes |
| `0x5A` | MODE SENSE, 6.61 | Byte 1: 8. Byte 2: page `0x1A`. Byte 8: length 8, and then the complete length | Bytes 0 and 1: the number of all bytes after them |
| `0x5A` | MODE SENSE, 2.50 | Byte 1: 8. Byte 2: page `0x08`. Byte 8: length 22 | 22 bytes. In byte 10, the driver uses bit 0. In byte 20, it uses bit 5 |
| `0x55` | MODE SELECT | Byte 1: `0x11`, or `0x10` for 2.50. Byte 8: length 28 | The drive accepts 28 bytes |
| `0x55` | MODE SELECT, 2.50 | Byte 1: `0x10`. Byte 8: length 22 | The drive accepts 22 bytes |
| `0xFC` | Unknown | Bytes 7 and 8: length 256 | 256 bytes. See the text below |
| `0xFD` | Unknown | Bytes 7 and 8: length 256 | The driver sends 256 bytes. See the text below |
| `0x28` | READ(10) | Byte 1: 0, or for 2.71 a value of 5 bits in the bits 3 to 7. Bytes 2 to 5: first sector. Bytes 7 and 8: number of sectors. Byte 9: unknown, `0x80` or `0xE0` in the test | Data for command 10 |

The names without "Unknown" are from Linux [2] [5]. The numbers in a packet have the high byte first. For `0xF1` and `0x28`, bit 0 of the features register is 1, which selects DMA.

For a game, 2.71 sends READ(10) with 0 and also with `0xF8` in byte 1. `sceUmd9660_driver` (`0x88113294` in the RAM) moves a byte of its request 3 bits to the left, and the UMD driver (`0x880F6E98`) copies it into the packet. `inferred` In SCSI, these bits have functions for the cache and for an old unit number, but we have no source for the UMD drive. The emulator ignores them and gives a warning. That they do not change the data is a `guess`. Bits 0 to 2 are a fault, because this driver cannot set them.

The driver of 2.50 sends packet `0xFC` one time after the settings, but not if the bytes 36 to 40 of INQUIRY are the text `1.020`. It keeps the 256 bytes. After a sleep of the console with a disc, it sends them back with packet `0xFD`. Thus the drive possibly loses this data when it has no power, which is a `guess`. It sends the packet again after an error, until there is no disc. `inferred` from `umdman` of 2.50 at `0x880F5BE0`, `0x880F94E0` and `0x880FDC38` in the RAM

The driver of 6.61 asks for 8 bytes of page `0x1A` first. It adds 2 to the number in the bytes 0 and 1, and asks for this length. Then it writes 6 to byte 15, and 4 to the bytes 23 and 27, and sends the bytes back with MODE SELECT. Thus the number is the complete length and not the length of the short answer, and the page has a minimum of 28 bytes. `inferred` from `umdman` of 6.61 at `0x880D4F58` in the RAM

Page `0x08` has the settings of the cache in Linux. `documented` [5] The use of its bits is `inferred` from `umdman` of 2.50 at `0x880F5128` and `0x880F54B0` in the RAM. Thus the two bits probably switch off the cache and the read of the next sectors, which is a `guess`.

The driver of 2.50 sends the new form of packet `0xF0` after command 8. It uses the sector `0x30000` and the number 1. The first byte of the answer must be `0x08`, `0x47`, `0x48` or `0x50`, or the driver gives the error `0x80211022`. It does not use the second byte. `inferred` from `umdman` of 2.50 at `0x880F8118`, `0x880FC730` and `0x880FD290` in the RAM

The driver reads 4 bytes of the answer to READ STRUCTURE, and then the number of bytes that the packet gives. `inferred` from `umdman` of 1.50, and of 2.50 at `0x880F8A50` in the RAM. We do not know the function of the last 4 bytes of 2.50. The emulator gives 0 for them, which is a `guess`. In this answer, bit 7 of byte 4 must be 1. If it is 0, the driver waits and sends the packet again. Bits 5 and 6 of byte 6 give the number of layers less 1. Bytes 13 to 15 give the last sector. The driver subtracts `0x30000` from it.

### Authentication

`umdman` does not use KIRK for these steps. It has no import from the KIRK driver. The UMD controller does the calculations.

1. The driver sends INQUIRY, TEST UNIT READY, REQUEST SENSE, READ STRUCTURE and packet `0xF0`.
2. It sends command 3, with no new buffers.
3. It sends command 4, which has an output of 8 bytes, and command 5, which has an output of 16 bytes.
4. It sends packet `0xF1` and then command 8. Command 8 gets 8 x 2064 bytes from the drive, and writes 16 KiB to memory.
5. The driver compares the region codes of the disc and of the console.
6. It sends command 9. The inputs are the region table of the console, two values of 16 bytes from the ID storage, and three values of 16 bytes from the disc.
7. It sends packet `0xF7`, MODE SENSE and MODE SELECT. After this, it reads sectors.

Command 9 probably calculates the key for the sectors. This is a `guess`.

The output of command 8 contains the regions of the disc:

| Offset | Contents |
|---|---|
| `0x0C` | Number of entries |
| `0x18` | A value of 16 bytes for command 9 |
| `0x28` | The entries, with 24 bytes each: region code, flags and a value of 16 bytes |

The region table of the console starts at offset `0x8C` of leaf `0x102` and continues in the next leaves. It has pairs of a region code and flags, from offset 44 of the table. After the pairs there is a value of 16 bytes for each pair.

The disc must agree with the console two times. One pair must have 1 in bit 31 of the flags, and one pair must have 0 in this bit. The code and the flags must be equal. See [Region codes](#region-codes).

### Region codes

All codes of this table are `documented` [4], from the ID storage of a console.

| Codes | Flags |
|---|---|
| `0x02`, `0x0F`, `0x12`, `0x1F`, `0x22`, `0x2F`, `0x32`, `0x3F`, `0x42`, `0x4F` | `0x80000000` |
| `0x1000000F`, `0x1000001F`, `0x1000002F`, `0x1000003F`, `0x1000004F` | `0x80000000` |
| `0x2000000F` | `0x80000000` |
| `0x01`, the last pair of the list | 0 |

The list also has the code `0xFFFFFFFF` with the flags `0x80000001`. The emulator does not use it.

A disc image does not contain its region codes. By default, the disc has the codes `0x02` to `0x0A`, `0x0F` and `0x1000000F`, so it is a game for all regions. The option `--disc-region CODE` gives the disc only this code and the last pair. The firmware then does its own comparison. The emulator does not compare the codes.

#### Type of the disc

A region code also gives the type of the disc. The driver compares the codes of the disc with the codes of the console, and converts each code that agrees to bits. It gives the bits of all these codes to the VSH with the device control `0x01F20001`. In this table, N is the low digit, which is `0` to `0xA` or `0xF`. `inferred` from `umdman.prx` 1.50 at `0x6f70`

| Code | Bits | Type |
|---|---|---|
| `0x0N` | `0x10` + N | Game |
| `0x1N` | `0x40` + N | Audio |
| `0x2N` | `0x20` + N | Video |
| `0x3N` | `0x100` + N | Unknown |
| `0x4N` | `0x200` + N | Unknown |
| `0x1000000F` | `0x100F` | Game |
| `0x1000001F` | `0x200F` | Audio |
| `0x1000002F` | `0x400F` | Video |
| `0x1000003F` | `0x1000F` | Unknown |
| `0x1000004F` | `0x2000F` | Unknown |
| `0x20000000` | `0x8F` | Unknown |

The VSH compares the type with the letters `G`, `A` and `V` in the file `UMD_DATA.BIN` of the disc. If they are different, it shows "The disc could not be read." and does not read other files. `inferred` from the VSH of 1.50. We also saw this in the emulator when a game had the codes of all types. The driver of 1.50 does not know the code `0x2000000F` of the other table.

#### Names of the regions

The low digit is thus probably the region, and `0xF` probably means all regions. This is a `guess`. The option does not accept a name such as "Europe", because we have no source for the relation of the digits and the regions. The product code in an image has a letter for the region, but it does not give the number of the code. A test can find the relation: start discs with a known region on a console, and read the codes in the output of command 8. Do not publish the other data of the output.

### Refusal

The firmware can see that a disc is refused. In the test, it did not read a sector after these answers:

| Answer | Error code in the driver | Does the driver try again? |
|---|---|---|
| Packet `0xF1` has an error. REQUEST SENSE then gives key 9 and code 5 | `0xC0210004` | No |
| No region agrees | `0xC021A006` | No |
| Command 9 gives error 9 or 11 | `0xC021A006` | No |
| Command 9 gives error 1 | `0x80211023` | No |
| Command 9 gives error 2 to 8, or 10 | `0x80211021` | No |
| Command 9 gives error 12 or 13 | `0x80211022` | No |
| Command 8 gives error 2 | | Yes, until the end of the test |

If command 10 gives error 2, the driver also reads the sector again until the end of the test. We tested the errors 1, 2, 9 and 12 of command 9. The other errors come from the code. We do not know which answer a console gives for a copied disc.

Sense key 2 with code `0x3A` means that there is no disc. `documented` [3] Byte 13 of REQUEST SENSE, the qualifier, is then 2. `inferred` from the [software reset](#software-reset)

### Sectors

1. The driver sends the packet READ(10).
2. It writes 1 to `0x94`, the size to `0x90` and the output buffers. The size is 2064 bytes for each sector, but the buffers get 2048 bytes for each sector.
3. It sends command 10, and waits for bit 0 of `0x20`.
4. It waits until the drive shows the end of the packet.

The controller ignores bits 0 and 1 of the address of an output buffer. If a program reads a file to an address that is not a multiple of 4, the file system of 2.50 gives this address to the controller with no change. After the command, it moves the data from the address with 0 in the two bits to the correct address. `inferred` from `umd9660.prx` of 2.50, at `0x8810D3A0` in the RAM. Before we knew this, a game got one byte too many and stopped with an exception.

The drive must not end the packet before command 10. In the test, the end of the packet came with the end of command 10. The other 16 bytes of each sector do not go to memory. Possibly the controller uses them for the authentication of the sector, which is a `guess`.

With a disc image, the kernel read the sectors 16, 18, 22, 23 and 64. This is the usual sequence of an ISO 9660 file system. Then the start of 1.50 continued as with no disc. The firmware 2.50 starts a game from its image. See [Firmware targets](../targets.md).

We also tested the drive of the emulator with an image that ends too early. After an error for sector 23, the start continued. After an error for sector 16, the kernel read this sector again until the end of the test, and the start continued also.

## Disc image

A disc image is an ISO file: the sectors of the disc in sequence, with 2048 bytes for each. It does not contain the other 16 bytes of a sector, the region codes or the data for the authentication.

The program opens the file of the user for reads only, and reads each sector from it at the time of the request. It makes no copy. A file with an incomplete sector is not an image. A sector that does not exist, or that the host cannot read, is an error of the drive and does not stop the emulator.

### Files that the menu needs

We made an [invented image](../formats/invented-disc.md) to find what the menu of 1.50 needs. All facts of this section are from runs in the emulator, so they are `inferred`.

- The menu reads `UMD_DATA.BIN` first, and then `PSP_GAME/PARAM.SFO`. A small image with these files and the folder `PSP_GAME/SYSDIR` shows its title in the menu.
- Each entry of a folder needs the 14 bytes of CD-XA data after its name. Without them, the driver found `UMD_DATA.BIN` but not `PARAM.SFO`, and the menu showed "The disc could not be read." We added the text `CD-XA001` at byte 1024 of the volume descriptor at the same time, so we do not know if one of the two is sufficient.
- If `PSP_SYSTEM_VER` in `PARAM.SFO` is newer than the firmware, the disc shows in the menu. When the user starts it, the menu shows "To start, you must update the system software."

## Emulation

The owner has no UMD disc. Thus we cannot measure the facts about a drive with a disc, and they stay a `guess` until a person with a console and a disc does the tests in [Open questions](#open-questions).

The modules are `umd.rs`, `ata.rs` and `ata_drive.rs` in `crates/psp-core/src/`.

- GPIO pin 26 is 1 after the program inserts a disc. `--disc` inserts it before the first step. `--remove-disc FIRST LAST` keeps it outside from the frame `FIRST` to the frame `LAST`, and pin 26 is then 0. The program inserts the disc again at the start of the next frame. The [menu bar](../menu-bar.md) of the window can also do this.
- A removal during a transfer gives a warning. The drive then still sends the sectors that it read before, and each later packet for a disc has the error for "no disc". If the controller did not get the data of packet `0xF1` yet, command 8 is a fault. This is a `guess`.
- The drive finds the disc only while pin 25 is 1. It is ready immediately. On a console, the disc must first turn, so this is a `guess`.
- Pin 24 is 1 while syscon gives power to Lepton and the drive does not sleep. On a console, the chip probably needs some time first. This is a `guess`.
- The commands 1 and 2 end immediately with no error and with bit 0 of `0x20`. Command 11 gives no interrupt. These results are a `guess`.
- The commands 3, 4, 5 and 9 also end immediately with no error and with bit 0 of `0x20`. This is a `guess`.
- Command 8 writes the number of regions and the regions of the disc to the output buffers. All other bytes are 0. This is a `guess` and gives a warning. The command also ends the packet `0xF1`. If that packet did not come before, or a size is different, it is a fault.
- The drive reads all sectors of READ(10) when it gets the packet, and ignores byte 9. If a sector does not exist, the packet has an error with sense key 5 and code `0x21`. If the host cannot read a sector, the key is 3 and the code is `0x11`. These are the usual values of an optical drive. `documented` [2] [7] That a UMD drive also gives them is a `guess`.
- Command 10 writes 2048 bytes of each sector to the output buffers, and ends the packet. It must have the size of the packet, or it is a fault. It is complete immediately, which is a `guess`.
- The commands 1 to 5, 9 and 11 do no work, so the output buffers do not change. Each of these commands gives a warning, which the program shows at the end.
- All other commands are faults.
- The cancel register, the mode and the state are always 0. A command is never active when the driver reads them, so a write to the cancel register is a fault. This is a `guess`.
- `0x24` and `0x2C` read as 0. This is a `guess`.
- Each register is 0 at the start. This is a `guess`.
- The drive has its signature and is never busy. Before the first packet, all its status bits are 0. This is a `guess`, because a usual drive also shows that it is ready.
- The drive has the state after power-on also when syscon [switches it off or holds it in its reset](syscon.md#power-and-reset-of-the-umd-drive). The registers then give the same values as with power. This is a `guess`, and there is no warning for it. 6.61 reads the signature in this state.
- A software reset ends a packet, and the drive then has the state after power-on. It is complete immediately. This is a `guess`, because a usual drive is busy for some time.
- The drive sends no interrupt, also after the driver writes 0 to `0x0E`.
- The drive accepts all packets of the table in [Disc](#disc). The two values of byte 1 in packet `0xF1` have the same result. This is a `guess`: 2.50 always sends 0 (`umdman` at `0x88102070` in the RAM), and then uses command 8 as 1.50 does.
- With no disc, each packet has the error for "no disc", but INQUIRY and REQUEST SENSE have no error. This is a `guess`. REQUEST SENSE gives the last error, and the next packet or a software reset clears it. This is a `guess`.
- In the answer to REQUEST SENSE, byte 0 is `0x70`, byte 7 is 10, and all bytes with no function on this page are 0. This is a `guess`.
- READ STRUCTURE gives one layer, and the last sector from the size of the image. All bytes with no function on this page are 0. Packet `0xF0` gives `0x08`, and the new form gives `0x08` and 0. Only the sector and the number that 2.50 uses are possible. MODE SENSE gives the number of the bytes after byte 1 in byte 1, and 0 in all other bytes. For page `0x1A`, this is 26, also in a short answer. Thus the bits of page `0x08` tell that the drive uses its cache. These answers are a `guess` and give warnings.
- Packet `0x4A` gives event 0 and state 1, and after packet `0x1B` event 1 and state 5. Pin 24 is then 0. A software reset or a sleep of the console ends the sleep of the drive. Each other packet in the sleep is a fault. These results are a `guess`. The change of the pin gives no interrupt, also if the program selected its edges.
- Packet `0xFC` gives 256 bytes of 0, also with no disc. This is a `guess` and gives a warning.
- Packet `0xFD` accepts 256 bytes, also with no disc, and has no effect. This is a `guess` and gives a warning.
- MODE SELECT and packet `0xF7` have no effect, and give warnings. A later MODE SENSE thus gives the same bytes as before.
- The answer to INQUIRY is a `guess` and gives a warning: byte 0 is 5, which is the type of an optical drive in Linux [2], and all other bytes are 0. The driver accepts this answer.
- Each other packet, and each other value in a register, is a fault.
- A write of an unknown bit is a fault. For the ATA controller, each value that is not on this page is a fault.

The owner decided that the drive accepts each disc image as genuine, and that a setting makes the drive refuse it. The setting is the option `--refuse-disc`: packet `0xF1` then has an error with sense key 9 and code 5. That a drive gives this answer for a disc that is not genuine is a `guess`. The driver stops at this answer, see [Refusal](#refusal). That a console accepts such a disc is a `guess`.

## Open questions

- **What do the commands 1, 2 and 11 calculate?** Dump the output buffers on a console after each command.
- **Does command 11 give an interrupt?** Read `0x20` on a console some time after the command.
- **What are the mode and the state after each command?** Read `0x18` and `0x1C` on a console, with and without a disc.
- **How long after the power does pin 24 change?** Measure the time on a console.
- **What does the drive answer to INQUIRY?** Send the packet on a console with no disc, and read the 56 bytes. Do not commit them if they identify the console.
- **What is the status of the drive with no disc?** Read `0x1D700007` on a console after the start.
- **Which region code is for which region?** See the test in [Region codes](#region-codes).
- **What does command 8 return for a real disc?** Dump the 16 KiB on a console. Do not commit them.
- **What does the drive do with a copied disc?** We know no test, because we cannot make a UMD.
- **What does the drive send when the user removes the disc during a transfer?** On a console, open the cover while a program reads the disc. Log the status and the sense data of the drive.
- **What ends the sleep of the drive?** Send packet `0x1B` on a console, and then a software reset or TEST UNIT READY. Read pin 24 after each step.
- **What do packets `0xF0`, `0xF1` and `0xF7` do?** Send them on a console with a disc, and compare the answers.
- **What do the ATA registers do?** Read them on a console before and after the start of `umdman`.

## Sources

1. Linux 6.12, [`include/linux/ata.h`](https://github.com/torvalds/linux/blob/v6.12/include/linux/ata.h)
2. Linux 6.12, [`include/scsi/scsi_proto.h`](https://github.com/torvalds/linux/blob/v6.12/include/scsi/scsi_proto.h)
3. Jpcsp, [`MMIOHandlerUmdAta.java`](https://github.com/jpcsp/jpcsp/blob/00ac4d6daedd89c0492093ae83fb0d3d819af414/src/jpcsp/memory/mmio/umd/MMIOHandlerUmdAta.java)
4. Jpcsp, [`MMIOHandlerUmd.java`](https://github.com/jpcsp/jpcsp/blob/00ac4d6daedd89c0492093ae83fb0d3d819af414/src/jpcsp/memory/mmio/umd/MMIOHandlerUmd.java)
5. Linux 6.12, [`include/uapi/linux/cdrom.h`](https://github.com/torvalds/linux/blob/v6.12/include/uapi/linux/cdrom.h)
6. Linux 6.12, [`drivers/ata/libata-eh.c`](https://github.com/torvalds/linux/blob/v6.12/drivers/ata/libata-eh.c)
7. Linux 6.12, [`drivers/scsi/sense_codes.h`](https://github.com/torvalds/linux/blob/v6.12/drivers/scsi/sense_codes.h)
