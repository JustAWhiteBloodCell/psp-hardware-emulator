# Memory Stick image

An image has the sectors of the user area of a [Memory Stick](../hardware/memory-stick-media.md) in sequence, with 512 bytes for each. The first sector is the MBR. This is the same as a direct copy of a stick on a computer. The image does not contain the [attributes](../hardware/memory-stick-media.md#attributes-in-the-emulator), so the emulator makes them. The code is `crates/psp/src/stick_image.rs`.

**An image can contain your files, games and custom firmware. Do not share it or commit it.** Put it in `firmware/sticks/`, for example as `NAME.img`. Git ignores this folder and all `.img` files. `tools/guard.sh` also finds an image with a different name, because its first sector ends with `55 AA`.

## Use

```bash
cargo run --profile fast -p psp -- --boot BOOT_ROM firmware/nand/NAME.bin firmware/keys.txt STEPS --memory-stick firmware/sticks/NAME.img --memory-stick-changes firmware/sticks/NAME.changes
```

- **The image never changes.** The program opens it for reads only.
- **Without `--memory-stick-changes`**, the firmware can write to the stick, but the changes are lost at the end of the run.
- **With `--memory-stick-changes`**, a separate file keeps the changed sectors. The program reads and writes this file at the same times as the [NAND changes](nand-changes.md#use). Delete it to start with the image again.
- **The program inserts the stick before the first step.** It cannot remove the stick during the run.
- **Saved states.** A [state](../design.md#saved-states) does not have the changes to the stick, but it identifies them. If the firmware changed the stick before the save, the load needs a file with equal changes.

## Changes

This code is `crates/psp/src/stick_changes.rs`. All numbers are little-endian and 32 bits long.

| Offset | Size | Contents |
|---|---|---|
| `0x00` | 8 | The magic value `PSPMSCHG` |
| `0x08` | 4 | The version of the format: 1 |
| `0x0C` | 4 | The number of sectors of the image |
| `0x10` | 20 | The SHA-1 of the old contents. See below |
| `0x24` | 4 | The number of changed sectors |
| `0x28` | 516 for each sector | The sector number, then 512 data bytes |
| At the end | 20 | The SHA-1 of all bytes before it |

- **A sector is in the file only if its bytes are different from the image.**
- **The old contents** are sector 0 of the image, and then the sectors of the image that have changes. The SHA-1 of a complete stick is slow, so the file does not have it.
- **A different image is an error.** Each change to a FAT file system also changes its tables. Thus the old contents are different if the two changed the same part. If you changed a different part of the image, the program cannot find this. Delete the changes after you make a new image.

## Errors

The run does not start in these conditions:

- The size of the image is 0, or it is not a multiple of 512 bytes.
- The file with the changes is damaged, has a different version or is for a different image.
- There is a file for changes, but no image.

A failure during the write keeps the old file, as for the [NAND changes](nand-changes.md#errors).
