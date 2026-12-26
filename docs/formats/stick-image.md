# Memory Stick image

An image has the sectors of the user area of a [Memory Stick](../hardware/memory-stick-media.md) in sequence, with 512 bytes for each. The first sector is the MBR. This is the same as a direct copy of a stick on a computer. The image does not contain the [attributes](../hardware/memory-stick-media.md#attributes-in-the-emulator), so the emulator makes them. The code is `crates/console-files/src/stick_image.rs`.

**An image can contain your files, games and custom firmware. Do not share it or commit it.** Put it in `firmware/sticks/`, for example as `NAME.img`. Git ignores this folder and all `.img` files. `tools/guard.sh` also finds an image with a different name, because its first sector ends with `55 AA`.

## Use

```bash
cargo run --profile fast -p psp -- --boot BOOT_ROM firmware/nand/NAME.bin firmware/keys.txt STEPS --memory-stick firmware/sticks/NAME.img --memory-stick-changes firmware/sticks/NAME.changes
```

- **The image never changes.** The program opens it for reads only.
- **Without `--memory-stick-changes`**, the firmware can write to the stick, but the changes are lost at the end of the run.
- **With `--memory-stick-changes`**, a separate file keeps the changed sectors. The program reads and writes this file at the same times as the [NAND changes](nand-changes.md#use). Delete it to start with the image again.
- **The program inserts the stick before the first step.** `--remove-memory-stick FIRST LAST` keeps it outside from the frame `FIRST` to the frame `LAST`. The program inserts it again at the start of the next frame, with its changes. If `FIRST` is 1, the run starts without the stick. You can use the option more than one time.
- **The [menu bar](../menu-bar.md) of the window** can also remove the stick and insert it again. The last change wins.
- **Saved states.** A [state](../design.md#saved-states) does not have the changes to the stick, but it identifies them. If the firmware changed the stick before the save, the load needs a file with equal changes. If the stick was outside at the save, the load also needs the same `--remove-memory-stick`.

## Make an image from a folder

```bash
python3 -I tools/stick_image.py FOLDER firmware/sticks/NAME.img
```

The contents of the folder become the root of the stick. For example, a program goes in `FOLDER/PSP/GAME/NAME/EBOOT.PBP`. The tool needs only Python.

- **Size.** The image has the smallest size that is sufficient: 128 MB, or a larger power of two up to 32,768 MB. `--megabytes 4096` selects a size. The file is sparse, so it uses only the space of its contents if your file system permits this.
- **Partition.** An MBR has one active partition, which starts at sector 2048.
- **File system.** Up to 2048 MB it is FAT16 (type 6), and above this it is FAT32 (type `0x0C`). A cluster has 32 KiB, or 16 KiB for 128 MB. With 32 KiB, a 128 MB stick has less than 4086 clusters, and [the driver](../hardware/memory-stick-media.md#file-system) then reads FAT12.
- **No evidence from 1.50 for these sizes.** We selected them. The firmware does not make a volume, because [the stick does this](../hardware/memory-stick-media.md#format). "Format Memory Stick" keeps the partition and the cluster size of the image.
- **Dates.** All files have the date 1980-01-01, so equal folders give equal images.
- **The tool refuses** links, special files, files of 4 GiB or more, and names that FAT cannot have. Two names in a folder that are different only in upper and lower case are also an error. For FAT16, the root can have 512 entries of 32 bytes, and a long name uses more than one.
- **An existing file stays.** The tool does not replace an image. After an error, it removes the incomplete one.

There is no tool that gets the files out of an image yet.

## Changes

This code is `crates/console-files/src/stick_changes.rs`. All numbers are little-endian and 32 bits long.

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

## Sources

The format of the changes is our own. All facts about it come from our code, `crates/console-files/src/stick_changes.rs`.

An image has the format of a usual disk with an MBR and a FAT file system. The facts about our images come from our code, `tools/stick_image.py` and `crates/console-files/src/stick_image.rs`. The page about the [Memory Stick](../hardware/memory-stick-media.md#sources) has the sources for what the firmware accepts.
