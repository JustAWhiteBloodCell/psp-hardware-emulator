# Our own IPL

The folder `guest/ipl/` has an IPL that we write ourselves. Our [boot ROM](hardware/boot-rom.md) starts it from the NAND, in the same way as the IPL of Sony. The goal is that it starts the unchanged kernel of 1.50.

The usual way of the emulator is still the official IPL. The emulator has no code for our IPL.

**For the author of the code:** use only the pages in this repo. Do not read the code of the official IPL, of uOFW or of a custom firmware.

## State

| Step | Work | State |
|---|---|---|
| 1 | The boot ROM starts the IPL, and the IPL writes text to the [debug port](hardware/uart.md) | Complete |
| 2 | The IPL starts the main memory and examines it | Complete |
| 3 | The IPL reads the files of `flash0` | Complete |
| 4 | The IPL decrypts the modules | Complete |
| 5 | The IPL starts the kernel | Complete. The menu of 1.50 starts in our [trials](#trials-with-the-files-of-150). `inferred`, because no console started it |

## Start

1. The IPL writes a jump to the shared RAM and resets the CPU. This removes the boot ROM from the memory map. See [CPU reset](hardware/sysreg.md#cpu-reset).
2. After the reset, it sets Status and Cause, the stack and its variables.
3. It starts the debug port, the main memory, syscon, KIRK and the NAND.
4. It reads `kd/pspbtcnf.txt` and all files of this list.
5. It loads and calls `sysmem`, and then loads `loadcore` and jumps to it.

[What the IPL leaves for the kernel](hardware/ipl-handover.md) gives the structures and the values for step 5. `src/handover.h` has the same structures.

The IPL stops after an error, and the last line of the debug port tells the file and the cause. An unknown line of the list is also an error, and the lines with `!` are unknown.

## Memory

| Address | Contents |
|---|---|
| `0x84000000` | The IPL, in the graphics memory. The boot ROM copies it to this address and jumps to it. The main memory does not operate at that time |
| `0x80013F00` | The start of the stack, which grows down. This is in the scratchpad |
| `0x88000000` | The kernel. The IPL puts `sysmem` here |
| `0x88400000` | Work memory for the small commands of KIRK |
| `0x887FE000` | The structures 1 and 2, the two descriptions, and then the stack for `sysmem` |
| `0x88F00000` | The text of the configuration file. The names of the list point to it. It must be smaller than 1 MB |
| `0x89000000` to `0x89F80000` | The files. Each address is a multiple of 64 |
| `0x89F80000` | Structure 3 and the list of the files |

The kernel calls the IPL to decrypt files, so the IPL must stay in the graphics memory at that time. The IPL uses the main memory without the cache. It writes back and invalidates the caches before each start of a module, and at each call from the kernel.

The [sequence of the memory controller](hardware/memory-controller.md) is the first work of the IPL. After a cold start, it then writes a different number to each 64 KB of the main memory and reads the numbers again. `main memory: ok` is the result.

The IPL writes the [state of the hardware](hardware/ipl-handover.md#state-of-the-hardware) of the clocks, the resets and GPIO. See [Power](#power) for syscon, the clock chip and the core voltage.

The program first clears its variables, because the boot ROM copies only the data of the blocks.

## Power

`src/syscon.c` starts the port of [syscon](hardware/syscon.md) and sends two commands. The sequence comes from [the official IPL](hardware/ipl-1.50.md#5-syscon-commands). We gave the wait for an answer a limit, and an absent or incorrect answer is an error.

| Command | Use |
|---|---|
| `0x01` | The version of syscon goes to the debug port |
| `0x0E` | The reason for the start. See [Return from sleep](#return-from-sleep) |

**Two parts are not complete, because our pages do not have the facts:**

- **Core voltage.** The official IPL sets it only if bits 24 to 31 of `0x1C100040` are `0x14` or more. Our IPL then writes `core voltage: NOT SET` and continues with the voltage of the reset. The emulated chip has such a version. We do not know which value of command `0x42` belongs to each value of bits 11 to 13 of `0x1C100098`. To find it, read the register and the voltage command of the official IPL on such a chip.
- **Clock chip.** Our page has only a read of this chip, and the official IPL does not examine the result. Leaf 5 of the ID storage has the settings, but we do not know its format and the writes to the chip. Our IPL does not use the chip. To find the facts, run the official IPL with an invented leaf 5, and record its accesses to the I2C port.

The kernel starts in the emulator without these two parts. We do not know if a console needs them.

## Return from sleep

If bit 7 of the start reason is 1, the IPL does not read the flash memory. It continues the kernel, which is still in the main RAM. [Wake-up of the 1.50 kernel](hardware/wake-up-1.50.md) has the facts. `src/resume.c` does these steps:

1. It reads the hidden address and the seed from the scratchpad of syscon, and it reads the fuse ID. `src/wake.c` calculates the address.
2. It examines the address: the `jal` of the kernel and the word 0 must be there. If not, the IPL stops with an error. It does not search the RAM, and it does not start the firmware again.
3. It reads the other values from syscon and fills the structure, which is in the graphics memory.
4. It sets the same [state of the hardware](hardware/ipl-handover.md#state-of-the-hardware) as for a cold start, and jumps to the address.

The main RAM has the data of the kernel at that time, so three parts are different from a cold start:

- The IPL reads the start reason before the test of the main RAM. That test writes one word in each 64 KB, so only a cold start does it.
- `src/sha1.c` calculates the SHA-1. KIRK needs a buffer in the main RAM.
- The stack stays in the scratchpad of the CPU. The kernel restores this memory itself.

**These parts are not examined for a console:**

- The kernel calls a function of the IPL with the index of the PLL. Our function sets this index and writes it to the debug port. This is a `guess`. If the change does not end, the line also has `ERROR`, and the kernel continues.
- The memory controller starts in the same way as for a cold start. The emulator does not show an error here, because its RAM needs no controller.
- The values of the battery. The emulator has no battery.

## Flash memory

`src/nand.c` reads the pages, `src/blocks.c` finds the blocks, `src/volume.c` reads the partition and the FAT, and `src/names.c` compares the names. The layout is in [NAND image](formats/nand-image.md).

The IPL only reads. It has no function that writes or erases a page.

- One pass through the spare data of all blocks gives the place of each logical block. The IPL uses the [direct command](hardware/nand.md#direct-commands) for the spare data, because it does not move the page.
- A block with a mark, with no valid state or with a wrong ECC of the spare data is not used.
- If a logical block has two copies, the IPL uses the newer one.
- A part of a long name must have the correct number. If not, the IPL does not use the long name.
- A folder has 65536 entries or less, so a loop in its clusters ends. For a loop in the clusters of a file, the IPL reads incorrect data up to the size of the file. The signature of a module finds this. A configuration file without a `~PSP` header has no signature, so the IPL does not find it there.
- **The IPL does not correct errors with the ECC of the pages.** The emulator makes no such error.

## Blocks

`tools/ipl_blocks.py` divides the program into the [blocks](hardware/boot-rom.md#6-ipl-blocks) that the boot ROM reads. Each block is an input of [KIRK command 1](hardware/kirk.md#data-layout-of-command-1) with CMAC.

[Build and start our own IPL](build-ipl.md) has the commands and the warnings. The tool has two keys:

- **An invented key** is the default. A console does not start these blocks. The tool also writes a key file with this key for the emulator.
- **The key of the user**, with the option `--user-key`. The tool reads `kirk1` from `firmware/keys.txt`. It then writes no key file, and it refuses an output that is not in `firmware/`. A console can accept these blocks, so nobody writes them to a console or shares them.

## Tables

The header of a [module](formats/psp-module.md) needs a table of `0x90` bytes that KIRK does not hold. The IPL has none, and it shows `NO TABLE for this tag`.

`tools/ipl_blocks.py --tables TAG` reads the tables from `firmware/keys.txt`. It puts them into blocks before the program, and the boot ROM then writes them to `0x84070000`.

| Offset | Size | Contents |
|---|---|---|
| `0x00` | 4 | `TABL` |
| `0x04` | 4 | The number of the tables, 16 or less |
| `0x08` | `0x98` for each table | The tag, the number of the KIRK key, and the table |

**An image with a table contains a key of the user. Nobody can share it, and it never goes into git.** The tool refuses an output that is not in `firmware/`.

## Trials with the files of 1.50

KIRK has one key for the IPL blocks and for the modules. If the blocks of our IPL use the invented key, the modules of Sony still need the real one. **Then a start from power-on in one run is not possible.**

With the option `--user-key`, the blocks and the modules have the same key, and one run is sufficient. All results of this section are `inferred` from runs in the emulator only.

| Trial with the key of the user | Result |
|---|---|
| Start from power-on, with a prepared invented console and its settings | The logo, and then the menu, up to the end of the run at frame 1000 |
| Power-off with a long press of the power switch in the menu, and then a new start | Our IPL starts again, and the menu comes back |
| Sleep with a short press in the menu, and then a wake-up | The menu comes back, and it reacts to a button. The debug port shows `wake-up: the kernel continues` and `PLL index: 00000003` |

### Two runs with the invented key

Before the option existed, we divided the start into two runs. This way is still necessary if the blocks must have the invented key:

1. The first run uses the key file with the invented key. The boot ROM decrypts all blocks and jumps to the IPL. `--save-state` writes the state at the first instruction of the IPL.
2. The second run uses the same boot ROM and the same image, and the key file of the user. `--load-state` continues from the state.

This is possible because a [saved state](formats/saved-state.md) does not contain keys. The IPL reads no more blocks after the jump. A console has one key, and it cannot do this. A restart in the second run also fails, because the boot ROM then needs the invented key again.

| Image | Result |
|---|---|
| The files of `flash0`, and an empty `flash1` | The logo, and then the screen that tells that the settings are damaged |
| A prepared invented console with its settings | The logo, and then the menu. The background continued to move until the end of the run, at frame 1621 |

Only the table of the tag `00000000` is necessary in the two ways. The configuration file has this tag too.

We did not start a program from the menu, and we did not try other versions.

## Tests

```bash
guest/ipl/test.sh target/debug/psp
```

The script builds the IPL and starts it in the emulator, with our boot ROM and the invented key. The IPL writes its results to the debug port, and the emulator shows this text at the end. The tests compare the lines.

`tests/kernel/sleeper.c` is an invented kernel that sleeps immediately. It examines its memory and the structure after the wake-up. A second version hides a wrong address, and the IPL must then stop.

The other modules in `tests/kernel/` are an invented `sysmem` and `loadcore`. They write the values that they receive, and `loadcore` calls the decryption function of the IPL. They also write a sum of each file.

`tests/test_flash.py`, `tests/test_memory.py`, `tests/test_syscon.py`, `tests/test_power.py`, `tests/test_wake.py` and `tests/test_pll.py` examine the code on the computer, with invented images. They do not need the PSP toolchain.

`tools/check.sh` runs the script after the Rust tests, because they build the emulator. The script tells "SKIPPED" if the PSP toolchain is absent.

## Open questions

- **Does the IPL operate on a console?** We did not try it, and a trial needs the permission of the owner of that console. The invented key prevents a start.
