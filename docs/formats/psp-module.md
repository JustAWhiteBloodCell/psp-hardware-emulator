# ~PSP module

A `~PSP` file is an encrypted program or module. It has a header of `0x150` bytes and then the encrypted data. The updaters contain one as `DATA.PSP`.

This page describes the formats of type 0 and [type 1](#type-1). The updater programs of our six targets use it, with tag `0x0B000000`. The modules in the archives of 2.00, 2.01 and 2.50 have type 1. The 216 modules for the PSP-1000 in the archive of 6.61 have [type 9](#type-9). The other types put the header fields in different locations.

## Evidence

All facts on this page are `documented`. The source is PPSSPP [1], if a section gives no other label or source. Our tool uses these facts, and all hashes and signatures agree for the six targets. We did not measure this on a console.

## Header

All values are little-endian.

| Offset | Size | Contents |
|---|---|---|
| `0x00` | 4 | The text `~PSP` |
| `0x04` | 2 | Module attributes |
| `0x06` | 2 | Compression. It is 0 in the six targets. If bit 0 is 1, the decrypted program is a gzip file, as in most kernel modules of 1.50 |
| `0x0A` | 28 | Module name |
| `0x28` | 4 | Size of the program, after the decompression if it is a gzip file. The size before it is in the [KIRK header](#second-layer) |
| `0x2C` | 4 | Size of this file |
| `0x7C` | 1 | Decrypt mode. It is 12 in the six targets |
| `0x80` | `0x50` | The last part of the KIRK header. It is partially encrypted |
| `0xD0` | 4 | Tag. It selects the keys |
| `0xD4` | `0x14` | SHA-1 of the header |
| `0xE8` | `0x28` | Other data. The SHA-1 includes it |
| `0x110` | `0x40` | The first part of the KIRK header. It is encrypted |
| `0x150` | | The encrypted program |

## First layer

This layer hides the KIRK header. Each tag has a table of `0x90` bytes and a key number for KIRK command 7. This command is AES-128 in CBC mode with an IV of zero.

1. Join the bytes from `0x110` to `0x150` and the bytes from `0x80` to `0xD0`. The result is a block of `0x90` bytes.
2. Calculate the SHA-1 of this data, in this sequence:
   1. The first `0x14` bytes of the table.
   2. The header from `0xE8` to `0x110`.
   3. The block.
   4. The header from `0x00` to `0x80`.
3. Compare the result with the SHA-1 at `0xD4`.
4. XOR the first `0x70` bytes of the block with the table from `0x14`.
5. Decrypt these `0x70` bytes with KIRK command 7.
6. XOR them with the table from `0x20`.

The last `0x20` bytes of the block are not encrypted. The block is now a header for KIRK command 1.

### Type 1

Type 1 has one more step before the first layer. It uses the same table and the same key number.

1. Join the bytes from `0xD4` to `0x150` and the bytes from `0x80` to `0xD0`. The result has `0xCC` bytes.
2. Decrypt `0xA0` bytes from the offset `0x0C` of this data, with KIRK command 7.
3. Put the result back into the two ranges. The header now has type 0.

The header does not show its type to us. The tool first examines the SHA-1 as type 0, and then as type 1.

### Type 9

The number of this type is from PPSSPP. It uses the same table and key number, but the fields are in different locations.

| Offset | Size | Contents |
|---|---|---|
| `0x80` | `0x30` | Bytes 0 to `0x2F` of the hidden keys |
| `0xB0` | `0x10` | The sizes, which go to `0x70` in the KIRK header |
| `0xC0` | `0x10` | Bytes `0x30` to `0x3F` of the hidden keys |
| `0xD0` | 4 | Tag |
| `0xD4` | `0x30` | 0 |
| `0x104` | `0x28` | An ECDSA signature. Our tool does not examine it |
| `0x12C` | `0x14` | SHA-1 of the header |
| `0x140` | `0x10` | A number that we do not know |

1. Join the number, the SHA-1 and the hidden keys. The result has `0x64` bytes. Decrypt the first `0x60` bytes with KIRK command 7.
2. Calculate the SHA-1 of this data: the tag, the first `0x10` bytes of the table, `0x58` bytes with the value 0, the number, the hidden keys, the sizes, and the header from `0x00` to `0x80`. Compare it with the decrypted SHA-1.
3. XOR the hidden keys with the table from `0x10`. Decrypt them with KIRK command 7, and XOR them with the table from `0x50`.
4. Make a header for KIRK command 1 with these keys, the mode 1 and the sizes. All other bytes are 0, so it uses CMAC.

The tool uses type 9 if the bytes from `0xD4` to `0x104` are 0. In 6.61, the SHA-1 and the two CMAC values agree for all 216 modules.

## Layer of the console

From 2.00, modules in `flash0` of a console have one more layer around the header. `inferred` from the loader of 2.50 at `0x88401FFC` The bytes from `0x80` to `0x150` have it, and the program after the header does not.

To remove the layer:

1. XOR the `0xD0` bytes with the first constant. It has 16 bytes, and it repeats.
2. Decrypt the result with [KIRK command 8](../hardware/kirk.md#data-layout-of-commands-5-and-8). The key is different for each console.
3. XOR the result with the second constant.
4. Put the first `0x40` bytes at `0x110`, and the other `0x90` bytes at `0x80`.

### Modules that need the layer

The updater writes the modules without the layer in its archive, so our tool must know where to put it. There are two rules. All facts are `inferred` from the modules in the updaters, and from starts in the emulator.

| Firmware | Modules of `flash0` with the layer |
|---|---|
| 1.00 to 1.52 | None |
| 2.00 to 2.71 | The lists, and the modules that a list marks with `$` |
| 2.80 and later | All encrypted modules, and also the lists |

**2.00 to 2.71.** The lists `kd/pspbtcnf*.txt` show the modules. `inferred` from the loader of 2.50 at `0x88400944` and `0x884016D0`

- A `$` before the path of a module means that it has the layer. The kernel removes the layer only from these modules. Each other module with the layer gives the error `0x80020148`.
- The lists themselves and `kd/pspcnf_tbl.txt` always have it.
- 2.50 has the layer on 65 of its modules in the list for the menu. For example, `chkreg.prx` and the user modules have no `$`.
- No list names the modules that the kernel loads later. They have no layer.
- With the layer on all encrypted modules, the pictures of 2.50 and 2.71 stay black. With this rule, the two versions get to their first page.

**2.80 and later.** The module manager examines the file before it loads a module.

- Five of its load functions send the ioctl `0x00208082` to the open file. If the driver refuses it, the function sets bit 0 of a word in its data. Then `loadcore` removes the layer from the module, and a module without the layer is an error. In 6.61, the ioctl is at `0x8805D51C`, and `loadcore` reads the result at `0x8801C8D0`.
- The driver of `flash0`, `lfatfs.prx`, does not have this ioctl up to 3.40. From 3.50, it accepts the ioctl only in a special condition, which is not true for `flash0`.
- From 2.80, no list has an encrypted module without the `$`. We examined 2.80, 3.03, 3.40, 6.00 and 6.61. In 2.00, 2.50 and 2.71, the lists have such modules.
- A module of 6.61 without the layer gives the error `0x80020148`, at `0x880608B0`. The menu then does not load `opening_plugin.prx`, and the picture stays black.
- With the layer on all 216 encrypted modules, 6.61 [gets to its menu](../targets.md#firmware-661-without-a-custom-firmware).

**Custom firmware.** The modules of ARK-4 also start with `~PSP`, but they have the tag `0xDADADAF0`. Its installer copies them with no change, so our tool puts no layer on modules with this tag.

**Test with a console.** On 2026-12-29, we compared `flash0` of a PSP-1001 with the official 6.61 with the files of its updater. The [page about the NAND](../hardware/nand.md#test-with-a-dump-of-a-psp-1001) tells how we read it. These facts are `verified` for this model and version:

- All 216 encrypted modules have the layer, and this set of names is equal to the set of our rule. Not one encrypted module is without it.
- Each of the 216 files differs from the updater only between `0x80` and `0x150`. The bytes from `0xD4` to `0x104` are 0 in the updater and not 0 on the console.
- The other 96 files are equal. No file is additional or absent.

This test needs no key, and we did not remove the layer.

**What we do not know.** A console confirms only 6.61. The rule for 2.00 to 2.71 has no console test. For the other versions from 2.80, only starts of 3.52 and 5.50 with the layer on all encrypted modules agree with the rule. For 3.52 and 5.50, we did not try a correct image with the layer on fewer modules. We did not examine the modules of the other versions from 3.70 to 5.55. The same test with a NAND of a different version gives the answer.

### Binary list

From 3.50, the only list for the PSP-1000 is `kd/pspbtcnf.bin`. `boot2` of 6.61 starts KIRK command 8 for it, and refuses it without the layer. `inferred` from `boot2` Our tool does not need the contents of this list. This is the format in 6.61. 3.52 has a different first word.

All values have 32 bits and are little-endian. `documented` [2], and the list of 6.61 agrees.

| Offset | Contents |
|---|---|
| `0x00` | `0x0F803001` |
| `0x20` | Offset of the module entries |
| `0x24` | Number of the module entries |
| `0x30` | Offset of the names |

Each entry has 32 bytes. The first word is the offset of the path from the start of the names. The path stops with a byte 0. Bit 31 of the third word is the `$` mark. The list of 6.61 has 76 entries. Only the two entries for a file `dummy_anchor` have no mark, and the archive does not contain this file.

The updater must also put the layer on the modules that it writes. We did not examine this. If the firmware later writes modules with KIRK command 5, it uses the same key.

The modules in an updater do not have this layer. `tools/nand_image.py` adds it for the [emulated console](../hardware/kirk.md#key-of-the-console).

## Second layer

KIRK command 1 gets the header from the first layer, the first `0x80` bytes of the module and the encrypted program. It ignores the `0x80` bytes when it decrypts, but the hashes include them.

| Offset | Contents with CMAC | Contents with ECDSA |
|---|---|---|
| `0x00` | AES key, encrypted | AES key, encrypted |
| `0x10` | CMAC key, encrypted | Signature of the header, 40 bytes |
| `0x20` | CMAC of the header | |
| `0x30` | CMAC of the header and data | |
| `0x38` | | Signature of the header and data, 40 bytes |
| `0x60` | Mode. It must be 1 | The same |
| `0x64` | 0 | 1 |
| `0x70` | Size of the program | The same |
| `0x74` | Offset of the program after this header | The same |

The two encrypted keys use the fixed key of KIRK command 1. The hashes start at `0x60`. The first one stops at `0x90`. The second one stops at the end of the data, which has full blocks of 16 bytes.

ECDSA uses a curve of 160 bits and SHA-1. Each signature is `r` and then `s`, with the high byte first.

## Program

The decrypted program is an ELF file for a little-endian MIPS CPU, with the type `0xFFA0`. All facts of this section are `inferred` from `sysmem.prx` and `loadcore.prx` of 1.50. The official kernel starts after we load the two modules in this way.

- The segments have addresses from 0. Add the load address to each one.
- The physical address of the first segment is not an address. It is the place of the module information in the file. Bit 31 is 1 in the two modules.
- The module information has `0x34` bytes:

| Offset | Size | Contents |
|---|---|---|
| `0x00` | 2 | Attributes |
| `0x02` | 2 | Version |
| `0x04` | 28 | Name |
| `0x20` | 4 | Value for `$gp` |
| `0x24`, `0x28` | 4 each | Start and end of the export table |
| `0x2C`, `0x30` | 4 each | Start and end of the import table |

### Relocations

A section of the type `0x700000A0` is a list of relocations. Each one has 8 bytes:

| Offset | Size | Contents |
|---|---|---|
| `0x00` | 4 | The place, from the start of a segment |
| `0x04` | 1 | The type |
| `0x05` | 1 | The number of the segment of the place |
| `0x06` | 1 | The number of the segment of the target |
| `0x07` | 1 | 0 |

The instruction or word has the address from the start of the segment of the target. Add the address of this segment in the memory:

| Type | Change |
|---|---|
| 2 | A word of 32 bits |
| 4 | The 26 bits of a jump. They are the address divided by 4 |
| 5 | The high half of an address. The low half is in the next relocation of type 6, and it has a sign. Thus the high half can need one more |
| 6 | The low half of an address |

The two modules have no other types.

## Images of the Media Engine

The files `meimg.img`, `me_sdimg.img` and `me_blimg.img` in `kd/resource` are programs for the [Media Engine](../hardware/media-engine.md#start-of-661). They have the same encryption as a module, but the text `~PSP` is absent: the first `0x80` bytes are 0. The tag is `0x862648D1`. All header checks of the files of 2.50, 2.71 and 6.61 are correct with our tool. `inferred` from these files

The decrypted data has no ELF header. It is one or two compressed parts. 2.50 uses gzip. In 6.61, each part starts with the text `KL4E`, and `sysmem.prx` has the function that unpacks it. 65 modules of 6.61 also have this compression. We did not write a tool for it. For our examination, the emulator ran this function of the firmware on the files.

## Results

The updater program is an ELF file for each target. The size agrees with the header.

| Updater | Hash of the KIRK header and data |
|---|---|
| 1.00, 1.50, 2.71, 3.52, 5.50 | CMAC, correct |
| 6.61 | ECDSA, correct |

## Tool

Get the keys first. See [firmware/README.md](../../firmware/README.md#keys). Then extract `DATA.PSP` from the updater and run this command:

```bash
python3 -I tools/decrypt_psp.py firmware/DATA.PSP firmware/updater.elf
```

The tool writes only into the firmware folder of the main folder, and not over an existing file. In a worktree, give the full path. It stops if a hash or signature is incorrect. It does not decompress a program.

The tool uses `libcrypto` from OpenSSL for AES, because Python has no AES.

## Sources

1. PPSSPP, [`PrxDecrypter.cpp`](https://github.com/hrydgard/ppsspp/blob/96a3b9134c/Core/ELF/PrxDecrypter.cpp), [`PrxDecrypter.h`](https://github.com/hrydgard/ppsspp/blob/96a3b9134c/Core/ELF/PrxDecrypter.h) and [`kirk_engine.c`](https://github.com/hrydgard/ppsspp/blob/96a3b9134c/ext/libkirk/kirk_engine.c): the header, the types and the two layers. These files contain keys. Our pages and tools do not
2. ARK-4, [`btcnf.py`](https://github.com/PSP-Archive/ARK-4/blob/7c03c3735503dc3fad999f4687b890fefef6467d/contrib/PC/btcnf/btcnf.py#L33-L138): the [binary list](#binary-list)
3. `sysmem.prx` and `loadcore.prx` of 1.50: the [program](#program) and its relocations
4. The loaders of 2.50, `boot2` of 6.61, and `modulemgr.prx`, `loadcore.prx` and `lfatfs.prx` of the updaters that the section names: the [layer of the console](#layer-of-the-console)
5. The modules in the official updaters that this page names: the [results](#results) and the [images of the Media Engine](#images-of-the-media-engine)
