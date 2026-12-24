# Hardware that the 1.50 kernel uses at its start

## Summary

After the IPL, the kernel loads the modules of `/kd/pspbtcnf.txt` in a fixed sequence. This page lists the registers that the start function of each module uses, and which of them the emulator has. [ipl-1.50.md](ipl-1.50.md) shows the accesses before this.

All facts about accesses are `inferred` from the 1.50 modules. The tables name the module. There are two methods:

- **Run.** We started the 1.50 image in a temporary copy of the emulator. The copy records each unknown register and continues. It is not in this repo.
- **Static.** We followed the code from the start function of each module, also into other modules. We did not run it.

The static list did not find some registers of the run. An example is `0x1E300024` in `pwm`.

**Limits of this list:**

- The run used invented answers. See [Invented answers](#invented-answers). A different answer can start a different path.
- The last new access of the run was in `umdman`. For the modules after it, only the static list exists.
- The static method does not find a register address that comes from a table or a calculation. It also does not include the interrupt handlers.
- The ID storage was empty.

## Parts that the start needs

At the time of the run, the emulator did not have these parts. The sequence is that of the run. The column "Now" tells if the emulator has the part.

The emulator now has all these parts. The kernel continues to `mscm`, the driver of the Memory Stick. Some parts give a warning, because we do not know all of their work.

| Number | Part | First access | Module | Now |
|---|---|---|---|---|
| 1 | Write to the chip version register | `0x1C100040` | `sysmem` | Yes |
| 2 | [Memory protection and bus registers](#first-steps) | `0x1C000000` | `sysmem` | Yes |
| 3 | [Second page of the shared RAM](#first-steps) | `0x1FC01000` | `exceptionman` | Yes |
| 4 | System register `0xFC` | `0x1C1000FC` | `sysreg` | Yes |
| 5 | GPIO registers `0x30` and `0x34` | `0x1E240030` | `gpio` | Yes |
| 6 | PWM, for the screen light | `0x1E300004` | `pwm` | Yes |
| 7 | More registers of the display DMA | `0x1C800150` | `dmacplus` | Yes |
| 8 | Graphics engine | `0x1D400804` | `ge` | Yes |
| 9 | More registers of the graphics memory control | `0x1D500020` | `ge` | Yes |
| 10 | Syscon commands. See [Syscon](#syscon-commands) | Command `0x24` | After `ge` | Yes |
| 11 | `cache` operation `0x0A`, in the idle thread | Not a register | `threadman` | Yes |
| 12 | I2C command `0x87`, and other data for the chips. See [I2C](#i2c-commands) | `0x1E200004` | `i2c` | Yes |
| 13 | Audio clock select, bit 16 | `0x1C100060` | `sysreg`, for `audio` | Yes |
| 14 | Audio | `0x1E000000` | `audio` | Yes |
| 15 | System register `0x3C` | `0x1C10003C` | `sysreg`, for `display` | Yes |
| 16 | UART of the headphone remote control | `0x1E500030` | `hpremote` | Yes |
| 17 | Memory controller register `0x04` | `0x1D000004` | `emc_ddr` | Yes |
| 18 | **The second CPU (Media Engine)** | [The wait](#waits) | `mebooter` | Yes |
| 19 | System register `0x70` | `0x1C100070` | `me_wrapper` | Yes |
| 20 | System register `0x5C` | `0x1C10005C` | `sysreg`, for `ata` | Yes |
| 21 | UMD drive | `0x1DF0001C` | `umdman` | Yes, with no disc |
| 22 | ATA | `0x1D600044` | `ata`, for `umdman` | Yes, the start only |

The emulator does not have the blocks of the next table. These blocks are only in the static list, or only in functions that are not a part of the start:

| Block | Module | Evidence |
|---|---|---|
| `0x1C400000` to `0x1C400010`, profiler | `threadman` | Static. We did not see it in the run |
| `0x1D700000` and most of `0x1D600000`, ATA | `ata`, for `umdman` | Static |
| `0x1D800000`, USB | `usb` | Only in other functions |
| `0x1C200000`, clock frequency | `sysreg` | Only in other functions |
| `0x1C100074` and `0x1C100080` | `sysreg`, for `mscm` | Static |

### DMA controllers

`dmacman` does not use a register in its start function. It only connects its handler to interrupts 22 and 23. Its other code uses addresses from `0x1C900000` and `0x1CA00000`. Its functions have users in three modules: `audio`, `mscm` and `wlan`. The run did not use them, and the emulator does not have them.

### Waits

The kernel waits in a loop with no time limit at these locations. A device that accepts writes but does nothing stops the start here.

| Address | The loop ends when | Module |
|---|---|---|
| `0x1D400100` | Bit 0 is 0. The kernel first writes 1 to start a list | `ge` |
| Interrupt 12 | The I2C transfer is complete | `i2c` |
| `0x1E00000C` | Bits 0 to 2 are 0 | `audio` |
| `0x1E000028` | Bits 4 and 5 are 1 | `audio` |
| `0x1E000050` | Bit 16 is 0 | `audio` |
| `0x1D000004` | Some of the bits 0 to 3 are 0. See [memory-controller.md](memory-controller.md) | `emc_ddr` |
| `0x1FC00700` | The value is -4. The kernel writes -3 before it starts the second CPU, and the second CPU must write -4 | `mebooter` |

## First steps

These are the accesses for the first three rows of the table above.

| Address | Access | Value | Module |
|---|---|---|---|
| `0x1C100040` | W | 1 | `sysmem` |
| `0x1C000000`, `0x1C000004` | W | `0xCCCCCCCC` | `sysmem` |
| `0x1C000008`, `0x1C00000C` | W | `0xFFFFFFFF` | `sysmem` |
| `0x1C000030`, `0x1C000034` | W | 0 | `sysmem` |
| `0x1C000038` | W | `0x400` | `sysmem` |
| `0x1C00003C` | W | `0x04000000` | `sysmem` |
| `0x1C000040` | W | 0 | `sysmem` |
| `0x1C000044` | R, W | Writes 0 after a read | `sysmem` |
| `0x1C000044` | R, W | Writes `0x40` after a read of 0 | `sysreg`, for `ge` |
| `0x1FC01000` to `0x1FC0100C` | W | Four instructions | `exceptionman` |

- `0x1C000000` to `0x1C000040` protect the main memory and the devices. See [memory-protection.md](memory-protection.md). The function of `0x1C000044` is unknown.
- `sysmem` uses the registers `0x10` to `0x2C` only in the static list.
- `exceptionman` copies the start of an exception handler. A CPU reset or a different exception vector can use this address. This is a `guess`.

## After the UMD drive

We continued the run in a temporary copy with more invented answers. The kernel then started its last modules and the VSH, which is the menu of the console. The picture stayed black. The VSH used these parts, in this sequence:

| Part | First access | What the copy did |
|---|---|---|
| System registers `0x80` and `0x74` | `0x1C100080` | It kept the values |
| Memory Stick controller. Its registers have 16 bits | `0x1D20003C`, then `0x1D200004` | It kept the values. There was no Memory Stick |
| Two reads of the ATA controller and the drive | `0x1D70000E` with 8 bits, `0x1D600000` | It gave 0 |
| Command `0xF7` of the graphics engine with the argument 0. The first list of the VSH writes 0 to all commands from `0xF0` to `0xF9` | The first list | It ignored the command. If the list stops there, the thread `SCE_VSH_GRAPHICS` waits forever |
| A clear of the depth | The first draw | It did not clear the depth |
| A DMA channel of DMACplus that copies memory. See the next table | `0x1C8001C0` | It copied the data and sent interrupt 21 |
| Commands `0x05` and `0x06`, Bezier and spline patches | | It ignored them. Thus the picture is possibly black |
| Command `0xFF` | | It ignored it |
| Audio: samples in the queue, and the start of the channels | `0x1E000060`, `0x1E000004` | It ignored them |
| A DMA controller for the audio samples | `0x1C900030` | It kept the values |

The registers of the DMA channel are `inferred` from `dmacplus.prx` 1.50 and from the values in the run:

| Address | Function |
|---|---|
| `0x1C800004` | Bit N is 1 when channel N finished. The number 4 for this channel is a `guess` |
| `0x1C800008` | 1 clears the bit of `0x1C800004` |
| `0x1C80000C`, `0x1C800010` | The same two registers for errors |
| `0x1C8001C0` | Source |
| `0x1C8001C4` | Destination |
| `0x1C8001C8` | The physical address of the next descriptor, or 0 |
| `0x1C8001CC` | Control. Bits 0 to 11 are the number of units. Bits 18 to 20 are the size of a unit. This is a `guess` from the format of the PL080 |
| `0x1C8001D0` | Bit 0 starts the copy. The driver writes `0xC001` |

The accesses to the DMA controller at `0x1C900000` agree with the registers of the PL080. This is a `guess`.

## Modules

"Own" registers are in the code of the module. The last column shows the interrupts for which the start function connects a handler. All numbers are in [interrupts.md](interrupts.md).

| Module | Own registers | Devices through other modules | Interrupts |
|---|---|---|---|
| `sysmem` | `0x1C000000` to `0x1C000044`, `0x1C100040` | | |
| `loadcore` | None | | |
| `exceptionman` | `0x1C100004`, `0x1FC00000`, `0x1FC01000` | | |
| `interruptman` | `0x1C300008`, `0x1C300018` | | |
| `sysclib` | None | | |
| `threadman` | `0x1C000030`, `0x1C600000` to `0x1C600010` | | 65, and one from a table |
| `dmacman` | None | | 22, 23 |
| `systimer` | `0x1C500000` to `0x1C50000C` | | From a table |
| `iofilemgr` | None | | |
| `uart4` | `0x1C100050`, `0x1C100058`, `0x1C100078`, `0x1E4C0024` to `0x1E4C0044` | | |
| `stdio`, `utils` | None | | |
| `memlmd` | `0x1C100050`, `0x1DE00008` to `0x1DE00030` | | 24 |
| `modulemgr`, `init` | None | | |
| `sysreg` | `0x1C100068`, `0x1C1000FC` | | 31 |
| `gpio` | `0x1E240000`, `0x1E24001C`, `0x1E240030`, `0x1E240034`, `0x1E240040` | System registers | 4 |
| `pwm` | `0x1E300004`, `0x1E300024`, `0x1E300044` | System registers | |
| `i2c` | None | System registers | 12 |
| `dmacplus` | `0x1C800100` to `0x1C800110`, `0x1C800150` to `0x1C800160` | System registers | 21 |
| `lcdc` | `0x1E140000` to `0x1E14004C` | System registers | |
| `emc_sm` | `0x1D101004` to `0x1D101038`, `0x1D101200`, `0x1D101300` | System registers | 20 |
| `emc_ddr` | None | | |
| `ge` | `0x1D400100` to `0x1D400128`, `0x1D400308`, `0x1D40030C`, `0x1D400400`, `0x1D400804` to `0x1D400818`, `0x1D4008EC`, `0x1D500010` to `0x1D500090` | System registers, `0x1C000044` | 25 |
| `idstorage` | None | NAND | |
| `syscon` | `0x1E580000` to `0x1E580024` | GPIO, system registers | Through `gpio` |
| `rtc` | None | Syscon | |
| `lfatfs` | None | NAND, from a thread | |
| `clockgen` | None | I2C | |
| `codec` | None | GPIO | |
| `audio` | `0x1E000000` to `0x1E000050` | I2C, GPIO, system registers | 10 |
| `display` | `0x1E740000` to `0x1E740024` | Graphics engine, display DMA, LCD, PWM, GPIO, `0x1C10003C` | 30 |
| `ctrl`, `loadexec`, `mesg_led` | None | | |
| `led` | None | GPIO, syscon | |
| `hpremote` | `0x1E500000` to `0x1E500038` | System registers | 36 |
| `power` | None | NAND, `0x1D500000` to `0x1D500040`, system registers | |
| `mebooter` | `0x1C100040`, `0x1FC00040`, `0x1FC00700`, `0x1FC00714` | Reset registers, `0x1D000004` | |
| `me_wrapper` | `0x1C100070`, `0x1FC00600` to `0x1FC00628` | Syscon, reset registers | 31 |
| `usb`, `mediaman` | None | | |
| `ata` | None | `0x1C10004C`, `0x1C10005C` | |
| `umdman` | `0x1DF00008` to `0x1DF0008C`, `0x1D600010`, `0x1D700007`, `0x1D70000E` | ATA, syscon, I2C, GPIO | 6 |
| `blkdev`, `umd9660`, `isofs` | None | | |
| `mscm` | `0x1D200004`, `0x1D20003C` | Syscon, `0x1C10005C`, `0x1C100074`, `0x1C100080` | 7, 60, 61 |
| `msstor`, `fatmsmod` | None | | |
| `wlan` | None | | 8, from a thread |
| `registry`, `mgr`, `msaudio`, `semawm`, `peq` | None | | |
| `vaudio`, `mediasync`, `utility`, `chkreg` | None | | |
| `impose` | None | I2C, PWM | |
| `vshbridge`, `chnnlsv` | None | | |

`exceptionman` writes to `0x1FC00000`, but we have RAM there after the CPU reset. `mebooter` writes the program of the second CPU to `0x1FC00040`.

The modules after `chnnlsv` operate in user mode, so we did not examine them.

## Syscon commands

The kernel sends these commands in the run, and the IPL does not. The names are `documented` in uOFW [1]. [syscon.md](syscon.md#commands) tells what the emulator does with them.

| Command | Data bytes | Name | Position |
|---|---|---|---|
| `0x24` | `22`, and then `43` | Read the scratchpad | After the start of `ge` |
| `0x33` | `00` | Control the polling of the analog stick | After `display` |
| `0x47` | `50`, and then `90` | Control the LEDs | After `display` |
| `0x4B` | `01` | Control the power of the UMD controller (Lepton) | Before `umdman` |
| `0x32` | `02` | Reset a device | Before `umdman` |
| `0x34` | `00` | Control the power of the headphone remote | After the UMD registers |
| `0x05` | None | Read the temperature | After the UMD registers |
| `0x0B` | None, two times | Read the status of the power supply | After the UMD registers |

## I2C commands

`i2c` writes with command `0x87`. The IPL uses `0x85`. The difference is bit 1. [i2c.md](i2c.md#registers) gives our `guess` for its function.

| Write address | Use | Evidence |
|---|---|---|
| `0xD2` | Clock generator. The kernel reads it, and then writes `0x10` and `0x18` with command byte `0x81` | See [i2c.md](i2c.md#clock-generator) |
| `0x34` | The audio codec. Each transfer has two data bytes | See [i2c.md](i2c.md#audio-codec) |

## Invented answers

The run used these answers. None of them is evidence for a value in a console. The emulator itself does not use this list: the page of each device gives its answers.

- An unknown register gives the last written value, or 0.
- `0x1D400100` bit 0 and `0x1D000004` bits 0 to 3 are always 0. `0x1E000028` is always `0x30`.
- Each unknown syscon command gives zeros. Each I2C transfer is successful, and the data is zeros.
- The second CPU does not run. The copy writes -4 to `0x1FC00700` for it.
- `cache` operation `0x0A` does nothing.

## Open questions

- **What does the kernel need after `umdman`?** In the first run, a thread of `umdman` waited forever for interrupt 6. With the [UMD controller](umd.md), the kernel continues to `mscm`, the driver of the Memory Stick. With the [Memory Stick controller](memory-stick.md), it continues until `umdman` uses the ATA drive. With the signature of that drive, the two images continue in different ways. An image with an ID storage stops at a packet for the drive. See [umd.md](umd.md#start). An image with no ID storage gets to the VSH and draws. If the renderer accepts these draws, the next stop is the DMA channel at `0x1C8001C0`.
- **Can the kernel start without the second CPU?** `mebooter` waits for it, and `me_wrapper` sends it commands. The answer decides when we must emulate it.

## Sources

1. uOFW, [`include/syscon.h`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/include/syscon.h)
