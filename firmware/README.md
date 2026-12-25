# Your firmware files

Git ignores all files in this folder, but not this one. You do not need them for usual development. Put them in the main folder only. All worktrees read them from there.

| Path | Contents | Use |
|---|---|---|
| `updaters/*.PBP` | Sony updater `EBOOT.PBP` files, with names of your choice | Firmware suite |
| `keys.txt` | KIRK keys. See [Keys](#keys) | Decrypts updaters and IPLs |
| `bootrom.bin` | A 4096-byte dump of the boot ROM | Optional. The 2.60 IPL needs it |
| `vfpu/*.bin` | Files of the [VFPU recorder](../tools/vfpu_record/README.md) | Optional. See [Recording of the VFPU](../docs/testing.md#recording-of-the-vfpu) |
| `consoles/NAME/` | All files of one console. See [Files of a console](../docs/playing.md#files-of-a-console) | Optional |
| `nand/*.bin` | A NAND dump with spare data. For a PSP-1000 this is 34,603,008 bytes | Optional |
| `suite/` | Files of the [firmware suite](../docs/testing.md#tier-3-firmware-suite), which keeps them only after a failure or an update. Also the output of each run of the [feature suite](../docs/feature-suite.md), in `features-*` | You can remove them |
| `states/*.state` | [Saved states](../docs/formats/saved-state.md) of the machine. The emulator writes these files | Optional |
| `nand/*.changes` | The changes that a program made to the NAND. The emulator writes this file | Optional |
| `sticks/*.img` | [Memory Stick images](../docs/formats/stick-image.md) | Optional |
| `sticks/*.changes` | The changes that a program made to a Memory Stick. The emulator writes this file | Optional |

A NAND dump contains data that identifies your console. Do not share it. This is also true for a file with [NAND changes](../docs/formats/nand-changes.md) or a [saved state](../docs/formats/saved-state.md).

To list the files that the suite can use, run this command:

```bash
python3 -I tools/fw_inventory.py
```

## Keys

`keys.txt` is a text file with one key on each line, as `name = value`. The value is hexadecimal. A line that starts with `#` is a comment.

| Name | Size in bytes | Use |
|---|---|---|
| `kirk1` | 16 | The fixed key of KIRK command 1 |
| `kirk1-ecdsa` | 147 | Seven numbers of 21 bytes: `p`, `a`, the order, the base point and the public point. They verify signatures |
| `kirk17-curve` | 105 | Optional. Five numbers of 21 bytes: `p`, `a`, the order and the base point. [KIRK command 17](../docs/hardware/kirk.md#data-layout-of-command-17) uses them, and 6.61 needs this command |
| `kirk7-NN` | 16 | Key number `NN` of KIRK command 4 and command 7 |
| `kirk18` | 16 | Optional. The key of one console for [KIRK command 18](../docs/hardware/kirk.md#data-layout-of-command-18). No command of this project makes it |
| `module-TTTTTTTT-NN` | 144 | The table for `~PSP` modules with tag `TTTTTTTT`. It uses the key `kirk7-NN` |
| `psar-names-NNN` | 16 | Optional. The DES key of the [name lists](../docs/formats/psar.md#name-lists) in the updater of version N.NN, and then the start value. The emulator does not use it |
| `module-console-1`, `module-console-2` | 16 | The two constants of the [layer of the console](../docs/formats/psp-module.md#layer-of-the-console). An image of 2.00 or later needs them |

`NN` and `TTTTTTTT` are hexadecimal. The page [~PSP module](../docs/formats/psp-module.md) tells how a tool uses them.

If you have the source of PPSSPP, this command makes the file:

```bash
python3 -I tools/ppsspp_keys.py PPSSPP_FOLDER
```

The command does not write over an existing file. Do not share `keys.txt`.
