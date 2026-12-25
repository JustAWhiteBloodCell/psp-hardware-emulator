# Start of custom firmware

## Summary

This page tells which kinds of start of a custom firmware (CFW) need the exact bytes of the [boot ROM](boot-rom.md). It is about the PSP-1000 with firmware 6.61. We did not test it on a console.

- PRO on 6.61 needs the real boot ROM, because the official IPL needs it.
- The new cIPL of ARK-4 replaces this step. We do not know if it can start with our own boot ROM.

[Dump of the boot ROM](boot-rom-dump.md) compares the methods to get the real bytes. [Targets](../targets.md#custom-firmware) has the plan for CFW.

## First part of the 6.61 IPL

We decrypted only the first part of the IPL for the first model, from the official updater. The facts are `inferred` from this code, if they have no other label.

The IPL has 31 blocks of 4 KiB. The load address is `0x040EC000`. The first part does these steps:

1. It switches on the clocks and the I/O of the NAND, and changes GPIO registers.
2. It reads 640 bytes of the boot ROM, from `0xBFC00040`. It makes a hash of them, and uses the hash to decrypt the second part.
3. It reads the version word at `0xBFC00FFC`. If bit 31 is 0, it writes a jump to `0xBFD00000` and does a CPU reset with `0x1C10004C`. This removes the boot ROM.
4. It decompresses the second part to `0x04000000` and jumps to it. If the decompression gives an error, it stays in a loop at `0x040EC17C`.

These are the only two reads of the boot ROM that we found in the first part. The two are before the reset. The first part does not use KIRK. We did not examine the second part.

uOFW describes the same steps for the IPL of 2.60, with the same address and the same 640 bytes. `documented` [1]

## Kinds of start

| Start | Sequence | Needs the exact bytes |
|---|---|---|
| Cold start of the official firmware | Boot ROM, official IPL, kernel, menu | Yes. `inferred` from the IPL |
| Live CFW, PRO or ARK-4 | A cold start. Then the user starts the CFW from the menu | Yes, for the cold start |
| Restart from the menu | The restart code loads the kernel files again, without the IPL. `documented` [2] The CFW puts its own code before it. `documented` [3] [4] | No |
| Classic cIPL, PRO or ARK-4 | The CFW code is in the first blocks. It changes some instructions of the official IPL and then jumps to its start. `documented` [5] [6] | Yes. It does not change the hash. `documented` [6] |
| New cIPL of ARK-4 | An error in the reset starts the CFW code, and the boot ROM is not in the memory map. `documented` [7] The code replaces the call of the hash with a fixed result for each model. Then it jumps to the official IPL. `documented` [8] | Not for the hash |
| Return from sleep | The boot ROM and the IPL run again. `documented` for 1.50 [9] | Probably as the cold start. This is a `guess` |

The restart code of [2] is from an older firmware. That 6.61 does the same is `inferred`.

## In the emulator

- The emulator cannot start this IPL yet. Its blocks use the ECDSA mode of [KIRK command 1](kirk.md), and our KIRK does not have this mode. It stops with a fault at the first block.
- A temporary copy did not examine the signature. It is not in this repo. With our own boot ROM, the first part then ran to its loop at `0x040EC17C`. The second part was incorrect, as we expected.
- In this copy, the first part used no other register or instruction that the emulator does not have.

**Do not put the fixed result of ARK-4 into the emulator or into our boot ROM.** It comes from Sony code, and it would be a patch of the firmware.

## Open questions

- **Does the 6.61 IPL start with a real boot ROM?** Add the ECDSA mode to KIRK. Then start the IPL with a dump. If the first part does not go to its loop, the dump has the correct bytes.
- **Can the new cIPL start with our boot ROM?** It uses an error in the reset, so the exact behavior of the ROM and of KIRK is important. A trial in the emulator can answer this.
- **Does the second part read the boot ROM or a copy of it?** Examine it after the first question has an answer.
- **What does the IPL do at a return from sleep?** Record the reads of the boot ROM in the emulator at this start.

## Sources

We used only facts, and no code.

1. uOFW, [`src/ipl/ipl.c`](https://github.com/uofw/uofw/blob/master/src/ipl/ipl.c). The license is MIT
2. uOFW, [`src/reboot/main.c`](https://github.com/uofw/uofw/blob/master/src/reboot/main.c). The license is MIT
3. PRO, [`Rebootex/main.c`](https://github.com/jomkingal/procfw/blob/master/Rebootex/main.c). The license is GPL-3.0 or later
4. ARK-4, [`loader/rebootex/main.c`](https://github.com/PSP-Archive/ARK-4/blob/main/loader/rebootex/main.c). The license is GPL-3.0 or later
5. PRO, [`CIPL_installer/main.c`](https://github.com/jomkingal/procfw/blob/master/CIPL_installer/main.c) and [`CIPL/mainbinex/main.c`](https://github.com/jomkingal/procfw/blob/master/CIPL/mainbinex/main.c). These files and the project give no license
6. ARK-4, [`classic/mainbinex/main.c`](https://github.com/PSP-Archive/ARK-4/blob/main/loader/perma/cipl/classic/mainbinex/main.c) and [`installer/main.c`](https://github.com/PSP-Archive/ARK-4/blob/main/loader/perma/cipl/installer/main.c). These files and the project give no license
7. ARK-4, [cIPL](https://github.com/PSP-Archive/ARK-4/wiki/cIPL)
8. ARK-4, `ipl_stage1_payload/main.c` in [`loader/perma/cipl/new`](https://github.com/PSP-Archive/ARK-4/tree/main/loader/perma/cipl/new). The project gives no license. This file contains the fixed results, so do not copy from it
9. moonlight, [custom IPL sample](https://forums.ps2dev.org/viewtopic.php?t=8850), 2007
