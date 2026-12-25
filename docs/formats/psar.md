# PSAR archive

`DATA.PSAR` is the archive in an updater. It contains the files of the firmware. Each file is compressed and encrypted.

The facts with the label `documented` come from PPSSPP, [PSARUnpack.cpp](https://github.com/hrydgard/ppsspp/blob/96a3b9134c/Core/Util/PSARUnpack.cpp). The label `inferred` means that we concluded it from the archives of 1.00 and 1.50.

## Versions

| Version | Our targets | Names of the files | Our tool |
|---|---|---|---|
| 1 | 1.00 | Full paths | Yes |
| 2 | 1.50 | Full paths | Yes |
| 3 | 2.71, 3.52, 5.50 and 6.61 | See [Version 3](#version-3). Full paths in 2.71 | No |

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
| 2 | `0x0E000000` | The bytes from `0x20` to `0x150`. Decrypt them first, with KIRK command 7 and slot `0x55` |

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
| `0x10C` | 4 | `0x01010001` in all entries. The function is unknown | `inferred` |

The content is a zlib stream in all files of 1.00 and 1.50. `inferred`

## Version 3

Our tool does not support this version. A temporary script read the archives of 2.71 and 6.61. The facts with no other label are `documented`.

- The blocks have the same encryption as version 2.
- The archive of 2.71 has 291 files with full paths. The IPL is one of them, with the name `ipl:/psp_ipl.bin`. `inferred` from the 2.71 archive
- In later versions, most names are numbers. Special files in the archive contain lists of the real names, one list for each model.
- These lists have DES encryption, and the key depends on the firmware version.
- Other types of compression can occur.

## Results

| Updater | Files | Total size | `~PSP` modules |
|---|---|---|---|
| 1.00 | 213 | 13,896,746 bytes | 127 |
| 1.50 | 211 | 13,374,643 bytes | 125 |

All files are for `flash0`. All SHA-1 and CMAC values, sizes and numbers of files are correct. All modules decrypt with the keys that PPSSPP contains. No module has a symbol table or debug sections.

**The 1.00 updater does not contain an IPL.** The IPL of 1.50 is not in the archive. See [NAND image](nand-image.md#ipl).

## Tool

| Command | Function |
|---|---|
| `python3 -I tools/psar.py list FILE` | Shows the names and sizes |
| `python3 -I tools/psar.py extract FILE FOLDER` | Writes the files to a new folder in `firmware/` |

The modules stay encrypted, because the console also keeps them encrypted in `flash0`. To decrypt one, use `tools/decrypt_psp.py`.

The tool writes nothing if a hash, a size, the number of files or a name is incorrect. It does not support a folder entry, because 1.00 and 1.50 have none.
