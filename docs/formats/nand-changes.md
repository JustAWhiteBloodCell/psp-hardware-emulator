# NAND changes

This file keeps the changes that a program makes to the NAND. The emulator never changes the [NAND image](nand-image.md) of the user. The format is our own. The code is `crates/psp/src/nand_changes.rs`.

**The file contains data of Sony, and it can identify a console. Do not share it or commit it.** Put it in `firmware/nand/`, for example as `NAME.changes`. Git ignores this folder, and `tools/guard.sh` finds the file by its first bytes.

## Use

```bash
cargo run --profile fast -p psp -- --boot BOOT_ROM firmware/nand/NAME.bin firmware/keys.txt STEPS --nand-changes firmware/nand/NAME.changes
```

- **Start.** If the file exists, the program puts its pages over the image in the memory. If it does not exist, there are no changes yet.
- **End.** The program writes the file after the last step, after a stop of the CPU, and when the user closes the window during the run. It also writes the file after Ctrl+C (SIGINT) and SIGTERM. The program stops at the end of the present frame. SIGKILL stops it immediately, and the program then does not write the file.
- **During a run with `--window`**, the program also writes the file some time after the last write to the NAND. See [Files during the run](../design.md#files-during-the-run).
- **Later runs.** The new file has the changes of all runs. Delete it to start with the image again.
- **Without the option**, the changes are lost at the end of the run.
- **One run at a time.** If two runs use the same file, only the changes of the last one stay.

## Layout

All numbers are little-endian and 32 bits long.

| Offset | Size | Contents |
|---|---|---|
| `0x00` | 8 | The magic value `PSPNANDC` |
| `0x08` | 4 | The version of the format: 1 |
| `0x0C` | 20 | The SHA-1 of the image file |
| `0x20` | 4 | The number of pages |
| `0x24` | 532 for each page | The page number, then 512 data bytes and 16 spare bytes |
| At the end | 20 | The SHA-1 of all bytes before it |

- **A page is in the file only if its bytes changed.** The IPL erases many empty blocks at each start, and these are not changes.
- **An erased block** has its pages in the file, with `0xFF` in all bytes. Pages that were empty before are absent.
- **SHA-1** identifies the image and finds damage. It does not protect against a person who changes the file. `psp-core` has SHA-1 for KIRK, so this needs no new code.

## Errors

The run does not start if the file is damaged, has a different version or is for a different image. The program first writes a new file with `.new` at the end of its name. Then it renames this file. Thus a failure during the write keeps the old file.

## Sources

The format is our own. All facts come from our code, `crates/psp/src/nand_changes.rs`. There are no outside sources.
