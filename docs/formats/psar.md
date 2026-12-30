# PSAR archive

`DATA.PSAR` is the archive in an updater. It contains the files of the firmware. Each file is compressed and encrypted.

The facts with the label `documented` come from PPSSPP, [PSARUnpack.cpp](https://github.com/hrydgard/ppsspp/blob/96a3b9134c/Core/Util/PSARUnpack.cpp). The label `inferred` means that we concluded it from the archives of 1.00 and 1.50.

## Versions

| Version | Our targets | Names of the files | Our tool |
|---|---|---|---|
| 1 | 1.00 | Full paths | Yes |
| 2 | 1.50 | Full paths | Yes |
| 3 | 2.71, 3.52, 5.50 and 6.61 | See [Version 3](#version-3). Full paths from 2.00 to 3.52, and [numbers](#name-lists) in 5.50 and 6.61 | Yes |

## Layout

All values are little-endian. The archive starts with a header of 16 bytes. After it, there are blocks with no gaps.

| Offset | Contents | Evidence |
|---|---|---|
| `0x0` | The text `PSAR` | `documented` |
| `0x4` | Version | `documented` |
| `0x8` | Size of all blocks, without this header | `inferred` |
| `0xC` | 1 in the six targets. The function is unknown | `inferred` |

The file of 1.50 has 16 more bytes after the last block. We do not know their function.

The blocks have this sequence:

1. The information block.
2. In version 2 and later, a second block. It has 40 bytes in 1.50. We do not know its function.
3. For each file, an entry block and then a content block.

## Block

A block has the same format as a [~PSP module](psp-module.md) of type 0, but it does not start with the text `~PSP`. `documented`

| Version | Tag | More encryption |
|---|---|---|
| 1 | `0x06000000` | None |
| 2 and 3 | `0x0E000000` | The bytes from `0x20` to `0x150`. Decrypt them first, with KIRK command 7 and slot `0x55` |

The size of the decrypted data is at `0xB0`. The block has `0x150` bytes and then this data, rounded up to 16 bytes. Thus it is not necessary to know the size before you read the block. `inferred`

## Information block

It has `0x110` bytes.

| Offset | Contents | Evidence |
|---|---|---|
| `0x04` | The build number in version 1. Zero in version 2 | `inferred` |
| `0x08` | The number of files, plus 1 | `inferred` |
| `0x10` | In version 2, a text with the build and the firmware version | `documented` |
| `0x90` | In version 2, the size of the second block | `documented` |

## Entry block

It has `0x110` bytes.

| Offset | Size | Contents | Evidence |
|---|---|---|---|
| `0x000` | 4 | 1, or `0xFF` for the last file | `inferred` |
| `0x004` | 252 | Name, for example `flash0:/kd/sysmem.prx` | `documented` |
| `0x100` | 4 | Zero | `documented` |
| `0x104` | 4 | Size of the content block | `documented` |
| `0x108` | 4 | Size of the file. Zero is a folder | `documented` |
| `0x10C` | 4 | `0x01010001` in all entries of versions 1 and 2. In version 3, the low byte is `0x10`, `0x11` or `0x17` for a folder, so it is probably the FAT attributes. The function of the other bytes is unknown | `inferred` |

An entry of a folder has no content block. `inferred` from version 3

The content is a zlib stream in all files of 1.00, 1.50, 2.00, 2.01, 2.50, 2.71 and 3.52, and in all files for the PSP-1000 of 5.50. `inferred`

## Version 3

Our tool reads this version from 2.00 to 2.71, 3.52, 5.50 and 6.61. The facts with no other label are `documented`.

- The blocks have the same encryption as version 2.
- The archives of 2.00, 2.01, 2.50, 2.71 and 3.52 have full paths. The IPL is one of the files. Its name is `ipl:/psp_ipl.bin`, but `ipl:/psp_nandipl.bin` in 3.52. `inferred` from these archives
- In later versions, most names are numbers. See [Name lists](#name-lists).
- Other types of compression can occur.

### Name lists

In 6.61, all names in the archive are numbers of 5 digits. Special files contain the real names, one list for each model. All facts of this section are `inferred` from the updater 6.61 and its archive, if a line has no other label.

- The entries `00001`, `00002`, `00003`, `00004`, `00007`, `00009` and `00011` are lists. `00001` is for the PSP-1000: its IPL has the name `ipl:/nandipl_01g.bin`. The other lists need module keys that our key file does not have.
- A list has DES encryption in CBC mode, with full blocks of 8 bytes. The updater program has one key and one start value for all lists, in the function at `0x1858`. The key depends on the firmware version. `documented`
- The result is a [block](#block) of type 0 without the encryption of version 2.
- The text in the block has one line for each file or folder, for example `00109,flash0:/kd/modulemgr.prx`. The lines end with CR and LF.

The list of the PSP-1000 has 331 names: 312 files for `flash0`, 11 folders for `flash0`, 7 folders for `flash1` and the IPL. The archive has 436 entries. It has all numbers of the list. The other 105 entries are the 7 lists and 98 files, probably for the other models.

5.50 also has numbers of 5 digits, and `00001` is also the list of the PSP-1000. This list has 324 names: 306 files for `flash0`, 10 folders for `flash0`, 7 folders for `flash1` and the IPL. The archive has 369 entries. We did not examine the other 45 entries. `inferred` from the updater of 5.50

#### Key of the name lists

The key is not in the project. This command reads it from the updater of the user, and adds a line to the [key file](../../firmware/README.md#keys). The name of the line has the version, for example `psar-names-550` or `psar-names-661`. The command shows no value:

```bash
python3 -I tools/name_list_key.py EBOOT.PBP
```

- The function at `0x1858` puts the key into the registers `$a2` and `$a3`, with `lui` and `ori`. `$a3` has the high half of the number, and the first byte of the key is its highest byte.
- The same function gets the address of the start value with `lui` and `addiu`. The 8 bytes are in the first segment of the program.
- The tool looks for this sequence of instructions, and not for an address. It then opens the list `00001` with the key. Only a list with a correct hash is a result.

These facts are `inferred` from the updater program of 6.61. The tool also finds the key in the updater of 5.50. We did not try other versions. An updater with full paths has no name list, and the tool then tells this.

## Results

| Updater | Files | Total size | `~PSP` modules |
|---|---|---|---|
| 1.00 | 213 | 13,896,746 bytes | 127 |
| 1.50 | 211 | 13,374,643 bytes | 125 |
| 2.00 | 249, and 16 folders | 17,882,032 bytes | 141 |
| 2.01 | 249, and 16 folders | 17,882,784 bytes | 141 |
| 2.50 | 258, and 16 folders | 18,878,074 bytes | 146 |
| 5.50, only the PSP-1000 | 307, and 17 folders | 20,267,437 bytes | 207 |
| 6.61, only the PSP-1000 | 313, and 18 folders | 20,628,624 bytes | 216 |

The files are for `flash0`. From 2.00, one more file is the IPL, and six folders are for `flash1`. All SHA-1 and CMAC values, sizes and numbers of files are correct. All modules up to 2.50 decrypt with the keys that PPSSPP contains. No module has a symbol table or debug sections.

**The 1.00 updater does not contain an IPL.** The IPL of 1.50 is not in the archive. See [NAND image](nand-image.md#ipl).

## Tool

| Command | Function |
|---|---|
| `python3 -I tools/psar.py list FILE` | Shows the names and sizes |
| `python3 -I tools/psar.py extract FILE FOLDER` | Writes the files to a new folder in `firmware/` |

The modules stay encrypted, because the console also keeps them encrypted in `flash0`. To decrypt one, use `tools/decrypt_psp.py`.

The tool writes nothing if a hash, a size, the number of files or a name is incorrect. A name must be a path on `flash0:` to `flash9:` or `ipl:`. All others are refused, so an archive cannot write to a different place. If the names are numbers, `list` shows the numbers. `extract` uses the names of the PSP-1000, and shows the numbers that have no name.

## Sources

1. PPSSPP, [`PSARUnpack.cpp`](https://github.com/hrydgard/ppsspp/blob/96a3b9134c/Core/Util/PSARUnpack.cpp): all facts with the label `documented`
2. The archives in the official updaters that the tables name, and the updater programs of 5.50 and 6.61: all facts with the label `inferred`. We examined them with `tools/psar.py`
