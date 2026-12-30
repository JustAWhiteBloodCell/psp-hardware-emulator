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

`keys.txt` is a text file with one key on each line, as `name = value`. The value is hexadecimal. A line that starts with `#` is a comment. Do not share this file. The project has no keys, also not in its tests and pages.

This command tells which names your file has, what each absent name prevents, and for which firmware versions the file is sufficient. It shows no value:

```bash
python3 -I tools/check_keys.py
```

### Names

`NN` and `TTTTTTTT` are hexadecimal. `NN` is a key number of KIRK, and `TTTTTTTT` is the tag of a module. The page [~PSP module](../docs/formats/psp-module.md) tells how a tool uses them.

| Name | Bytes | What needs it | Necessary for |
|---|---|---|---|
| `kirk1` | 16 | KIRK command 1: the IPL blocks and each module | All versions |
| `kirk7-NN` | 16 | KIRK command 4 and command 7 | All versions, but not with all numbers. See [the next table](#names-for-each-version) |
| `module-TTTTTTTT-NN` | 144 | The first layer of the modules with this tag. It uses `kirk7-NN` | All versions, with different tags |
| `module-console-1`, `module-console-2` | 16 | The [layer of the console](../docs/formats/psp-module.md#layer-of-the-console) in a NAND image | 2.00 and later |
| `kirk1-ecdsa` | 147 | Programs with an ECDSA signature. Seven numbers of 21 bytes: `p`, `a`, the order, the base point and the public point | 5.50 and 6.61. The files of 1.50 to 2.50 have no such signature |
| `kirk17-curve` | 105 | [KIRK command 17](../docs/hardware/kirk.md#data-layout-of-command-17). Five numbers of 21 bytes: `p`, `a`, the order and the base point | 6.61 |
| `psar-names-NNN` | 16 | The [name lists](../docs/formats/psar.md#name-lists) in the updater of version N.NN. The DES key, and then the start value | 5.50 and 6.61, each with its own line. The emulator does not use it |
| `kirk18` | 16 | [KIRK command 18](../docs/hardware/kirk.md#data-layout-of-command-18). This is the key of one console | Optional. No version needs it for the menu |

### Names for each version

| Firmware | Tables | More key numbers | Other names |
|---|---|---|---|
| All | `module-0e000000-51` | `55` | `kirk1` |
| 1.50 to 1.52 | `module-00000000-42`, `module-02000000-45`, `module-03000000-46`, `module-0b000000-4e` | | |
| 2.00 to 2.50 | `module-4467415d-59`, `module-207bbf2f-5a`, `module-3ace4dce-5b` | | The two names `module-console-` |
| 2.71 | `module-16d59e03-62` | All | The two names `module-console-` |
| 3.52 | | All | The two names `module-console-` |
| 5.50 | `module-0b000000-4e` | All | The two names `module-console-`, `kirk1-ecdsa` and `psar-names-550` |
| 6.61 | `module-0b000000-4e` | All | The two names `module-console-`, `kirk1-ecdsa`, `kirk17-curve` and `psar-names-661` |

Each table also needs the key `kirk7-NN` with the number at the end of its name. We decrypted all modules of 1.50 to 1.52, 2.00, 2.01 and 2.50, and recorded which names the tools used. For 2.71, 3.52, 5.50 and 6.61, we recorded the names for the setup only. The firmware brings the tables of its own modules, so the setup does not need `module-4c9494f0-43`, `module-380290f0-5a` and `module-457b90f0-5b`. Only a person who wants to decrypt these modules with `tools/decrypt_psp.py` needs them. A program or a game can use more key numbers. 2.71, 3.52, 5.50 and 6.61 also need a [dump of the boot ROM](../docs/dump-your-boot-rom.md), or 6.61 needs [files of ARK-4](../docs/targets.md#firmware-661-with-ark-4). The table of 2.71 is for the list of the modules, which tells the modules with the [layer of the console](../docs/formats/psp-module.md#layer-of-the-console). We did not examine which key numbers the running 2.71, 3.52 and 5.50 use.

### Where to get them

If you have the source of PPSSPP, this command makes the file:

```bash
python3 -I tools/ppsspp_keys.py PPSSPP_FOLDER
```

We used the commit `96a3b9134c` of PPSSPP, from 2026-11-26. A different version can have other names in its source, and the command then tells an error. The command does not write over an existing file.

| Names | From the command |
|---|---|
| `kirk1`, `kirk1-ecdsa`, `kirk17-curve` | Yes |
| `kirk7-00` to `kirk7-7f` | Yes, all 128 |
| 18 tables | Yes. These are all tables for 1.50 to 2.50, but none for the modules of 6.61 |
| `module-console-1`, `module-console-2` | Yes |
| The three tables for the modules of 6.61 | No. We have no command for them, and the setup does not need them |
| `module-16d59e03-62` | No. We have no command for it. Without it, the setup of 2.71 stops and tells its name |
| `psar-names-550`, `psar-names-661` | No. The updater program of each version contains its key, and [`tools/name_list_key.py`](../docs/formats/psar.md#key-of-the-name-lists) reads it from your updater |
| `kirk18` | No. It is in the hardware of one console, and we have no command for it |

**Thus the commands of this repo make all necessary keys for 1.50 to 2.50, for 3.52, for 5.50 and for 6.61.** [Step 4 of the setup](../docs/setup.md#4-make-the-key-file) has all commands, also for the download of the PPSSPP source.
