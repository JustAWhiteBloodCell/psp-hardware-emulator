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
| 4 | The IPL decrypts the modules | Complete, with invented modules |
| 5 | The IPL jumps to the kernel | Open |

## Memory

| Address | Contents |
|---|---|
| `0x84000000` | The IPL, in the graphics memory. The boot ROM copies it to this address and jumps to it. The main memory does not operate at that time |
| `0x80013F00` | The start of the stack, which grows down. This is in the scratchpad |

The [sequence of the memory controller](hardware/memory-controller.md) is the first work of the IPL. It then writes a different number to each 64 KB of the main memory and reads the numbers again. `main memory: ok` is the result.

The IPL does not start GPIO, syscon, the clock chip or the core voltage. The hand-over to the kernel will show if the kernel needs them.

The program first clears its variables, because the boot ROM copies only the data of the blocks.

## Flash memory

`src/nand.c` reads the pages, `src/blocks.c` finds the blocks, `src/volume.c` reads the partition and the FAT, and `src/names.c` compares the names. The layout is in [NAND image](formats/nand-image.md).

The IPL only reads. It has no function that writes or erases a page.

- One pass through the spare data of all blocks gives the place of each logical block.
- A block with a mark, with no valid state or with a wrong ECC of the spare data is not used.
- If a logical block has two copies, the IPL uses the newer one.
- **The IPL does not correct errors with the ECC of the pages.** The emulator makes no such error.

For each file, the IPL writes the size and a sum to the debug port. The sum starts with 0. For each byte, it is the sum times 31, plus the byte, in 32 bits.

## Blocks

`tools/ipl_blocks.py` divides the program into the [blocks](hardware/boot-rom.md#6-ipl-blocks) that the boot ROM reads. Each block is an input of [KIRK command 1](hardware/kirk.md#data-layout-of-command-1) with CMAC.

**The tool has only an invented key, and no option for a different one.** Thus the blocks do not start on a console. The tool also writes a key file with this key for the emulator.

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

KIRK has one key for the IPL blocks and for the modules. The blocks of our IPL use the invented key, and the modules of Sony use the real one. **Thus a start from power-on in one run is not possible.** It needs blocks with the real key. This is a decision of the owner, because such blocks can also start on a console.

For our trials, we divide the start into two runs of the emulator:

1. The first run uses the key file with the invented key. The boot ROM decrypts all blocks and jumps to the IPL. `--save-state` writes the state at the first instruction of the IPL.
2. The second run uses the same boot ROM and the same image, and the key file of the user. `--load-state` continues from the state.

This is possible because a [saved state](formats/saved-state.md) does not contain keys. The IPL reads no more blocks after the jump.

**This is only a method for our trials.** A console has one key, and it cannot do this.

## Tests

```bash
guest/ipl/test.sh target/debug/psp
```

The script builds the IPL and starts it in the emulator, with our boot ROM and the invented key. The IPL writes its results to the debug port, and the emulator shows this text at the end. The tests compare the lines.

`tests/test_flash.py` and `tests/test_memory.py` examine the code on the computer, with invented images. They do not need the PSP toolchain.

`tools/check.sh` runs the script after the Rust tests, because they build the emulator. The script tells "SKIPPED" if the PSP toolchain is absent.

## Open questions

- **Does the IPL operate on a console?** We did not try it, and the invented key prevents it.
