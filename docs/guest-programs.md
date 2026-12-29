# Our own programs for the PSP

The folder `guest/` has small programs that run on the PSP, and thus on the emulator. The programs in `guest/suite/` examine one feature each, see [Feature suite](feature-suite.md). We wrote them, so they need no game and no file of a different author. Git has only the source.

## Invented colors

`guest/colors` shows two color ramps and a line of 12 cells. A cell is yellow while you hold its button. The sequence is up, right, down, left, triangle, circle, cross, square, L, R, SELECT and START.

This picture shows the program without a pressed button, so all 12 cells are gray:

![Two color ramps with a line of 12 gray cells between them](pictures/colors.png)

This command makes the picture again. Replace `FOLDER` with the folder of a console with 1.50 and completed settings, for example `firmware/consoles/psp-150`:

```bash
python3 -I tools/doc_pictures.py --console FOLDER --only colors
```

START ends the program. HOME also ends it, through the menu of the firmware.

The program draws with the CPU. It does not use the graphics engine or sound.

## Invented tones

`guest/tones` plays two square waves. The first sample of each pair has 689 Hz, and the second one has 1378 Hz. Each part is approximately one second:

| Part | Left volume | Right volume |
|---|---|---|
| 1 | `0x8000` | 0 |
| 2 | 0 | `0x8000` |
| 3 | `0x8000` | `0x4000` |

Each half of the screen shows the volume of its side in green. Then the program starts again with part 1. To end it, hold START until the part is complete.

We started it on 1.50 and recorded the words at [output 0](hardware/audio.md#sound-for-the-host) with a temporary copy of the emulator. No automatic test does this comparison, because the emulator cannot write the words to a file. All samples of the two waves are 8,000 or -8,000. `inferred` from the run

| Part | Bits 0 to 15 of the words | Bits 16 to 31 |
|---|---|---|
| 1 | 689 Hz, level 8,000 | 0 |
| 2 | 0 | 1378 Hz, level 8,000 |
| 3 | 689 Hz, level 8,000 | 1378 Hz, level 4,000 |

Thus the left channel is in the low half, and the volume `0x8000` does not change a sample.

## Build

The build needs the [toolchain of pspdev](https://github.com/pspdev/pspdev) in `~/pspdev`. Set `PSPDEV` if it is in a different folder.

This makes one of the programs. Use `tones` or `suite/threads` for a different one. `iso` in place of `stick` makes a [disc image](formats/invented-disc.md) in the folder `build`.

```bash
make -C guest/colors stick
```

```bash
mkdir -p firmware/sticks &&
python3 -I tools/stick_image.py guest/colors/build/stick firmware/sticks/colors.img
```

`guest/test.sh` builds all programs and examines their form. `tools/check.sh` runs this script. The script tells "SKIPPED" if the toolchain is absent.

## Form for 1.50

A program with no signature needs two folders in `PSP/GAME`. This is the example of `colors`, and `guest/program.mk` makes the same form for each program:

| File | Contents |
|---|---|
| `COLORS%/EBOOT.PBP` | A [PBP package](formats/pbp.md) with the title, and with no program |
| `COLORS/EBOOT.PBP` | The program as an ELF file, and not a package |

The name of the first folder is the name of the second folder with `%` at its end. `documented` [1], target `kxploit`

We tried the two forms with firmware 1.50 in a temporary copy of the emulator. See [Animation before the start](#animation-before-the-start). These results are `inferred` from the runs:

| Form | Result |
|---|---|
| Two folders | The menu shows two entries: "Corrupted Data" for the ELF file, and our title for the package. The entry with our title starts the program |
| Two folders, but start "Corrupted Data" | The menu tells that the data is corrupted |
| One folder, with the ELF file in the package | The menu shows our title. After the animation, it shows the error `80020001` |

We think that the menu examines the package, and that a later part of the firmware then opens the path without `%`. This is a `guess`. We did not look for this code.

### Firmware 2.50 refuses the programs

We tried `colors` with firmware 2.50 and the option `--video-never-ready`. The emulator had no video decoder at that time. These results are `inferred` from the runs:

| Form | Result |
|---|---|
| One folder, with the ELF file in the package | The menu shows our title. After the animation, it shows "The game could not be started. (80020148)" |
| Two folders | The menu shows the same two entries as 1.50. The start of our title stops the machine, because `loadcore` reads address 0 |

- `80020148` is the code for a file that the module loader does not accept as a program. Our file is an ELF file with no header and no signature of Sony.
- With two folders, 2.50 opens the path with `%`. This package has no program. `modulemgr` calls the function of `loadcore` that examines a program, with 0 as the address of the file. We did not look for the code that gives the 0, and we do not know what a console does here.

Thus our programs run only on 1.50. We do not go around the check.

### Region

`mksfo` writes the value `0x8000` for `REGION`. Without region leaves in the ID storage, the menu refuses the program, because its region code is not correct. With the invented [region table](hardware/umd.md#region-codes) of the firmware suite, the menu accepts it. `inferred` from the runs

## Animation before the start

Before each start, 1.50 plays an animation with sound. The Media Engine must decode it. The emulator decodes the sound and the 76 pictures. `inferred` from a run with an invented disc. See [Media Engine](hardware/media-engine.md#commands-at-the-start-of-a-disc).

We started the program from the menu of 1.50, with the sound decoder and the option `--video-never-ready`. The results are `inferred` from the run:

- The menu shows "Corrupted Data" first, and our title below it. The entry with our title starts the program.
- The animation plays to its end, and then the program shows its colors. This is approximately 9 seconds after the press of the button.
- The cells of circle and L became yellow while we held the buttons.
- START ended the program, and the menu came back.
- The run had no stop.

Before we had the sound decoder, a temporary copy gave an error for the commands `0x2`, `0x20` and `0x27` of the Media Engine. The program also started there, after a still logo, and HOME went back to the menu. We did not try HOME again.

## Sources

1. PSPSDK, [`src/base/build.mak`](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/base/build.mak)
