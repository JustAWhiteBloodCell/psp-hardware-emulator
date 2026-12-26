# What the IPL leaves for the kernel

## Summary

This page tells what a program must do in the place of the official IPL of 1.50, so that the unchanged kernel starts. It gives the calls, the structures, the files in the memory and the state of the hardware. The page also tells [why the part for 6.61 stops](#661-a-value-that-probably-comes-from-the-boot-rom).

All facts here are `inferred` from the 1.50 IPL, from `sysmem.prx`, `loadcore.prx` and `init.prx` of 1.50, and from a run in the emulator, if they have no other label. The run used an image of 1.50 with an empty ID storage and a cold start of a PSP-1000 with 32 MiB. We recorded each value that the kernel read before it wrote it.

[ipl-1.50.md](ipl-1.50.md) lists the accesses of the IPL before this. [kernel-start-1.50.md](kernel-start-1.50.md) lists the registers that the kernel uses after it.

## Sequence

The IPL does not start the kernel with one jump. It calls `sysmem` as a function, continues, and then jumps to `loadcore`.

| Step | Program | Work |
|---|---|---|
| 1 | IPL | Reads the configuration file and all files of its list from `flash0` into the main memory |
| 2 | IPL | Decrypts `sysmem`, puts it at `0x88000000` and relocates it |
| 3 | IPL | Calls the entry point of `sysmem` with the [first structure](#structure-1-memory) |
| 4 | `sysmem` | Starts the memory management, writes to the [second structure](#structure-2-loadcore) and **returns** |
| 5 | IPL | Decrypts `loadcore`, puts it at the address that `sysmem` gave, and relocates it |
| 6 | IPL | Completes the second structure. Jumps to `loadcore` with a new stack |
| 7 | `loadcore` | Starts the other modules in the sequence of the [third structure](#structure-3-files). It calls the [decryption function](#decryption-function) of the IPL 11 times |
| 8 | `loadcore` | Starts `init`, which loads the other files. The IPL does not run again |

"Relocates" includes these steps, which are necessary for the two modules:

- Copy the segments, and set the memory after the initialized data to 0.
- Apply the relocations.
- Connect the imports of `loadcore`. The IPL does not do this. `loadcore` connects its own imports with the second structure.
- Write the data cache back to the memory and invalidate the instruction cache, before the first instruction of the module.

## Registers at the two starts

| Register | Start of `sysmem` | Start of `loadcore` |
|---|---|---|
| Entry point | `0x8800B6A8` | `0x88012DB8` |
| `$a0` | 4 | 8 |
| `$a1` | Address of structure 1 | Address of two words: the address of structure 3, and then the address of structure 2 |
| `$sp` | The stack of the IPL, `0x887FFDD0` | The word at `0x48` of structure 2, minus 64. In the run, this was `0x882FFFC0` |
| `$ra` | An address in the IPL. `sysmem` returns there with 0 in `$v0` | Not used. `loadcore` does not return to the IPL |

The number in `$a0` is the size of the arguments in bytes. If it is different, each module only prints a message. The entry points are the entry points of the ELF files, `0xB6A8` and `0xAB8`, plus the load address.

COP0 has these values in the two starts. The IPL sets them at its start, with no interrupt and no exception handler:

| Register | Value |
|---|---|
| `Status` | `0x60000000`: kernel mode, interrupts off, normal exception vectors, COP1 and COP2 on |
| `Cause` | 0 |

`exceptionman` installs the first exception handlers. Before that, an exception stops the start.

## Memory map at the start of the kernel

| Address | Contents |
|---|---|
| `0x88000000` to `0x8800FE18` | `sysmem`: `0xF340` bytes of code, `0x52C` bytes of data, and `0x5A8` bytes with the value 0 |
| `0x88012300` to `0x8801AF70` | `loadcore`. `sysmem` selects the address, so read it from structure 2 |
| Before `0x88300000` | The stack of `loadcore`, 16 KiB. `sysmem` allocates it |
| `0x88400000` to `0x88445A60` | Part 3 of the IPL and its data. The decryption function is here |
| Before `0x88800000` | The stack of the IPL, with the structures 1 and 2 |
| `0x890001C0` | The text of the configuration file |
| `0x890007C0` to `0x891EFA60` | The files of the modules, one after the other |
| `0x89F80000` | Structure 3, with the list of files from `0x89F80040` |

The kernel does not reserve the memory of the IPL, of the files or of structure 3. The official IPL puts them into the memory for user programs. Our own IPL can use other addresses, but these conditions apply:

- The IPL must stay complete until `memlmd` operates. See [Decryption function](#decryption-function).
- The files must stay complete until `init` has loaded the last one.
- Do not use the area from `0x88000000` to `0x883FFFFF`. The kernel uses it.

## Structure 1: memory

`sysmem` reads this structure from its argument. "Read" tells if it read the field in the run.

| Offset | Value in the run | Function | Read |
|---|---|---|---|
| `0x00` | Old data of the stack | The IPL does not write it | No |
| `0x04`, `0x08` | `0x88000000`, `0x02000000` | Address and size of the main memory | Yes |
| `0x0C`, `0x10` | `0x88000000`, `0x00300000` | Area for the kernel | Yes |
| `0x14`, `0x18` | `0x88300000`, `0x00100000` | Second area. Its use is unknown | Yes |
| `0x1C`, `0x20` | `0x08400000`, `0x00400000` | Third area. Its use is unknown | Yes |
| `0x24`, `0x28` | `0x08800000`, `0x01800000` | Area for user programs | Yes |
| `0x2C`, `0x30` | 0, 0 | A fifth area, which is absent | Yes |
| `0x34` | 3 | Unknown. `sysmem` accepts only 3 and 4 without an error message | Yes |
| `0x38` | 6 | Unknown. `sysmem` accepts only 6 and 7 without an error message | Yes |
| `0x3C`, `0x40` | 0, 0 | Two groups of option bits, which `sysmem` keeps for other modules. The line `!d` of the configuration file adds bits to the first one | Yes |
| `0x44`, `0x48` | 0, 0 | Number and address of [reserved areas](#reserved-areas) | Only `0x44` |
| `0x4C` | An address | A function that prints one character. `sysmem` does not call it if the value is 0 | Yes |
| `0x50` | `0xA3A0` | The size of the memory for `loadcore`. The IPL gives the size of its encrypted file. `loadcore` needs `0x8C70` bytes | Yes |
| `0x54` | An address | The address of structure 2 | Yes |

The size of each area and the address of the user area must be a multiple of 256 KiB. If not, `sysmem` prints an error message.

### Reserved areas

Each entry has 28 bytes. The list was empty in the run, and a cold start does not need it.

| Offset | Function |
|---|---|
| `0x00`, `0x04` | Address and size |
| `0x08` | The type. `sysmem` allocates the memory only for the type `0x200`, and then sets bits here |
| `0x0C` | `sysmem` writes the number of the memory block here |

## Structure 2: loadcore

`sysmem` writes one part, and the IPL writes the other part after the return of `sysmem`.

| Offset | Writer | Function |
|---|---|---|
| `0x04` | `sysmem` | 6, the number of libraries |
| `0x08` to `0x1C` | `sysmem` | The addresses of its six libraries |
| `0x28` | `sysmem` | The load address for `loadcore` |
| `0x2C` | `sysmem` | 4, the number of libraries that `loadcore` connects first. It connects the others at the end |
| `0x40`, `0x44` | IPL | Address and size of the import table of `loadcore` |
| `0x48` | `sysmem` | The end of the stack for `loadcore` |
| `0x4C` | IPL | Address of the [description](#description-of-a-module) of `sysmem` |
| `0x50` | IPL | Address of the description of `loadcore` |
| `0x60` | `sysmem` | The address of its function for messages |
| `0x64` | IPL | Address of the [decryption function](#decryption-function) |

The other fields did not have a clear use in the run. Set them to 0.

The import table is the section between `.lib.stub.top` and `.lib.stub.btm` of `loadcore.prx`. In the run it was at `0x880187BC` with `0x64` bytes.

### Description of a module

The official structure has 192 bytes. `loadcore` reads only these fields, for `sysmem` and for itself.

| Offset | Function | `sysmem` | `loadcore` |
|---|---|---|---|
| `0x24` | Address of the code | `0x88000000` | `0x88012300` |
| `0x28` | Entry point | `0x8800B6A8` | `0x88012DB8` |
| `0x34` | Size of the code | `0xF338` | `0x757C` |
| `0x38` | Size of the initialized data | `0x52C` | `0x1C` |
| `0x3C` | Size of the data with the value 0 | `0x5A8` | `0x16D0` |
| `0x50` | Address of the module information, which the ELF file contains | `0x8800D4F0` | `0x88018824` |
| `0x58` | Attributes of the module, 16 bits | `0x1007` | `0x3007` |
| `0x84` | Number of segments, 8 bits | 2 | 2 |
| `0x88` to `0x94` | Address of each segment, 0 for an absent one | `0x88000000`, `0x8800F340` | `0x88012300`, `0x88019880` |
| `0x98` to `0xA4` | Size of each segment in the file | `0xF340`, `0x52C` | `0x7580`, `0x1C` |

## Structure 3: files

`loadcore` copies this structure and the list, and then uses its copy.

| Offset | Value in the run | Function |
|---|---|---|
| `0x00`, `0x04` | `0x88000000`, `0x02000000` | Address and size of the main memory |
| `0x08` | 2 | The number of files that already operate. `loadcore` starts with the file of this number. The count starts at 0 |
| `0x0C` | `0x45` | The number of files |
| `0x10` | `0x89F80040` | The address of the list |
| `0x1C`, `0x20` | 0, 0 | Number and address of the [reserved areas](#reserved-areas) |
| `0x24`, `0x28` | `0xFFFFFFFF` | Unknown |
| `0x2C` | 0 | The first option bits, without those of the line `!d` |
| `0x30` | 0 | The value of the line `!v` of the configuration file. Its function is unknown |
| `0x38` | 0 | The name of a program that `init` gets, or 0. The normal start of the menu has 0 |

All other words of the `0x40` bytes are 0. Each entry of the list has 32 bytes:

| Offset | Function |
|---|---|
| `0x00` | The address of the name. All entries of the official IPL point to one buffer, which has only the last name. The start is successful in spite of this. Our own IPL gives each entry its own name, and the kernel accepts this too |
| `0x04` | The address of the file. It must be a multiple of 64 |
| `0x08` | The size of the file |
| `0x0C` | The load address. The IPL writes it only for `sysmem` |
| `0x10` | 0 for a line without `%`, 1 for a line with one `%`, 3 for a line with two |
| `0x14` to `0x1C` | 0 |

### Sequence of the files

The list has the sequence of the file `flash0:/kd/pspbtcnf.txt`, with these rules:

- A line that starts with `#` is a comment. An empty line has no effect.
- A line that starts with `!` sets a value: `!k` the size of the kernel area, and `!d` and `!v` the values above. The normal file has no such line.
- `%` before a name marks a user module. `%%` marks the last program, which is the menu.
- `sysmem` must be the first file and `loadcore` the second one.
- `loadcore` starts each file until `init`, which is number 14. `init` starts the others.

The official list has 69 files. An IPL that starts games or an updater can use a different file, for example `pspbtcnf_game.txt`. A cold start does not need this.

## Decryption function

**The kernel calls the IPL to decrypt 11 files: numbers 2 to 12, from `exceptionman` to `memlmd`.** From number 13, `memlmd` decrypts the files.

`loadcore` calls the function in this way:

| Register | Contents |
|---|---|
| `$a0` | The address of the `~PSP` file. It is a multiple of 64 |
| `$a1` | The size of the file |
| `$a2` | The address of a word for the size of the result |
| `$v0` | The result: 0 if the function decrypted the file. All other values are an error |

The function writes the result to the start of the file, over the header. This is an ELF file, or a gzip file if bit 0 of the 16 bits at `0x06` of the header was 1. `loadcore` decompresses it. `loadcore` reads the header before the call, so it does not need it after the call.

**The kernel refuses a kernel module that is not encrypted.** It prints "Cannot load plain kernel module". Thus the list must contain `~PSP` files, and a function must decrypt them.

## Keys that an IPL needs

An IPL must decrypt 14 files: the list `pspbtcnf.txt`, `sysmem`, `loadcore` and the 11 files of the decryption function. The list is also a `~PSP` module, with the tag 0. The official IPL contains the keys for them and uses KIRK. Our own IPL must not contain keys in git. We see two ways:

| Way | Work | Limit |
|---|---|---|
| Keys in the image | The tool that makes the image copies the necessary keys from `firmware/keys.txt` of the user into the data of the IPL | The image then contains keys, as an official one does. It must stay in `firmware/` |
| Decrypted files in the image | The tool decrypts the 14 files, and the function of the IPL only copies the result | `flash0` or a different area then has data that is not in the official firmware |

We use the first way, because it keeps the files of `flash0` unchanged. The tool copies only the tables that the 14 files need. [~PSP module](../formats/psp-module.md) describes the format.

### One key for the IPL and the modules

**An IPL with an invented key cannot start a kernel with the official modules.** [KIRK command 1](kirk.md#operation-of-command-1) has only one fixed AES key, which is in the hardware. Two different programs use it:

- The boot ROM decrypts each block of the IPL with it.
- The IPL and `memlmd` decrypt the second layer of each module of 1.50 with it.

If the key file has an invented key, the emulator accepts our IPL blocks that a tool encrypted with the same key. KIRK then refuses the official modules. If the key file has the real key, the modules are correct, but KIRK accepts an IPL block only if it is encrypted with the real key too.

A console always has the real key, so an IPL for a console needs it. No key can go into git.

## State of the hardware

The kernel does not start these parts itself, or it reads their registers before it writes them.

| Part | State at the start of `sysmem` | Evidence |
|---|---|---|
| Boot ROM | Not in the memory map | The first part of the IPL does the reset. See [ipl-1.50.md](ipl-1.50.md#part-1) |
| Main memory | Operates. See the [controller](ipl-1.50.md#7-main-memory-controller) and its [commands](ipl-1.50.md#10-main-memory-commands) | The kernel is in it |
| Core voltage | Set with syscon. See [step 11](ipl-1.50.md#11-core-voltage) | The kernel does not do this at its start |
| Bus clock enable, `0x1C100050` | `0x708E` | First read in `uart4`, which keeps the other bits |
| Device clock enable, `0x1C100058` | `0x00A00201` | The same |
| I/O enable, `0x1C100078` | `0x01080202` | The same |
| Reset register, `0x1C10004C` | 0, so no part stays in reset | First read in `sysreg` |
| PLL, `0x1C100068` and `0x1C1000FC` | 3 and `0x900` | The accesses that we recorded for the IPL do not change them |
| Memory size, bits 0 and 1 of `0x1C100040` | 1, for 32 MiB | `sysmem` writes 1 again |
| KIRK | Its clock is on, and no command is active | `memlmd` starts commands with no reset |
| GPIO, `0x1E240000` and `0x1E240040` | `0x0D` and `0x10`: pins 0, 2 and 3 are outputs, and pin 4 is an input | First read in `gpio` |

These parts need no work from the IPL for the kernel:

- **NAND.** The driver `emc_sm` starts the controller again. But the IPL needs the NAND for the files.
- **Debug UART.** `uart4` starts it again.
- **Interrupt controller, timers, DMA, graphics engine, LCD, audio, I2C.** The kernel starts them, or reads them in their reset state.

### Trial with our own IPL

Our own IPL started the unchanged 1.50 up to its menu in the emulator, with the data of this page. These results are `inferred` from that run:

- The IPL stayed in the graphics memory at `0x84000000`. The kernel called the decryption function there until `memlmd` operated.
- The IPL used the values of the table for the clocks, the resets and GPIO.
- The IPL did not start syscon and the clock chip, and did not set the core voltage. The menu started without them.

In our emulator, some of this state has no effect. For example, the voltage does not change the operation. A start in the emulator thus does not show that an IPL operates on a console.

## 6.61: a value that probably comes from the boot ROM

We recorded the same data for 6.61, in a start with the unchanged cIPL of ARK-4. The sequence is similar: `boot2` calls `sysmem`, which returns, and `loadcore` starts later. The fields of the structures have other positions, and ARK-4 runs its own code between the two starts.

**The kernel of 6.61 uses 16 bytes that the IPL must leave at `0xBFC00200` in the shared RAM.** All facts here are `inferred` from the run and from `boot2`, if they have no other label:

| Reader | Use |
|---|---|
| A function of `boot2` | `loadcore` calls it with this address for the 7 files that `boot2` decrypts, numbers 2 to 8. If all 16 bytes are 0, the function gives an error. If not, it uses the bytes to prepare the decryption |
| A kernel module after these files, probably `memlmd`. This is a `guess` | It reads the 16 bytes one time |

- The second part of the official IPL writes the bytes, with the code at `0x04000184` to `0x040001B8`. Before that, it reads data from the start of the shared RAM.
- The first part of the official IPL makes a [hash of the boot ROM](cfw-start.md#hash-of-the-boot-rom) with 32 bytes. The 16 bytes probably come from this hash. This is a `guess`, because we did not follow the calculation.

We stopped here on purpose. We did not read or write the value, and we do not try to find it in a different way. A dump of the real [boot ROM](boot.md#why-the-boot-rom-is-important) with the official IPL can give the correct state. Thus we do not make our own IPL for 6.61 now.

## What we do not know

- **Which bits of the enable registers does the kernel need?** Remove one bit after the other in a trial IPL and see where the start stops. A console can need more than the emulator.
- **What do the values 3 and 6 in structure 1 tell?** Start with 4 and 7, and compare the behavior.
- **Which areas can the IPL use safely for the files?** Record the memory that the kernel writes until `init` has loaded the last file.
- **What is different at a return from sleep?** This page is only for a cold start. [Wake-up of the 1.50 kernel](wake-up-1.50.md) has the facts from the kernel.
- **Does a console accept this state?** We compared nothing with a console.

## Sources

There are no outside sources for the facts about 1.50.

1. The 1.50 IPL, and `sysmem.prx`, `loadcore.prx` and `init.prx` of 1.50: the sequence, the structures and the calls
2. A cold start of 1.50 in the emulator, with a record of each value that the kernel read before it wrote it: the state of the hardware
3. `boot2` of 6.61, and a start of 6.61 with the unchanged cIPL of ARK-4 in the emulator: the [part for 6.61](#661-a-value-that-probably-comes-from-the-boot-rom). The page about the [start of CFW](cfw-start.md#sources) has the sources for this cIPL
