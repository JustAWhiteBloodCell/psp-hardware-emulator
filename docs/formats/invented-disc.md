# Invented disc

`tools/invented_disc.py` makes a small [disc image](../hardware/umd.md#disc-image) for tests. All its contents are invented, so a test of the disc does not need a game. The disc can also start [a program of our own](../guest-programs.md).

## Use

```bash
python3 -I tools/invented_disc.py firmware/invented.iso
```

- `--title TEXT` changes the title in the menu.
- `--system-version 6.00` changes the firmware that the disc needs. Without it, the disc needs 1.00. If the firmware is older, the menu asks for an update.
- `--program FILE` puts our own program on the disc, as an ELF file. Without it, the disc has no program.
- `--files FOLDER` puts the files of a folder into `PSP_GAME/USRDIR`. The names must have capital letters, digits and `_`, as in `NAME.BIN`. The records must fit into one sector, which is sufficient for approximately 30 files.
- The tool does not write over a file. The same options give the same bytes.

Put the disc into the emulator with [`--disc`](../../README.md).

## Layout

The image has 32 sectors of 2048 bytes, and more if the program and the files need them. It has the layout of ISO 9660, `documented` [1], with one sector for each folder.

| Sector | Contents |
|---|---|
| 16, 17 | The volume descriptor, and the end of the descriptors |
| 18, 20 | The path table, with little-endian and big-endian numbers |
| 21 | `USRDIR`, only with `--files` |
| 22 | The root folder: `PSP_GAME` and `UMD_DATA.BIN` |
| 23 | `PSP_GAME`: `PARAM.SFO` and `SYSDIR`, and `USRDIR` with `--files` |
| 24 | `SYSDIR`: `EBOOT.BIN` |
| 25 | `UMD_DATA.BIN`: the identification, a number, a second number and `G` for a game |
| 26 | `PARAM.SFO` |
| From 27 | `EBOOT.BIN`. Without `--program`, all its bytes are 0 |
| After the program | The files of `USRDIR`, in the sequence of their names. Each one starts at a new sector |

All other sectors are 0. Each entry of a folder ends with the 14 bytes of CD-XA. The page about the UMD tells [why](../hardware/umd.md#disc-image).

### PARAM.SFO

`tools/param_sfo.py` makes this file. All numbers are little-endian. The layout is `documented` [2].

| Offset | Size | Contents |
|---|---|---|
| `0x00` | 4 | The magic value `\0PSF` |
| `0x04` | 4 | The version, `0x101` |
| `0x08` | 4 | The offset of the names |
| `0x0C` | 4 | The offset of the values |
| `0x10` | 4 | The number of entries |
| `0x14` | 16 for each entry | Offset of the name, type, size, size with the free bytes, and offset of the value |

Type `0x204` is a text with a zero at the end. Type `0x404` is a number of 4 bytes, `inferred` from the file of an official updater. The entries are in the sequence of their names.

## Start of the program

Firmware 1.50 starts a program of our own from the disc, without a signature. If the console has completed settings, it does this without a button. Firmware 2.50 refuses the program with the error 80020148. `inferred` from [runs](../feature-suite.md#trials)

A disc with no program cannot start. After the user starts it, the firmware can continue only until it reads `EBOOT.BIN`. The menu of 1.50 then shows "The game could not be started. (80020148)". `LoadModule` in `modulemgr` gives this code for a file that is not a program. `inferred` from a run with the firmware 1.50, and from `modulemgr`

## Sources

1. [ECMA-119](https://ecma-international.org/publications-and-standards/standards/ecma-119/), the same standard as ISO 9660
2. PSP Developer wiki, [PSF](https://psdevwiki.com/psp/PSF)
