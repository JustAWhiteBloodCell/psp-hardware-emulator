# Start of custom firmware

## Summary

This page tells which kinds of start of a custom firmware (CFW) need the exact bytes of the [boot ROM](boot-rom.md). It is about the PSP-1000 with firmware 6.61. We did not test it on a console.

- PRO on 6.61 needs the real boot ROM, because the official IPL needs it.
- The new cIPL of ARK-4 replaces this step. Our own boot ROM starts it, and it starts the official IPL of 6.61. With it, 6.61 gets to its menu. See [the results](../targets.md#firmware-661-with-ark-4) and the [trial](#trial-of-the-new-cipl).

[Dump of the boot ROM](boot-rom-dump.md) compares the methods to get the real bytes. [Targets](../targets.md#custom-firmware) has the plan for CFW.

## First part of the 6.61 IPL

We decrypted only the first part of the IPL for the first model, from the official updater. The facts are `inferred` from this code, if they have no other label.

The IPL has 31 blocks of 4 KiB. The load address is `0x040EC000`. The first part does these steps:

1. It switches on the clocks and the I/O of the NAND, and changes GPIO registers.
2. It makes a hash of all 4096 bytes of the boot ROM, and uses the hash to decrypt the second part. See [Hash of the boot ROM](#hash-of-the-boot-rom).
3. It reads the version word at `0xBFC00FFC`. If bit 31 is 0, it writes a jump to `0xBFD00000` and does a CPU reset with `0x1C10004C`. This removes the boot ROM.
4. It decompresses the second part to `0x04000000` and jumps to it. If the decompression gives an error, it stays in a loop at `0x040EC17C`.

These are the only two reads of the boot ROM that we found in the first part. The two are before the reset. The first part does not use KIRK. We did not examine the complete second part.

uOFW describes almost the same steps for the IPL of 2.60, but its hash uses only 640 bytes. `documented` [1]

## Hash of the boot ROM

The main CPU calculates the hash with the code of the IPL. KIRK and other devices do no part of it. The IPLs of 2.71 and 6.61 are different:

| | 2.71 | 6.61 |
|---|---|---|
| Bytes of the boot ROM | 640 bytes from `0xBFC00040` | All 4096 bytes |
| Change before the hash | None | The CPU adds a number of a random sequence to each word. The sequence is always the same. Its seed is the number `0xBFC00040`, which is not an address here |
| Key | 64 bytes in the IPL | 640 bytes in the IPL |
| Function | HMAC with SHA-256 | Probably the same. This is a `guess` from the size of the result |
| Result | 32 bytes | 32 bytes. The CPU can change them with a constant. A checksum of the result selects this |

The facts are `inferred` from the first parts of these IPLs. Thus one boot ROM gives a different result for each of the two versions.

We also ran the two IPLs with our own boot ROM, and changed one byte of it. A change at offset `0x200` changed the decrypted data of the two versions. A change at offset `0xE00` changed only the data of 6.61.

## Kinds of start

| Start | Sequence | Needs the exact bytes |
|---|---|---|
| Cold start of the official firmware | Boot ROM, official IPL, kernel, menu | Yes. `inferred` from the IPL |
| Live CFW, PRO or ARK-4 | A cold start. Then the user starts the CFW from the menu | Yes, for the cold start |
| Restart from the menu | The restart code loads the kernel files again, without the IPL. `documented` [2] The CFW puts its own code before it. `documented` [3] [4] | No |
| Classic cIPL, PRO or ARK-4 | The CFW code is in the first blocks. It changes some instructions of the official IPL and then jumps to its start. `documented` [5] [6] | Yes. It does not change the hash. `inferred` from the code of [6] |
| New cIPL of ARK-4 | An error in the reset starts the CFW code, and the boot ROM is not in the memory map. `documented` [7] The code replaces the call of the hash with a fixed result for each model. Then it jumps to the official IPL. `documented` [8] | Not for the hash |
| Return from sleep | The boot ROM and the IPL run again. `documented` for 1.50 [9] | Probably as the cold start. This is a `guess` |

The restart code of [2] is from an older firmware. That 6.61 does the same is `inferred`.

## New cIPL of ARK-4

The file for the PSP-1000 has 45 IPL blocks that are ready for the NAND. These facts are `inferred` from its blocks and its code:

1. Blocks 0 to 43 go to the graphics memory, from `0x040E0000`. They have ECDSA signatures. None of them has an entry point.
2. Block 44 has a CMAC and no ECDSA signature. Its load address is `0xBC10004C`, the reset register, and its size is one word. Thus the copy in the boot ROM starts a reset of the CPU. The word is `0x2F6`, so KIRK gets no reset.
3. The reset removes the boot ROM, and the shared RAM shows at the reset vector. The shared RAM still contains block 44, because the boot ROM decrypts each block there.
4. The CPU runs the header of block 44 as instructions. The load address is a `cache` instruction, the size is a shift with no effect, and the entry point is a branch to `0xBFC00020`. The code there jumps to `0x040E0000`.
5. The code at `0x040E0000` writes to the stack immediately. It does not set `$sp`.
6. It then starts GPIO and syscon, writes a version word to `0xBFC00FFC` in the shared RAM, and reads the buttons and the start reason. It can start a program from the Memory Stick. If not, it changes the official IPL at `0x040EC000` and jumps to it.

Step 5 shows that `$sp` keeps its value in this reset. If it did not, the new cIPL could not operate on a console, and [7] tells that it operates on all models. `inferred` The stack of the boot ROM is in the scratchpad, so this memory must keep its contents also.

## Trial of the new cIPL

We put the unchanged blocks into a NAND image that has only an IPL, and started it with our own boot ROM. We did not change the emulator for ARK-4. Each new behavior is a behavior of the hardware, with its own evidence.

- Our boot ROM accepted all 45 blocks. The last block started the reset in the emulator, and the code of ARK-4 then ran. It writes to the stack immediately, so it needs `$sp` from before the reset. The [reset](cpu.md#reset) keeps the CPU registers.
- The code then started the official IPL. The second part of the IPL was decrypted and decompressed correctly, and ran at `0x04000000`. Thus this way does not need the bytes of the real boot ROM until this point.
- The second part reads the version of the power chip with [syscon command `0x40`](syscon.md#commands).
- It then starts KIRK command 15, and reads the start register `0x1DE0000C` until bit 0 is 0. Our KIRK [gives 0](kirk.md#emulation).
- It reads the KIRK register `0x1DE00020`, and writes the bits that are 1 in this value and in the status to `0x1DE00028`. Our KIRK gives the [enabled interrupts](kirk.md#interrupt).
- Part 3 writes 2 to an [unknown field](sysreg.md#memory-size-and-version) of `0x1C100040`. The emulator keeps it.
- It reads 16 bits at [`0x11800000`](sysreg.md#the-chip-at-0x11800000). The emulator gives 0, and the value selects only the speed of a UART.
- After this, it erases blocks of the NAND, one after the other. We used an image with only the IPL, and with no files. After 9,039,717,878 steps, the CPU jumped to the address 0, which is a fault. We did not examine the cause, because an image with no files cannot show the correct behavior.
- The image has no files, so the start cannot get to the kernel.

### Trial with the files of 6.61

We made a [full image](../formats/nand-image.md#full-image) with the same cIPL, the 312 files of `flash0` from the updater 6.61, and the files of ARK-4. `flash0` has the [scramble](nand.md#scramble-of-the-page-data) of 6.61. In this trial, 73 of these files had the [layer of the console](../formats/psp-module.md#layer-of-the-console), because the list of the modules marks them. Now all 216 encrypted files [have it](../formats/psp-module.md#modules-that-need-the-layer), and the start with ARK-4 operates with the two images. The files of ARK-4 do not have it, because its installer copies them with no change.

**Files of ARK-4.** `FLASH0.ARK` contains 14 files. On a PSP, the installer writes a file to `flash0:/` only if its name does not contain `psv`, `psx`, `660` or `vita`. `documented` [10] Thus six files remain, all in `flash0:/kd`: `ark_systemctrl.prx`, `ark_vshctrl.prx`, `ark_inferno.prx`, `ark_stargate.prx`, `ark_popcorn.prx` and `ark_pspcompat.prx`.

- The IPL loads `boot2`, the program that loads the kernel, and `boot2` writes its messages to the debug port.
- ARK-4 replaced the functions of `boot2` that open, read and close a file. It first looks for `/arkcipl.cfg`, and then for the list of the modules.
- With plain pages in `flash0`, `boot2` could not open `/kd/pspbtcnf.bin`. With the scramble, it reads this file.
- Without the layer of the console, it refuses the file: `sceKernelCheckPspConfig failed`. Thus 6.61 needs the layer, also with ARK-4. With the layer, it accepts the file.
- It then examines a module of [type 9](../formats/psp-module.md#type-9), and starts [KIRK command 17](kirk.md#data-layout-of-command-17). The emulator has the command, but it needs the line `kirk17-curve` in the key file. Without it, the emulator stops there after 121,575,302 steps.
- With this line and an image with [four partitions](../formats/nand-image.md), the kernel starts, and then the [menu](../targets.md#firmware-661-with-ark-4). With an image that has no `flash2`, the start stops with an access to the address 0.

## In the emulator

- The blocks of this IPL use the ECDSA mode of [KIRK command 1](kirk.md#data-layout-of-command-1). The emulator examines these signatures, and they are correct.
- With our own boot ROM, the first part runs to its loop at `0x040EC17C`. This is the expected result, because the bytes of our ROM are different.
- The first part uses no register or instruction that the emulator does not have.

**Do not put the fixed result of ARK-4 into the emulator or into our boot ROM.** It comes from Sony code, and it would be a patch of the firmware.

## Open questions

- **Why does 6.61 have a constant for some results?** Possibly there are two versions of the boot ROM, and the constant makes their results equal. This is a `guess`. Start the IPL with the dump of a PSP-1001 and look at this step.
- **Does the 6.61 IPL start with a real boot ROM?** Start the IPL with a dump. If the first part does not go to its loop, the dump has the correct bytes.
- **Which registers does the reset keep?** We have evidence only for `$sp` and the scratchpad. Write known values to `$1` to `$31`, HI, LO and COP0 on a console, do the reset, and compare.
- **Does the second part read the boot ROM or a copy of it?** Record its reads in the trial.
- **What does the IPL do at a return from sleep?** Record the reads of the boot ROM in the emulator at this start.

## Sources

We used only facts, and no code.

1. uOFW, [`src/ipl/ipl.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/ipl/ipl.c#L16-L58). The license is MIT
2. uOFW, [`src/reboot/main.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/reboot/main.c#L1001-L1109). The license is MIT
3. PRO, [`Rebootex/main.c`](https://github.com/jomkingal/procfw/blob/ebc1108bce8f4f03376b17f2d3789b917bd197c3/Rebootex/main.c#L56-L104). The license is GPL-3.0 or later
4. ARK-4, [`loader/rebootex/main.c`](https://github.com/PSP-Archive/ARK-4/blob/7c03c3735503dc3fad999f4687b890fefef6467d/loader/rebootex/main.c#L297-L336). The license is GPL-3.0 or later
5. PRO, [`CIPL_installer/main.c`](https://github.com/jomkingal/procfw/blob/ebc1108bce8f4f03376b17f2d3789b917bd197c3/CIPL_installer/main.c#L78-L176) and [`CIPL/mainbinex/main.c`](https://github.com/jomkingal/procfw/blob/ebc1108bce8f4f03376b17f2d3789b917bd197c3/CIPL/mainbinex/main.c#L35-L46). These files give no license, but the [README](https://github.com/jomkingal/procfw/blob/ebc1108bce8f4f03376b17f2d3789b917bd197c3/readme.md) of the project gives GPL 3.0
6. ARK-4, [`classic/mainbinex/main.c`](https://github.com/PSP-Archive/ARK-4/blob/7c03c3735503dc3fad999f4687b890fefef6467d/loader/perma/cipl/classic/mainbinex/main.c#L88-L102) and [`installer/main.c`](https://github.com/PSP-Archive/ARK-4/blob/7c03c3735503dc3fad999f4687b890fefef6467d/loader/perma/cipl/installer/main.c#L152-L228). These files and the project give no license
7. ARK-4, [cIPL](https://github.com/PSP-Archive/ARK-4/wiki/cIPL)
8. ARK-4, `ipl_stage1_payload/main.c` in [`loader/perma/cipl/new`](https://github.com/PSP-Archive/ARK-4/tree/7c03c3735503dc3fad999f4687b890fefef6467d/loader/perma/cipl/new). The project gives no license. This file contains the fixed results, so do not copy from it
9. moonlight, [custom IPL sample](https://forums.ps2dev.org/viewtopic.php?t=8850), 2007
10. ARK-4, [`kernel_loader/loader.c`](https://github.com/PSP-Archive/ARK-4/blob/7c03c3735503dc3fad999f4687b890fefef6467d/loader/live/kernel/kernel_loader/loader.c#L18-L24) and [`flashinstall.c`](https://github.com/PSP-Archive/ARK-4/blob/7c03c3735503dc3fad999f4687b890fefef6467d/loader/live/kernel/kernel_loader/flashinstall.c#L91). The license of `flashinstall.c` is GPL-3.0 or later. `loader.c` and the project give no license
