# Build and start our own IPL

This guide builds our own IPL, encrypts it, and starts the menu of firmware 1.50 with it. The IPL is the program that the boot ROM starts, and it starts the kernel. All other parts of the firmware stay the same, so the result is the usual menu.

![The menu of firmware 1.50, which our own IPL started](pictures/150-menu-own-ipl.png)

*Firmware 1.50. The graphics belong to Sony. [This command](#how-we-made-the-picture) made the picture.*

[Our own IPL](own-ipl.md) explains how the program operates.

```mermaid
flowchart LR
    source["guest/ipl/src"] -->|psp-gcc| program["ipl.bin"]
    program --> tool["ipl_blocks.py"]
    keys["firmware/keys.txt"] -->|KIRK key and one table| tool
    tool --> blocks["encrypted blocks of 4 KB"]
    blocks --> image["nand_image.py"]
    flash["files of flash0"] --> image
    image --> nand["NAND image"]
    nand -->|boot ROM decrypts the blocks| start["our IPL starts the kernel"]
```

## Before you start

You need the updater of firmware 1.50 and one of these two starts:

| Your start | What you do now |
|---|---|
| The [quickstart](setup.md#quickstart) with the updater of 1.50 | [Unpack the updater](#after-the-quickstart) again, because the command deletes its unpacked files |
| The steps 1 to 6 of [From an empty clone to the menu](setup.md#the-steps) | Continue with the [quick way](#quick-way) |

Start all commands in the folder `psp-hardware-emulator`. You do not need the IPL of Sony. You then have these files:

| File | Contents |
|---|---|
| `firmware/keys.txt` | Your keys |
| `firmware/unpacked/my-firmware/flash0` | The files of 1.50 |
| `bootrom/build/bootrom.bin` | Our boot ROM |
| `target/fast/psp` | The emulator |

### After the quickstart

Replace the path with the one of your updater:

```bash
python3 -I tools/pbp.py extract /path/to/EBOOT.PBP firmware/unpacked/my-updater &&
python3 -I tools/psar.py extract firmware/unpacked/my-updater/DATA.PSAR firmware/unpacked/my-firmware
```

## Quick way

> **Warning: only for the emulator.** Do not write the two new files `own-ipl.bin` and `nand.bin` to a real console, and do not share them. [Step 2](#2-encrypt-the-program) tells why.

This block does the steps 1 to 3:

```bash
make -C guest/ipl &&
python3 -I tools/ipl_blocks.py guest/ipl/build/ipl.bin 0x84000000 firmware/unpacked/own-ipl.bin --user-key --tables 00000000 &&
mkdir -p firmware/consoles/psp-150-own-ipl &&
python3 -I tools/nand_image.py firmware/unpacked/own-ipl.bin firmware/unpacked/my-firmware/flash0 firmware/consoles/psp-150-own-ipl/nand.bin
```

You see `compared 211 files`. Continue with [step 4](#4-examine-the-start). The next parts explain each command.

## Select a key

The boot ROM accepts only blocks with the correct KIRK key. There are two ways:

| Way | Use it | Limits |
|---|---|---|
| **The key of the user**, with `--user-key` | To start a real firmware. This guide uses it | The blocks must stay in `firmware/`. Do not share them |
| **An invented key**, which is the default | To test a change of our IPL. See [Test a change](#test-a-change) | The IPL starts, but the firmware does not, because its modules need the real key |

## The steps

### 1. Build the program

```bash
make -C guest/ipl
```

The build is correct if `guest/ipl/build/ipl.bin` exists:

```bash
ls -l guest/ipl/build/ipl.bin
```

With `psp-gcc` 15.2.0, the file has 11,908 bytes. A different version of the compiler can give a different size. The build also makes blocks with the invented key. You do not need them here.

### 2. Encrypt the program

> **Warning: only for the emulator.** Do not write these blocks, or an image with them, to a real console. A console can accept them. We never tried our IPL on one, and it does not set the [core voltage and the clock chip](own-ipl.md#power). An incorrect IPL can make the console unable to start.
>
> **Do not share the file.** It contains a key from your key file.

```bash
python3 -I tools/ipl_blocks.py guest/ipl/build/ipl.bin 0x84000000 firmware/unpacked/own-ipl.bin --user-key --tables 00000000
```

The command shows no text if it was correct. The new file has 20,480 bytes, which are 5 blocks.

- `0x84000000` is the address where the boot ROM puts the program. It is also its first instruction.
- `--user-key` uses the key `kirk1` from `firmware/keys.txt`.
- `--tables 00000000` adds the [table](own-ipl.md#tables) for the modules with this tag. The configuration file of 1.50 and the first modules of its kernel have the tag `00000000`. Our IPL must decrypt them, and it has no table of its own.

For each block, the tool does this:

1. It takes the next part of the program, and adds its address, its size and a checksum of the last block.
2. It encrypts this part with a data key, and calculates two CMAC values with a CMAC key.
3. It encrypts these two keys with the KIRK key, and puts them at the start of the block.

The boot ROM gives each block to KIRK, which does the opposite. If one byte is wrong, a CMAC is wrong, and the boot ROM does not start the program. The facts are in [KIRK command 1](hardware/kirk.md#data-layout-of-command-1) and [IPL blocks](hardware/boot-rom.md#6-ipl-blocks).

### 3. Make the NAND image

Our IPL gets its own [console folder](playing.md#files-of-a-console), so your first console does not change:

```bash
mkdir -p firmware/consoles/psp-150-own-ipl
```

```bash
python3 -I tools/nand_image.py firmware/unpacked/own-ipl.bin firmware/unpacked/my-firmware/flash0 firmware/consoles/psp-150-own-ipl/nand.bin
```

You see `compared 211 files`. The warning of step 2 is also for this image.

### 4. Examine the start

This command does only the first part of the start, and then shows the text of the debug port:

```bash
target/fast/psp --boot bootrom/build/bootrom.bin firmware/consoles/psp-150-own-ipl/nand.bin firmware/keys.txt 200000000
```

Among the last lines, you see this text. The IPL found its 1920 logical blocks and read 69 files (the numbers are hexadecimal):

```text
own IPL
main memory: ok
syscon: version 00010600
core voltage: NOT SET, see docs/own-ipl.md#power
logical blocks: 00000780
files: 00000045
```

The line about the core voltage is correct in the emulator. See [Power](own-ipl.md#power).

### 5. Start the menu

```bash
target/fast/psp --console firmware/consoles/psp-150-own-ipl
```

You see the logo, and then the blue page about the settings. Answer the questions as in [step 9 of the first lesson](setup.md#9-answer-the-questions). Then the menu shows, as in the first picture of this page.

**Do not let this console sleep.** A short press of the power switch starts the sleep, and our IPL cannot continue the firmware after it. If this occurs, end the program and start it again. We did not try this last step.

## Test a change

If you change the code of the IPL, you do not need a firmware or a real key. Build the emulator for the tests, and start all tests of the IPL:

```bash
cargo build --locked -p psp
```

```bash
guest/ipl/test.sh target/debug/psp
```

The script builds the IPL, encrypts it with the invented key, and starts it with an invented kernel. The last line is `OK`. [Tests](own-ipl.md#tests) tells what they examine.

## If it fails

The debug port shows these texts at the end of a run:

| Text | Cause and correction |
|---|---|
| `kd/pspbtcnf.txt: NO TABLE for this tag` | The blocks have no table. Do step 2 again with `--tables 00000000`, and then step 3 |
| No line `own IPL`, and `the CPU is at 0x80010788` | The boot ROM refused the blocks, because their key and the key file of the start are different. Do step 2 again with `--user-key`, and start with `firmware/keys.txt` |
| `start reason: ERROR, a return from sleep is not possible` | The console slept. Our IPL has no code for the return. End the program and start it again |
| A different line with `ERROR` | The line tells the part or the file. See [Our own IPL](own-ipl.md) |

The address `0x80010788` is in our boot ROM, so a change of the boot ROM can change it.

These texts come from the tools:

| Text | Cause and correction |
|---|---|
| `ipl_blocks: the output must be in ...` | With your key or a table, the file must be in `firmware/`. Give a different name for the file |
| `ipl_blocks: give the file for the invented key, or --user-key` | Select one of the [two keys](#select-a-key) |
| `ipl_blocks: keys.txt does not contain kirk1` | The key file is not complete. See [Keys](../firmware/README.md#keys) |
| `ipl_blocks: keys.txt has no table for tag 0x00000000` | The same |
| `nand_image: ... File exists: ...nand.bin` | The tool does not write over an image. For a new image, delete `nand.bin`, `nand.changes` and `syscon` in `firmware/consoles/psp-150-own-ipl`. The settings of this console are then lost |

## What we tried

On 2026-12-26, we did this on Debian 13:

| Part | Result |
|---|---|
| Steps 1 to 3 in a new clone, with these commands | Correct. The sizes and the number of files are those of this page |
| The two blocks for a person who used the quickstart, in a clone with only the files of `tools/start.py` | Correct. The image compared 211 files |
| Step 4 in this clone | Correct. A run with 60,000,000 steps was too short for the line `files:` |
| Step 5 in this clone, with no display and with a script that pressed the buttons | The blue page came first, and the menu was there at frame 1740 |
| `guest/ipl/test.sh` in this clone | All tests passed |
| A start with settings, with an image that we made earlier in the same way | The menu. The picture of this page comes from this run |
| Blocks without a table, and blocks with a different key | The texts of [If it fails](#if-it-fails) |

All runs were in the emulator. No console started our IPL.

## How we made the picture

The settings of this console come from an earlier start. This command makes a picture for each 50 frames, and the picture is frame 1000:

```bash
target/fast/psp --boot bootrom/build/bootrom.bin firmware/consoles/psp-150-own-ipl/nand.bin firmware/keys.txt 3703700000 --nand-changes firmware/consoles/psp-150-own-ipl/nand.changes --syscon-state firmware/consoles/psp-150-own-ipl/syscon --pictures firmware/pictures-own-ipl 50
```

The functions of `tools/ppm_png.py` changed the PPM file to a PNG file.
