# Memory Stick media

## Summary

The PSP uses the Memory Stick PRO, which has its own controller. This page tells which packets and commands a stick knows. It also tells what firmware 1.50 needs before it accepts a stick, and which command 2.50 adds. For the controller of the PSP, see [memory-stick.md](memory-stick.md).

Facts about the protocol are `documented` in the Linux drivers [1] [2]. Facts about the firmware are `inferred` from `mscm.prx`, `msstor.prx` and `fatmsmod.prx` of 1.50, if they do not tell a different version.

## Registers

The stick has 8-bit registers. The packet SET_RW_REG_ADRS selects which ones the next READ_REG and WRITE_REG use.

| Address | Name | Function |
|---|---|---|
| `0x00` | | Reserved. `msstor` reads it at `0x2E0`, but it does not use the value |
| `0x01` | INT | See [INT](#int) |
| `0x02` | Status 0 | Bit 0 is the write protection. Bit 1 is 1 while the stick sleeps |
| `0x03` | Status 1 | Errors of an old stick |
| `0x04` | Type | 1 for a Memory Stick PRO |
| `0x05` | Interface mode | The interfaces that the stick has |
| `0x06` | Category | 0 for storage |
| `0x07` | Class | 0 for a stick that the driver can write. `msstor` never writes to classes 1 to 3 |
| `0x10` | System | `0x80` is serial mode. `0x00` is parallel mode with four data lines |
| `0x11` and `0x12` | Data count | The number of sectors. The high byte is first |
| `0x13` to `0x16` | Data address | The first sector. The high byte is first |
| `0x17` | Packet parameter | The driver writes 0 before an erase and before a format |

## Behavior

### Packets

| Code | Name | Data |
|---|---|---|
| 1 | READ_MG_STATUS | For MagicGate |
| 2 | READ_LONG_DATA | 512 bytes from the stick |
| 3 | READ_SHORT_DATA | 32 to 256 bytes from the stick |
| 4 | READ_REG | Registers from the stick |
| 7 | GET_INT | The INT register, 1 byte |
| 8 | SET_RW_REG_ADRS | 4 bytes: read address, read size, write address and write size |
| 9 | EX_SET_CMD | 7 bytes: command, data count and data address |
| 11 | WRITE_REG | Registers to the stick |
| 12 | WRITE_SHORT_DATA | 32 to 256 bytes to the stick |
| 13 | WRITE_LONG_DATA | 512 bytes to the stick |
| 14 | SET_CMD | 1 byte: command |

### INT

| Bit | Name | Function |
|---|---|---|
| 0 | CMDNAK | The stick refused the command |
| 5 | BREQ | The stick waits for a data packet |
| 6 | ERR | The operation had an error |
| 7 | CED | The command is complete |

In parallel mode, the stick shows these four bits on its data lines. Thus the driver does not send GET_INT.

### Commands

| Code | Name | Function |
|---|---|---|
| `0x10` | FORMAT | Format the stick |
| `0x11` | SLEEP | Use less power until the next command |
| `0x20` | READ_DATA | Read sectors of the user area |
| `0x21` | WRITE_DATA | Write sectors of the user area |
| `0x24` | READ_ATRB | Read sectors of the attribute area |
| `0x25` | STOP | Stop a read or a write |
| `0x26` | ERASE | Erase sectors |

For a read, the stick gives an INT with BREQ before each sector. After the last sector, it gives an INT with CED. A write operates in the same way, but the host sends the sectors.

### Write without a count

A WRITE_DATA with the data count 0 has no end. The host sends sectors until STOP. `inferred` from `msstor` of 2.50 at `0x304C`, `0x4470` and `0x80B8`

1. The driver sends WRITE_DATA with the first sector and the data count 0. It accepts an INT with BREQ or CED and no error.
2. A program of the [program unit](memory-stick.md#program-unit) sends some sectors, with no new command. The driver keeps the number of the next sector.
3. If the next write continues at this sector, the driver only starts the program again.
4. The driver sends STOP before a read, before a write to a different sector, and when a timer of 30 ms ends.

The driver of 1.50 has no such command. The driver of 2.50 also has the write with a count, and it uses it if the number of the sector after the last one is a multiple of `0xF500`. We do not know the reason.

### Format

The stick makes the empty volume, and not the firmware. `inferred` from `msstor` at `0x101C` and from a run of 1.50

1. `msstor` writes 0 to the packet parameter and reads status 0. If the stick sleeps, the driver waits 3.5 s and not 3 s.
2. It sends FORMAT with the data address 0. In our run, the data count was also 0.
3. If the INT has BREQ, the driver reads 32 bytes with READ_SHORT_DATA and waits again. These bytes have two numbers of 32 bits, probably the progress and its end, which is a `guess`. If the INT has only CED, the format is complete.
4. The driver writes no sector after this. It reads the attributes, the MBR and the boot sector again.
5. The menu makes the folders `PSP`, `PSP/GAME`, `PSP/MUSIC`, `PSP/PHOTO` and `PSP/SAVEDATA`. If `PSP` exists, the menu shows the error `80010011`. Thus the root folder must be empty after step 2.

The stick must know which volume to make. The attributes have the partition entry and the start of the boot sector, so it probably uses these. This is a `guess`.

### Attributes

The attribute area describes the stick. Numbers of more than one byte have the high byte first. The structure is `documented` [2], and `msstor` agrees with it.

| Offset | Contents |
|---|---|
| `0x00` | `0xA5`, `0xC3` |
| `0x04` | The number of entries |
| `0x10` | The entries. Each one has 12 bytes: address (4), size (4), identifier (1) and three unused bytes |

## What firmware 1.50 needs

### Identification

1. The state in the system registers tells that there is a stick.
2. `mscm` starts the power and reads the registers type, interface mode, category and class. It gives a stick with type 1, category 0 and class 0 to 3 to `msstor`. This page does not tell about the old Memory Stick, which has other types.
3. `msstor` writes 0 to the system register of the stick and selects parallel mode.
4. It sends GET_INT until bit 7 is 1, a maximum of 1000 times with 10 ms between them. If ERR is also 1, the driver refuses the stick. If ERR and CMDNAK are both 1, the driver accepts the stick, but it does not write.
5. It reads the attributes.

### Attribute checks

`msstor` reads sector 0 of the attribute area. It refuses the stick if a check is incorrect:

- The first two bytes are `0xA5` and `0xC3`.
- There are 1 to 12 entries.
- Each known entry has the correct size. Its address is `0x1A0` or higher, and its end is not after `0x8000`.

| Identifier | Contents | Size | Necessary |
|---|---|---|---|
| `0x10` | System information | `0x60` | Yes |
| `0x20` | Partition entry of the MBR | `0x10` | Yes |
| `0x21` | Boot sector for FAT12 or FAT16 | `0x40` | One of these two |
| `0x22` | Boot sector for FAT32 | `0x60` | One of these two |

The driver ignores other identifiers. It uses these bytes of the system information:

| Offset | Contents | Check |
|---|---|---|
| `0x00` | Class | It must be 2 |
| `0x02` | Block size, in units | |
| `0x06` | Number of user blocks | |
| `0x2C` | Unit size, in bytes | |
| `0x2E` | Subclass | Bits 6 and 7 must be 0 |
| `0x33` | Interface type | The driver only keeps it |
| `0x38` | Device type | It must be 0, 1 or 2. 1 and 2 make the stick read-only |

The number of sectors is block size × unit size / 512 × user blocks.

### Partition

`msstor` then reads the MBR and the boot sector of the partition. An error here does not make the driver refuse the stick.

- The driver uses only the first partition entry. It ignores the signature of the MBR.
- The first sector of the partition must be 2 or higher, and lower than the number of sectors in the partition. The end must be in the user area. If this is correct, programs can open the partition as `msstor0p1:`.
- The boot sector must start with `0xE9` or `0xEB` and end with `0x55`, `0xAA`.
- The driver compares the MBR and the boot sector with the attributes. For the MBR, it compares the full partition entry. For the boot sector, it compares the offsets 11 to 35 for FAT12 and FAT16. For FAT32, it compares 11 to 39 and 44 to 51. The offsets are the same in the attribute and in the boot sector, so the attribute is a copy of the start of this sector. The driver only keeps the result in two flags. We do not know which program uses them.

### File system

`fatmsmod` opens `msstor0p1:`. If this is not possible, it opens the full stick, `msstor0:`. It tries to open each one for a read and a write, and then only for a read.

It accepts sectors of 1 to 4096 bytes. If the boot sector has no FAT size in its 16-bit field, the file system is FAT32. With 4086 clusters or more, it is FAT16. With fewer clusters, it is FAT12.

### MagicGate

Normal files do not use MagicGate. `mscm`, `msstor` and `fatmsmod` import no function of the MagicGate driver `sceMgr_driver`. Only `msaudio`, the driver for protected music, imports it. Thus a stick for normal files needs no key and no secret.

The system information of a real stick has a serial number and an identifier for MagicGate. They identify one stick, so do not commit them. `msstor` does not examine them. We did not examine which other programs read them.

## Emulation

The module is `crates/psp-core/src/memory_stick/stick.rs`.

- The stick is a Memory Stick PRO for storage: type 1, category 0 and class 0. Its reserved register is 0, which is a `guess`.
- The interface mode is 1, which is a `guess`. Linux [1] gives no value for it. `mscm` reads it at `0x1F88`, but it does not examine it.
- After the start of its power, the stick has serial mode, and its INT register has only CED. It is ready immediately. A real stick needs some time.
- A read does not change the INT register. This is a `guess`.
- SET_RW_REG_ADRS must have 4 bytes, and GET_INT must have 1 byte. READ_REG and WRITE_REG must have the size that SET_RW_REG_ADRS selected. All other sizes are faults.
- The host can write only the registers `0x10` to `0x17`. The other writes, and a read of a register that is not in the table, are faults.
- READ_LONG_DATA and WRITE_LONG_DATA operate only while the INT register has BREQ. Without BREQ, they are faults. All other packets are also faults.
- SLEEP is complete immediately, and it sets bit 1 of status 0. The next command wakes the stick, also STOP. SLEEP needs no data count. That registers and packets do not wake the stick is a `guess`.
- FORMAT keeps the MBR and the boot sector, and makes the FATs and the root folder empty. It does not erase the other clusters. It is complete immediately, with no progress. This is a `guess`.
- For FAT32, FORMAT keeps one cluster for the root folder. It writes `0xFFFFFFFF` as the two numbers of free clusters in the information sector, because this value tells that they are not known.
- A FORMAT with a data count is a fault. If the partition has no FAT volume with correct numbers, FORMAT is also a fault, because we do not know which volume a real stick makes. The code is `format.rs`.
- The commands are FORMAT, SLEEP, READ_DATA, WRITE_DATA, READ_ATRB and STOP. The code is `command.rs`. All other commands are faults.
- Each command and each sector is complete immediately. After READ_LONG_DATA, the INT register has the value for the next sector before the CPU reads the data. This is a `guess`.
- EX_SET_CMD writes its count and address to the registers `0x11` to `0x16`. SET_CMD uses the values that are there. This is a `guess`.
- STOP ends a read or a write, and gives CED. Without a transfer, it does the same. This is a `guess`.
- A WRITE_DATA with a data count of 0 gives an INT with BREQ before each sector, until STOP. After the last sector of the user area, it gives CED. If its first sector is after the end, the stick refuses it. These two facts are a `guess`.
- A data count of 0 for a read, and a different command during a read or a write, are faults.

Each of these INT values is a `guess`, but the programs of the 1.50 driver give the correct results with them:

| Condition | INT |
|---|---|
| A sector after the end of the user area or of the attribute area. The command moves no sector | CED and CMDNAK |
| A write to a protected stick | CED, ERR and CMDNAK |
| The host cannot read or write the sector | CED and ERR |

### Attributes in the emulator

An image of a stick has only the user area. Thus `attributes.rs` makes the attributes from the storage, and it does this again for each sector. If the partition changes, the attributes also change. That a real stick keeps its old attributes until a format is a `guess`.

- The area has 64 sectors, because `msstor` accepts nothing after `0x8000`. A real size is not known.
- There are three entries: the system information, the first partition entry, and the start of the boot sector of this partition. If the FAT size at the offset `0x16` is 0, the boot sector has the identifier for FAT32.
- If the partition starts outside the stick, its boot sector is empty. Without the entry, `msstor` refuses the stick.
- The class is 2, and the unit has 512 bytes. A block has 32 sectors, or the next power of two that gives the correct size in 16 bits. If no such block exists, the size of the block is less than 32. If this is also not possible, READ_ATRB is a fault.
- All other bytes of the system information are 0. Thus the serial number and the identifier for MagicGate are 0, and the stick has no identity.

### Storage

The trait `Storage` in `storage.rs` gives the sectors of the user area. The program supplies it, because `psp-core` opens no files.

- A storage must have a function that reads a sector. Its functions for a write have a default that refuses the write. Thus a storage changes a file only if its code does this explicitly.
- If the storage is protected, bit 0 of status 0 is 1.
- A [saved state](../design.md#saved-states) has no storage. It has the number of sectors and the identity of the storage, and a load needs a storage with the same values. By default, the identity is the SHA-1 of sector 0. A storage can use more, and the [image file](../formats/stick-image.md) adds its changed sectors.

### Trial with firmware 1.50

We started 1.50 with two [images](../formats/stick-image.md) that have only invented files. The drivers `mscm`, `msstor` and `fatmsmod` ran without changes.

- `mscm` and `msstor` identified the stick, read the attributes with their own program, and opened the partition. Approximately four seconds after the start, `msstor` sent SLEEP. The next command woke the stick.
- The Game menu showed the free space: 126 MB for a FAT16 image of 128 MB, and 4093 MB for a FAT32 image of 4096 MB.
- It showed the title and the icon of an invented program in `PSP/GAME/`.
- "Delete" removed the program. Four sectors changed: one in each FAT and two in folders. The two FATs stayed equal. The next run showed no program.
- "Format Memory Stick" gave "Format completed." for the two images. The next run showed the same free space and no games. The two FATs were equal.
- Without a stick, the pictures, the warnings and the changes to the NAND were the same as before this device existed.

- With `--remove-memory-stick`, the Game menu showed the stick after an insertion, removed it after a removal, and showed it again after a second insertion. The driver thus reacts to the two [connection interrupts](sysreg.md#memory-stick-connection).
- We removed the stick in 15 different frames between 851 and 880, while the menu opened the list of the programs. The firmware did not stop, and it showed the stick again after the insertion.

We do not know if one of these removals came during a transfer, because a transfer needs almost no time in the emulator. For the start of a program, see [our own programs](../guest-programs.md).

### Trial with firmware 2.50

We used the same type of image, with FAT16 and 128 MB. The Game menu showed the free space and the invented titles. "Format Memory Stick" gave "Format completed." The next run showed 126 MB of free space and no games. We did not try FAT32 or "Delete".

## Open questions

- **What is the interface mode of a real stick?** Read register `0x05` on a console, with some sticks.
- **Does a read of the INT register clear it?** Send GET_INT two times on a console after a command.
- **Which volume does a stick make for FORMAT?** Change the partition of a stick on a computer, format it on a console, and compare the sectors.
- **Does a stick erase the data for FORMAT?** Read an old data cluster after a format.
- **Which programs read the serial number?** Give the emulator a stick with 0 in these bytes, and look for a read of the attributes by a different program.
- **What does a stick do at its end, in a write without a count?** Send WRITE_DATA with the count 0 for the last sector on a console, and read the INT after this sector.
- **How long is each operation?** Measure the time from the command to the INT on a console, for a read and a write.
- **What does the console do if an attribute is different from the MBR?** Change the partition of a stick on a computer, and put it in a console.

## Sources

1. [Linux, `memstick.h`](https://github.com/torvalds/linux/blob/v6.12/include/linux/memstick.h)
2. [Linux, `mspro_block.c`](https://github.com/torvalds/linux/blob/v6.12/drivers/memstick/core/mspro_block.c)
