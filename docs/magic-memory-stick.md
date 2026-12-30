# The magic Memory Stick

A magic Memory Stick is a usual Memory Stick with a small program, the loader, in front of its files. A PSP in the service mode starts this program and not its own firmware. People use it to repair a console, or to [copy its boot ROM](dump-your-boot-rom.md).

This page tells how such a stick operates, and how to make one with `tools/magic_stick.py`.

> **We did not try the script with a real stick or a real console.** We tried it only with invented images. See [What we tried](#what-we-tried).

## In simple words

1. A usual PSP starts the first program of its firmware, the IPL, from its internal flash memory.
2. With a **service battery**, also known as Pandora's battery, it looks for this program on the Memory Stick.
3. It does not look for a file. It reads fixed places near the start of the stick.
4. A magic stick has a loader in these places. The loader can then open files and start a different program.

Two parts are necessary: the stick **and** the service battery. The stick alone changes nothing. This page does not tell how to get or make a service battery.

A copy of the files of a magic stick is not a magic stick, because the loader is not a file.

## The full chain

```mermaid
flowchart TD
    battery["Service battery"] --> syscon["Syscon, the chip for the power"]
    syscon -- "makes GPIO pin 4 high" --> pin{"The boot ROM reads pin 4"}
    pin -- low --> nand["IPL from the flash memory: the usual start"]
    pin -- high --> sectors["The boot ROM reads the stick from sector 16"]
    sectors --> kirk["KIRK command 1 examines and decrypts each block"]
    kirk --> loader["Loader"]
    loader --> config["The loader reads TM/config.txt"]
    config -- "the held button has a line" --> payload["Payload: the program in a file"]
    config -- "no line agrees" --> nand
```

| Step | What occurs | Evidence |
|---|---|---|
| 1 | The service battery puts the console into the service mode | `documented` [1] |
| 2 | Syscon knows the battery, makes GPIO pin 4 high and gives power to the stick | `guess`. See [Service mode](hardware/syscon.md#service-mode) for the tests |
| 3 | The boot ROM reads pin 4 one time. 0 selects the flash memory, and 1 selects the stick. It does not try the second source after an error | `inferred` from the [boot ROM of a PSP-1001](hardware/boot-rom-psp-1001.md#selection-of-the-source) |
| 4 | The boot ROM reads 8 sectors for each block, from sector 16 | `inferred` from the [same boot ROM](hardware/boot-rom-psp-1001.md#ipl-from-the-memory-stick) |
| 5 | KIRK examines the signature and decrypts the block | `inferred` from the [same boot ROM](hardware/boot-rom-psp-1001.md#check-of-a-block) |
| 6 | The boot ROM copies the data to its load address, and jumps to the entry point | `inferred` from the [same boot ROM](hardware/boot-rom-psp-1001.md#check-of-a-block) |
| 7 | The loader opens the FAT file system and selects a program with the held buttons | `documented` [2], for Time Machine |

One console confirms the full chain. A PSP-1001 with a service battery and Time Machine started [our dump program](rom-dump.md) from the stick. `verified` on 2026-12-29 with that program. This run does not tell what syscon does in step 2.

## Sectors

A sector has 512 bytes. The numbers count from the start of the **full disk**, and not from the start of a partition.

| Sectors | Contents | Who uses them |
|---|---|---|
| 0 | The partition table (MBR). It tells where the first partition starts | The computer, the firmware and the loader |
| 1 to 15 | Usually empty. Time Machine writes a file name to sector 1 at each start. `documented` [2] | Only the loader |
| 16 to the last sector before the partition | **The loader** | The boot ROM, and then the loader |
| From the first partition | The FAT32 volume with all files | The computer, the firmware and the loader |

The boot ROM calculates the place of a block. There is no table of blocks:

```text
first sector of IPL block N = 16 + 8 * N
```

| IPL block | Sectors | Offset in bytes on the disk |
|---|---|---|
| 0 | 16 to 23 | `0x2000` |
| 1 | 24 to 31 | `0x3000` |
| 2 | 32 to 39 | `0x4000` |
| 3 | 40 to 47 | `0x5000` |
| 4 | 48 to 55 | `0x6000` |

The numbers 16 and 8 are `inferred` from the [boot ROM of a PSP-1001](hardware/boot-rom-psp-1001.md#ipl-from-the-memory-stick). Two public projects use the same start: [3] and [4].

### Maximum size of a loader

The loader must end before the first partition. If it is larger, a write damages the file system.

```text
sectors for the loader = first sector of the partition - 16
```

| The partition starts at | Sectors for the loader | Bytes | Full IPL blocks |
|---|---|---|---|
| 16 or lower | 0 | 0 | None. The stick needs a [new format](#make-more-space) |
| 63 | 47 | 24,064 | 5, and 7 more sectors |
| 2048 | 2,032 | 1,040,384 | 254 |

- Sector 63 is the usual start on older disks, and our images for the dump program use it. The legacy file of Time Machine uses the sectors 16 to 62, so it has exactly this maximum. [Our comparison](rom-dump.md#a-stick-with-no-loader) has the source.
- New tools usually align a partition to 1 MiB, which is sector 2048. `documented` [5]

### Files of the loader

The loader decides which files it needs. The boot ROM does not know them. For Time Machine:

| File | Use |
|---|---|
| `TM/config.txt` | The list of buttons and programs. The path is `documented` [6] |
| A payload, for example `TM/DC8/ipl.bin` | The program that the loader starts |

This is an example of the list:

```text
L = "/TM/DC8/ipl.bin";
R = "/TM/ROMDUMP/ipl.bin";
```

The loader uses the first line whose buttons are all held. If no line agrees, it starts the console from its flash memory. [List of the loader](rom-dump.md#list-of-the-loader) has all rules and their evidence. [Form of the program](rom-dump.md#form-of-the-program) tells what a payload looks like.

## Form of an IPL block

A block has 4,096 bytes. The boot ROM uses the same form for the flash memory and for the stick.

| Offset | Size | Contents | Encrypted? |
|---|---|---|---|
| `0x00` | `0x60` | Two encrypted keys and the signatures | The keys only |
| `0x60` | 4 | The mode of KIRK. It must be 1 | No |
| `0x64` | 12 | The type of the signature and other values | No |
| `0x70` | 4 | Size of the encrypted data | No |
| `0x74` | 4 | Offset of the encrypted data after the header | No |
| `0x78` | `0x18` | Unknown | No |
| `0x90` | `0xF70` | The data | Yes |

[Data layout of command 1](hardware/kirk.md#data-layout-of-command-1) has the details and the evidence. After KIRK, the data starts with four words:

| Offset | Contents |
|---|---|
| `0x0` | Load address. If it is 0, the boot ROM copies nothing |
| `0x4` | Number of bytes to copy |
| `0x8` | Entry point. **It is 0 if one more block follows** |
| `0xC` | Checksum of the data of the block before it. For the first block, it is 0 |

The bytes for the copy follow at `0x10`. [IPL blocks](hardware/boot-rom.md#6-ipl-blocks) has the full sequence.

**The end of the chain.** The first block with an entry point is the last one. The boot ROM then jumps to this address. There is no number of blocks on the stick, and the ROM has no maximum.

- After a KIRK error or an incorrect checksum, the ROM stops. The screen stays black.
- After an error of a sector, the ROM reads the same sector again, with no limit.

**A loader can be longer than its chain.** The tool of Time Machine makes one encrypted block, and then adds the compressed program without encryption. `documented` [7] The boot ROM reads only the first block, and the code in it must read the other sectors. This last part is `inferred` from the form. Thus the size of a loader is not always a multiple of 4,096.

**Why can a person not write a loader without a key?** KIRK accepts only a block with a correct signature. [Select a key](build-ipl.md#select-a-key) tells what this project does. Our script has no key, and it does not encrypt.

## Why does the boot ROM need no file system?

The boot ROM has only 4 KiB for all its work. To find a file, a program must read the partition table, the boot sector, the folders and the FAT. A fixed place needs only a multiplication and an addition. The loader is larger, so it can have the code for FAT.

This reason is a `guess`. That the ROM reads only fixed sectors is `inferred` from the ROM.

## Why does the computer not show these sectors?

- A file manager opens a partition. The loader is in front of the first partition, so it is in no file system.
- "Free space" is only the free space in the partition.
- A copy of all files, or a ZIP file of a stick, does not contain the loader.
- `/dev/sdb` is the full disk, and `/dev/sdb1` is its first partition. Sector 16 of `/dev/sdb1` is not sector 16 of the disk.

A program must thus read or write the full disk. A write to an incorrect disk can destroy data. This is the reason for the many checks of the script.

## What does the stick need?

- **A service battery.** Without it, pin 4 is low and the console never reads the loader. The stick is then a usual stick, and its files operate as before.
- **The type.** One old guide tells that a Memory Stick Duo without the word "PRO", for example with 32 MB, does not operate. `documented` [8]
- **The size.** The same guide tells to use less than 4 GB, and that 256 MB is sufficient. `documented` [8] The boot ROM uses the number of a sector and not of a byte, so the size is probably not important for it. This is a `guess`. The limit is possibly from the FAT code of old loaders, which is also a `guess`.
- **An adapter for a microSD card.** We did not try one.
- **The file system.** The [dump program](rom-dump.md#the-file) needs FAT32. A loader can have other limits.

| Model | What we know |
|---|---|
| PSP-1000 to PSP-1010 | The boot ROM accepts the old type of a loader. `verified` for one PSP-1001 with [our dump program](rom-dump.md) |
| PSP-2000 | The legacy file of Time Machine operates with some of them. `documented` [6] |
| PSP-3000, PSP Go and Street | The legacy file does not support them. A different file of Time Machine supports all models, but the boot ROM is not visible after it. `documented` [6] |

Use the loader that agrees with your model. The script cannot examine this.

## Make a magic stick

### Before you start

- A computer with Linux and Python 3. The script needs the command `lsblk`, which is usually there. It does not operate on Windows or macOS.
- This repo. Do all steps in its folder.
- A Memory Stick PRO Duo with a FAT file system, and a card reader. A PSP in the USB mode is also a reader.
- **Your own file with a loader.** This repo has none, and the script does not download one. [Time Machine](https://github.com/draanPSP/timemachine) is a project that makes loaders. For a dump of the boot ROM, you need its [legacy type](dump-your-boot-rom.md#get-a-loader).

A loader is **not** the same as a payload. `TM/ROMDUMP/ipl.bin` and `TM/DC8/ipl.bin` are payloads, and the script refuses them.

### 1. Save your files

Copy all files of the stick to the computer. The script does not change files, but an error of the reader or of a person can.

Then make the folder for the save file:

```bash
mkdir -p firmware/console
```

You see no text if it was correct.

### 2. Find the disk

Disconnect all other USB disks. Then compare the list before and after you connect the stick:

```bash
lsblk -o NAME,SIZE,TYPE,RM,TRAN,MODEL,MOUNTPOINTS
```

```text
NAME   SIZE TYPE RM TRAN MODEL       MOUNTPOINTS
sdb    1.9G disk  1 usb  Card Reader
└─sdb1 1.9G part  1                  /media/ana/PSP
```

In this example, the disk is `sdb`. **Your name can be different.** It can also change each time that you connect the stick, so look again before each write.

### 3. Unmount the partition

The disk stays connected:

```bash
umount /media/ana/PSP
```

You see no text if it was correct.

### 4. Examine the stick

`show` only reads. Replace `sdb` in this command and in all commands below:

```bash
sudo python3 -IB tools/magic_stick.py show /dev/sdb
```

```text
Disk: sdb, Card Reader, 2002780160 bytes (2.00 GB)
Partition 1: type 0x0C, sectors 2048 to 3911679 (2001731584 bytes)
Space for a loader: sectors 16 to 2047 (1040384 bytes)
Loader: none. Sector 16 does not have the form of an IPL block
```

If there is no space, read [Make more space](#make-more-space).

### 5. Write the loader

Replace the path of the loader. The last word is a new file for the old sectors:

```bash
sudo python3 -IB tools/magic_stick.py add /dev/sdb /path/to/loader.bin firmware/console/stick-start.bin
```

The script shows the disk, its size and the exact sectors. **Compare them with your stick.** Then type the name of the disk, for example `sdb`, and press Enter. A different answer changes nothing.

```text
Save file: firmware/console/stick-start.bin, 1048576 bytes
The script writes sectors 16 to 62 (24064 bytes). No other sector changes
To continue, type the name of the disk, sdb: sdb
the loader is on the stick, and the sectors are correct after a new read
```

- The option `-B` prevents a folder `tools/__pycache__` that belongs to the administrator.
- The script makes the save file before the first write. It never writes over an old file.
- **Keep the save file.** You need it to undo the change. It can contain the program of a different person, so do not commit it. Git ignores the folder `firmware/`.

### 6. Put the files on the stick

1. Remove the stick and connect it again. Open it in the file manager.
2. Put `TM/config.txt` and the payload on it. The page of your loader tells what it needs. For the dump of the boot ROM, continue with [Dump your boot ROM](dump-your-boot-rom.md#2-add-our-program-to-the-stick).
3. Unmount the stick before you remove it.

> **Look at the payload before you start it.** Some repair programs can erase the flash memory of the console with one button.

## Examine a stick

`show` tells if sector 16 has the form of an IPL block, and how many such blocks are in sequence. For a loader with one encrypted block, the number is 1.

This does not tell if the loader is correct. The script has no key, so it cannot examine the signature. Only a console can show that the loader starts.

To save only the sectors, use this command. It does not change the stick:

```bash
sudo python3 -IB tools/magic_stick.py save /dev/sdb firmware/console/stick-start-2.bin
```

`show` and `save` also accept a stick that is mounted.

## Undo the change

1. Do the steps [2](#2-find-the-disk) and [3](#3-unmount-the-partition) again.
2. Write the old sectors back, and type the name of the disk after the question:

   ```bash
   sudo python3 -IB tools/magic_stick.py undo /dev/sdb firmware/console/stick-start.bin
   ```

   You must see `the old sectors are on the stick, and they are correct after a new read`.

- `undo` writes sector 1 to the last sector before the partition. A loader can also change sector 1, so `undo` restores more than `add` wrote.
- Your files stay as they are now, also files that are newer than the save.
- Sector 0 of the stick must be equal to the save file. If you made a new format, `undo` refuses the file.

## Make more space

If the partition starts too early, the stick needs a new format. **The script never does this.**

> **WARNING: these commands erase all files of the disk.** An incorrect name erases a different disk, and the commands ask nothing. Save your files, and do step [2](#2-find-the-disk) again immediately before you use them.

Unmount the stick. Then make one FAT32 partition from sector 2048 to the end. Replace `sdX` in the two commands:

```bash
echo '2048,,c,*' | sudo sfdisk --label dos /dev/sdX
```

```bash
sudo mkfs.fat -F 32 -n PSP /dev/sdX1
```

The second command is in the package `dosfstools`. Then do [step 4](#4-examine-the-stick), which must show 1,040,384 bytes of space.

- `2048,,c,*` gives the first sector, no size, the type `0x0C` and the mark for an active partition. [9]
- We used `sfdisk` and `mkfs.fat` only with an image of 4 GB. The firmware possibly prefers a different form of the volume. The format command of the console [uses the sizes of the stick](hardware/memory-stick-media.md#format).
- A format on the console can move the partition. Then use `show` again before you write a loader.

## What the script refuses

| Condition | Why |
|---|---|
| A partition such as `sdb1`, or a folder | Its sector 16 is in the file system |
| A disk that does not tell that it is removable | It is possibly a disk of the computer. See [Card readers](#card-readers) |
| A mounted partition, also if it is not the first one | The computer can write to the stick at the same time |
| A disk with `/`, `/home`, swap or a different folder of the system | It is not a stick |
| A partition with LVM, RAID, encryption or a file system that is not FAT | It is not a stick |
| A GPT | Its own table is in the sectors for the loader |
| No partition table, an incorrect one, or a file system from sector 0 | The script cannot know which sectors are free |
| A first partition after sector 65,536 | This is not usual. The script keeps all sectors before it in memory |
| Sectors that do not have 512 bytes, or write protection | The numbers of this page are not correct, or a write is not possible |
| A loader that is larger than the space | It would damage the file system |
| A file that does not start with the form of an [IPL block](#form-of-an-ipl-block) | It is not a loader |
| A save file that is already there | The script never replaces it |

`show` and `save` only read. Thus they examine only the type of the disk, the size of its sectors and the partition table.

There are three more protections:

- One function does all writes. It refuses sector 0 and all sectors from the first partition. After each write, it reads **all** sectors before the partition and compares them. Thus it also finds a change in a sector that must stay.
- The script locks the disk with `O_EXCL` before the question. The kernel refuses this lock if a program uses the disk, for example with a mount. `documented` [10] After the lock, the script examines that the disk is still the same one.
- Before the second read, the script tells Linux to forget its copy of the sectors. A card reader can still have its own memory. For a full test, remove the stick, connect it again and use `show`.

### Card readers

Linux has a mark for removable disks, the column `RM` of `lsblk`. Most readers have 1 there. If your reader has 0, `add` and `undo` refuse it. A USB hard disk usually also has 0, so the script cannot see the difference.

If you are sure, add `--fixed-reader`. The option is only for a USB reader, and for a reader that Linux calls `mspblk`. It never permits a SATA, NVMe or virtual disk. All other checks and the question stay.

## If it fails

| Text | What to do |
|---|---|
| `Permission denied` | Put `sudo` before the command |
| `Device or resource busy` | A program uses the disk. Unmount it, and close the windows that show it |
| `is not a full disk, but: part` | Remove the number at the end: `/dev/sdb`, not `/dev/sdb1` |
| `is mounted at` | Do [step 3](#3-unmount-the-partition). Some desktops mount the stick again automatically |
| `the system uses` or `is not a removable disk` | **Stop.** This is probably not your stick. Do [step 2](#2-find-the-disk) again |
| `does not tell that it is removable` | Read [Card readers](#card-readers) |
| `the loader needs N sectors, and the space has M` | Use a smaller loader, or [make more space](#make-more-space) |
| `does not start with an encrypted IPL block` | The file is not a loader. It is possibly a payload or a ZIP file |
| `this disk has a GPT` or `there is no partition table` | [Make a new format](#make-more-space) |
| `the stick gives different data after the write` | Use `undo` with the save file. If this also fails, use a different stick or reader |
| `is not from this stick, or the stick has a new format` | Use the save file of this stick. After a new format, there is no undo |
| `no confirmation` | You did not type the name of the disk. Nothing changed |

If the console shows nothing with the service battery, examine these causes in sequence:

1. The loader is not there. Use `show`.
2. The loader is for a [different model](#what-does-the-stick-need).
3. The loader operates, but its list or its payload is incorrect. See [The program did not write](dump-your-boot-rom.md#the-program-did-not-write).
4. The stick has an incorrect type or dirty contacts.
5. The battery is not a service battery.

## In the emulator

Our emulator can do the same start. Only tests use it, with `Machine::use_service_mode`. There is no option for the user. The mode makes pin 4 high at the start and gives power to the stick. Then [our own boot ROM](hardware/boot-rom.md#9-memory-stick) reads the stick from sector 16.

These parts are a `guess`, and [Service mode](hardware/syscon.md#service-mode) gives a test for each one:

- that syscon makes pin 4 high
- that the stick has power before the first command to syscon
- the time when pin 4 becomes low

The emulator has no battery. Thus it does not show how syscon knows a service battery.

### Test in the emulator

`tools/invented_magic_stick.py` makes a FAT32 stick with invented files and a loader with three blocks. It writes this loader with `magic_stick.py`. Then the test starts the image with our boot ROM in the service mode. It uses a partition at sector 63 and one at sector 2048:

```bash
make -s -C bootrom build/bootrom.bin && cargo test --locked -p psp-core --test service_mode -- --ignored
```

The loader writes a value to the graphics memory, and the test reads it. The FAT32 volume must stay equal, byte for byte.

**No console starts this loader.** Its blocks have our [invented key](build-ipl.md#select-a-key), and the KIRK of a console refuses them.

## What we tried

On 2026-12-30, on Debian 13:

- The tests of the script passed: `tools/test_magic_stick.py`, `tools/test_disk_target.py` and `tools/test_partition_table.py`. They use images and invented descriptions of disks.
- The emulator started the loader of the two invented sticks, and their volumes did not change.

We did not try these parts:

- **A real stick, a card reader, a USB connection to a PSP, or a real disk as the target of `add` and `undo`.** The lock and the new read after a write are thus not tested with a disk.
- A real loader, and the start of a stick from this script on a console.
- The steps with `sudo` and `umount`.
- A stick after `sfdisk` and `mkfs.fat` in a PSP.

## Sources

We read these pages on 2026-12-29 and 2026-12-30. We took no code from them. The facts about the boot ROM come from [its page](hardware/boot-rom-psp-1001.md).

1. PSP_IPL_SDK, [project page](https://github.com/mathieulh/PSP_IPL_SDK): what a service battery does. [Dump of the boot ROM](hardware/boot-rom-dump.md#a-service-battery) has more about it
2. TimeMachine, [`tm_msipl/payload/main.cpp`](https://github.com/draanPSP/timemachine/blob/a238eb0c170c32386365f29d1e2e4851dd176e73/tm_msipl/payload/main.cpp) and [`performMsBoot.cpp`](https://github.com/draanPSP/timemachine/blob/a238eb0c170c32386365f29d1e2e4851dd176e73/tm_msipl/payload/performMsBoot.cpp): the buttons, the list and sector 1
3. PSP_IPL_SDK, [`MS_NORMAL/readme.txt`](https://github.com/mathieulh/PSP_IPL_SDK/blob/cf7fe15ca121d872bf99e24cbc0d17b93f384440/MS_NORMAL/readme.txt): a loader from sector 16
4. msipl_installer, [`msipl_installer.py`](https://github.com/draanPSP/msipl_installer/blob/57a158eafb0ec6920e9f25ac4ddc348208f403c6/msipl_installer.py): a different tool that writes a loader. It also starts at sector 16, and it also compares the loader with the space before the partition
5. util-linux 2.41, manual page of `sfdisk`: the alignment of partitions
6. TimeMachine, [`README.md`](https://github.com/draanPSP/timemachine/blob/a238eb0c170c32386365f29d1e2e4851dd176e73/README.md): the two types of the loader, the models and the path of the list
7. TimeMachine, `make_ms_ipl.py` in the [source of that commit](https://github.com/draanPSP/timemachine/tree/a238eb0c170c32386365f29d1e2e4851dd176e73): the form of the output
8. PSP_IPL_SDK, [`PANDORA/readme.txt`](https://github.com/mathieulh/PSP_IPL_SDK/blob/cf7fe15ca121d872bf99e24cbc0d17b93f384440/PANDORA/readme.txt): the types and sizes of sticks
9. util-linux 2.41, manual page of `sfdisk`, "Input formats"
10. Linux man-pages, [open(2)](https://man.archlinux.org/man/open.2.en), `O_EXCL`: the behavior for a block device
