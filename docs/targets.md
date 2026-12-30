# Firmware targets

The firmware suite uses these six versions, in this sequence. Other versions are optional. Do not add special code for a version.

| Version | Reason | SHA-256 of our updater |
|---|---|---|
| 1.50 | The first target. Its updater contains the IPL | `8c1510e901c0891cc761c546967540f7fd4a148144583e852fa9da218e505801` |
| 1.00 | The oldest version that we have. It is not a public release. Its updater has no IPL, and the [IPL of 1.50 refuses its files](formats/nand-image.md#the-ipl-of-150-refuses-the-files-of-100), so it needs a NAND dump | `1e1741559f867d102ccc8730520f917a1e0e0d7f197f5a7158af89170a9e6eec` |
| 2.71 | The last target before 3.x | `ff9e9ad487de79e0827e21f91d6f7deac2f648ffdc5476b2572c9092657876ee` |
| 3.52 | The target for 3.x | `8cebe7978607e68300d1a42e63c80bde5c013da775f5d27f6b733de01185c8c6` |
| 5.50 | The target for 5.x | `be3147e9b413099f952552a2610b67cc387a069492255ece01857d2410130094` |
| 6.61 | The latest version | `dc23a6dabdaed40bbfaad811d1f170346b911ba9750478fe5928d9f10c94f552` |

We calculated these hashes from our own files. We did not compare them with an official list.

The modules of 1.00 and 1.50 have no symbol tables and no debug sections. The updater program of 1.00 has log messages.

## Other versions that we tried

These versions are not targets, and the firmware suite does not start them. No version has special code.

| Version | First start | Second start | Build |
|---|---|---|---|
| 1.51 | Gets to the menu | Gets to the menu | `efea209` |
| 1.52 | Gets to the menu | Gets to the menu | `efea209` |
| 2.00 | Gets to the menu | Gets to the menu | `53a613c` |
| 2.01 | Gets to the menu | Gets to the menu | `53a613c` |
| 2.50 | Gets to the menu | Gets to the menu | `53a613c` |

- For 1.51 and 1.52, the first start had 1740 frames, with six button presses for the questions of the firmware, and the second start had 600 frames. For 2.00 to 2.50, they had 1890 and 810 frames. The second start used the NAND and the syscon state of the first one.
- In the first start, 1.51 and 1.52 gave the same warnings as 1.50, with the same numbers. There was one more warning: they send packet `0x12` to the ATA drive when there is no disc. The emulator invents the answer.
- An image of 2.00 or later needs the [layer of the console](formats/psp-module.md#layer-of-the-console). The [image tool](formats/nand-image.md#full-image) adds it.
- 2.00 to 2.50 use KIRK command 8 with the [key of the emulated console](hardware/kirk.md#key-of-the-console), which gives a warning.
- The ID storage had only an invented region table.
- 2.50 also starts a real game from an image, with the option `--disc`. The game shows its loading picture, its question about the Memory Stick, its title and its page for a player name, and it accepts the buttons. Without a stick, it continues. Its video plays, and we played a part of its first level.
- [Tests with 1.51, 1.52, 2.00 and 2.01](#tests-with-151-152-200-and-201) and [tests with 2.50](#tests-with-250) tell what we tried after these starts. We looked at the pictures, but we have no hashes for them.

### Firmware 2.71

2.71 gets to its menu, from power-on. We used build `4a3c1ca` and the software driver. The firmware suite does not do this start.

| Input | Contents |
|---|---|
| Boot ROM | A dump from the PSP-1001 of the owner. The dump is not in the project |
| NAND image | The files of the updater with the [layer of the console](formats/psp-module.md#layer-of-the-console) on the modules of its list, the empty folders of `flash1`, and an invented region table |

| Start | Buttons | Result |
|---|---|---|
| First | Right at the frames 640, 700, 760, 820, 880 and 940, and cross at the frame 1060 | The questions of the firmware, and then the menu. The run had 1918 frames |
| Second, with the changes of the NAND and the state of syscon | None | The menu. The run had 1486 frames |

- An image with the layer on all encrypted modules gives a black picture. This is different from 6.61.
- [One command](setup.md#start-the-official-271) makes this console and starts it.
- [Tests with the official 2.71, 3.52, 5.50 and 6.61](#tests-with-the-official-271-352-550-and-661) tell what we tried after these starts.

### Firmware 3.52

The official 3.52 also gets to its menu, from power-on. We used build `7d70f38` and the software driver. The firmware suite does not do this start.

- The boot ROM and the parts of the NAND image are of the same type as for [6.61](#firmware-661-without-a-custom-firmware), but from the updater of 3.52.
- The pages of `flash0` need the [seed of 3.52](hardware/nand.md#scramble-of-the-page-data). With the seed of 6.61, the picture stays black. An older image of 3.52 thus needs a new one.
- The first start shows the questions of the firmware. We pressed the same buttons as for 6.61, and then the menu came. The run had 1918 frames.
- The second start, with the changes of the NAND and the state of syscon, goes to the menu with no button. The run had 1486 frames.
- [One command](setup.md#start-the-official-352) makes this console and starts it.
- [Tests with the official 2.71, 3.52, 5.50 and 6.61](#tests-with-the-official-271-352-550-and-661) tell what we tried after these starts.

### Firmware 5.50

The official 5.50 also gets to its menu, from power-on. We used build `1b551a9` and the software driver. The firmware suite does not do this start.

- The boot ROM and the parts of the NAND image are of the same type as for [6.61](#firmware-661-without-a-custom-firmware), but from the updater of 5.50. We did not try a start without the dump.
- The pages of `flash0` have the [rule of 5.50](hardware/nand.md#scramble-of-the-page-data). This rule is `inferred` from its driver, and no console confirms it.
- The first start shows the questions of the firmware. We pressed the same buttons as for [2.71](#firmware-271), and then the menu came, at frame 1140 or earlier. The run had 1918 frames.
- The second start, with the changes of the NAND and the state of syscon, goes to the menu with no button, at frame 480 or earlier. The run had 1486 frames.
- One block of the IPL has an ECDSA signature. Without the key `kirk1-ecdsa`, the emulator stops there.
- [One command](setup.md#start-the-official-550) makes this console and starts it.
- [Tests with the official 2.71, 3.52, 5.50 and 6.61](#tests-with-the-official-271-352-550-and-661) tell what we tried after these starts.

### Firmware 6.61 without a custom firmware

The official 6.61 also gets to its menu, from power-on. We used build `7d70f38` and the software driver. The firmware suite does not do this start.

| Input | Contents |
|---|---|
| Boot ROM | A dump from the PSP-1001 of the owner. The dump is not in the project |
| NAND image | The official IPL of 6.61, the files of `flash0` from the updater with the [layer of the console](formats/psp-module.md#modules-that-need-the-layer) on all encrypted modules, the empty folders of `flash1`, and an invented region table |

| Start | Buttons | Result |
|---|---|---|
| First | The same frames as [with ARK-4](#firmware-661-with-ark-4) | The questions of the firmware, and then the menu. The run had 1918 frames |
| Second, with the changes of the NAND and the state of syscon | None | The menu. The run had 1486 frames |

- An image with the layer on only 73 files gives a black picture. A console with such an image needs a new one for this start.
- [One command](setup.md#start-the-official-661) makes this console and starts it.
- [Tests with the official 2.71, 3.52, 5.50 and 6.61](#tests-with-the-official-271-352-550-and-661) tell what we tried after these starts.

### Firmware 6.61 with ARK-4

6.61 gets to its menu with build `7b75538`, from power-on. The firmware suite does not do this start.

[One command](setup.md#start-661-with-ark-4) makes the console and starts it.

**The user must supply files of ARK-4 for this start. The most important one is the new cIPL for the PSP-1000.** The official IPL of 6.61 needs the bytes of a real [boot ROM](hardware/cfw-start.md#hash-of-the-boot-rom), and the project cannot supply them. The cIPL of ARK-4 does not need them. We did not change it, and the emulator has no code for ARK-4 or for 6.61.

| Input | Contents |
|---|---|
| Boot ROM | Our own one |
| NAND image | The cIPL, the files of `flash0` from the updater of 6.61, six files of ARK-4, the seven empty folders of the updater for `flash1`, and [four partitions](formats/nand-image.md). See the [trial](hardware/cfw-start.md#trial-with-the-files-of-661) |
| Key file | It also needs the lines `kirk17-curve` and `psar-names-661`. `tools/start.py` gets them |
| Memory Stick | Optional. The folder of ARK-4 in `PSP/SAVEDATA`, with no changes |

| Start | Buttons | Result |
|---|---|---|
| First, with separate steps | Right at the frames 1002, 1062, 1122, 1182, 1242 and 1302, and cross at the frame 1440 | The questions of the firmware, and then the menu. The run had 1918 frames |
| First, with the one command, commit `7382fa4` | The same frames. The questions need only four presses of right | The menu, at frame 1500 or earlier |
| Second, with the changes of the NAND, the state of syscon and the Memory Stick | None | The menu, with an entry for the Memory Stick. The run had 1486 frames |

**ARK-4 is active.** If the user pushes SELECT in the menu, the menu of ARK-4 opens and shows its version, `ARK 4.20.69 r206`. This program first reads data of the battery with syscon command `0x74`. We do not know the answer of a console without a battery, so our answer is a `guess`. Build `7b75538` does not have this command and stops there. A later build has the command. With build `859c61a`, we opened and closed the menu in a [run from power-on](setup.md#661-with-ark-4).

Two warnings of these runs can be important for a program:

- The [address translation](hardware/graphics-memory.md#address-translation) of the graphics memory does not change the [sequence of the depths](hardware/graphics-memory.md#sequence-of-the-depths).
- The CPU stays at 222 MHz and the bus at 111 MHz, although 6.61 selects other ratios.

**A real game also starts, from a disc image with the option `--disc`.** We used build `6b4747b`, from power-on to the title at frame 1986. This game needs a firmware that is newer than 2.50.

- 6.61 starts the disc without a button. Then the PSP logo shows, and the kernel starts again for the game.
- The introduction, the title, the menu, two saves to the Memory Stick and a video operate. The first mission starts, and its pictures look correct.
- The part after the title is a chain of runs with a build before `6b4747b` that has the same corrections for 6.61. Each run loaded the state of an earlier one.
- We did not play the mission, and we did not listen to the sound.

We did not test the entries of the ARK-4 menu, the sound of the firmware, the settings after the first questions, the sleep, the power-off, or the start of a program from the Memory Stick. We did not compare the pictures with a console.

### Updater 6.61 on 1.50

The updater of 6.61 ran on 1.50 from an emulated Memory Stick, with the option `--video-never-ready`. The menu showed its title. The updater then showed its own screen with the text "The update cannot be started" and the code `80000025`, because the console has [no certificate](hardware/kirk.md#effects-of-command-18-in-150).

With an [invented certificate](formats/nand-image.md#invented-certificate) and the option `--accept-certificates`, the updater continued to a different check. It then showed "The system configuration of this PSP system does not appear to be correct" and the code `DRNFFFFFFD8`. The emulator gave no warning about absent hardware, so the check is probably about the data of the console. This is a `guess`. We did not examine it. Thus this way gives no files of 6.61 now.

### Media files with 1.50

On 2026-12-29, 1.50 opened our own photos from a Memory Stick, with the build `8e6d02c` and the software driver. No run with these files stopped, and no run gave a warning that the menu did not give before the first photo. A script made all files with invented shapes and tones. `tools/stick_image.py` made the stick, with FAT16 and 128 MB.

| Test | Result |
|---|---|
| List of `PSP/PHOTO` | The menu shows the name, the date and a small picture of each JPEG |
| JPEG with 480 x 272 pixels, usual and progressive | The two files show on the full screen |
| JPEG with 1440 x 816 and with 300 x 600 pixels | The first one fills the screen. The second one has its full height, with a gray area on the two sides |
| Zoom and move | "Zoom In" shows 200 %. A second press did not change the picture. "Up" moves the picture |
| Rotation | Two presses of "Rotate Left" turn the picture by 90 degrees each time |
| Slide show | It shows the four photos with a change after each 300 frames, and goes back to the list |
| JPEG without its second half | The top half shows, and the other part is gray |
| Text file with the name `TEXT.JPG` | The list has a symbol for damaged data. We did not open it |
| WAV file in `PSP/MUSIC` | The menu shows "There are no tracks." |
| Text file and WAV file with the end `.MP3` | The menu shows "Corrupted Data", and "This track cannot be played. The data is corrupted." after a press of X |

**The photo agrees with its file.** We compared the screen with the usual JPEG of 480 x 272 pixels, which a program of the host decoded:

- The mean difference is 0.7 of 255 for each color.
- 2.5 % of the pixels differ by more than 8. The largest difference is 36. These pixels are at thin lines and at the sides of the shapes.
- There, a pixel contains up to 11 % of the pixel on its left and up to 6 % of the pixel above it. The menu draws the photo as a [Bezier surface](hardware/graphics-engine.md#curved-surfaces) with the linear filter. The graphics engine drops the bits of a position [below 1/16 pixel](hardware/graphics-engine.md#vertex-type). This is probably the cause (`inferred`), so we changed nothing. We have no picture of a console for a comparison.

**A silent MP3 plays to its end.** On 2026-12-29, 1.50 got a stick with two [silent MP3 files](formats/silent-mp3.md) of 8 and 15 seconds:

| Test | Result |
|---|---|
| List of `PSP/MUSIC` | The menu shows the two names and the symbol "MP3" |
| Press of X on the first file | The player opens and shows `00:00 / 00:08`, which is the correct length. The sound starts 30 frames after the press |
| End of the first track | The second track starts with `00:00 / 00:15` |
| End of the second track | The player closes, and the list shows again |
| START | The time stops at `00:02`, and there is no sound. A second press continues |
| R | The second track starts |
| Values of the sound | All are 0 |

- **This does not prove that tones are correct.** A decoder that always gives 0 has the same result. See [What this file does not prove](formats/silent-mp3.md#what-this-file-does-not-prove).
- **Eight operations of the VME are a guess**, and the run shows a warning for each one. An MP3 with real sound can stop the emulator. See [Operations that are a guess](hardware/vme.md#operations-that-are-a-guess).
- **A sleep during the playback** is not tried.

**Not tried:** the other photo functions, videos, the folder `DCIM`, a photo of a real camera, or a GPU.

### Tests with the official 2.71, 3.52, 5.50 and 6.61

On 2026-12-30 we tried more functions, from the menu of each version or from power-on. The runs used the software driver, a dump of the boot ROM of the owner, an invented console, and a stick of 128 MB with our own files. The firmware had no changes and no custom firmware. We looked at the pictures.

| Test | 2.71 | 3.52 | 5.50 | 6.61 |
|---|---|---|---|---|
| Second start | The menu, with no question | The same | The same | The same |
| Picture file | Our JPEG and our PNG show on the full screen, with no different pixel. After the last file, the button R shows "There is no image available" | The same two files show, and the button R goes to the next file. The button right does not | The same as 3.52 | The same as 3.52 |
| [Silent MP3](formats/silent-mp3.md) | It plays to its end, and then our WAV file starts | It plays to its end, and then the next file starts | The same as 3.52 | The same as 3.52 |
| Theme | A yellow theme shows immediately | The same | The theme "Classic" shows immediately | The same as 5.50 |
| The setting after a new start | The next start from power-on has the theme | The same | The same | The same |
| Sleep and wake-up with the power switch | The menu comes back and obeys the buttons | The same | The same | The same |
| Start of a game | One real game starts, and gets to its title and to the page after it | Two real games get to their titles | One of these games gets to its title | The same two games get to their titles |

These are the programs of the results. For 5.50, it is `d523660` for all tests:

| Result, without 5.50 | Program |
|---|---|
| Second start, JPEG, MP3 and theme | `8cc8b68` |
| PNG | `51e5032` |
| Games on 3.52 and 6.61 | `8cc8b68` |
| Game on 2.71 | `1b551a9`, which has a correction for a [read of the UMD drive](hardware/umd.md) |
| Sleep of 2.71 and 3.52 | `0e872b6` |
| Sleep of 6.61 | `31ff965` with the change of `0e872b6` |

- **The sleep needs new programs.** 2.71 and 3.52 need the [registers after 42](hardware/i2c.md#registers-after-42) of the audio codec. 3.52 also needs its own sleep condition in syscon. 6.61 needs the [timing of the LCD after a reset](hardware/display.md#timing-after-a-reset), and its values are a `guess`. The program for 5.50 had these three corrections. We did not try 5.50 without them.
- **Start of a disc.** 2.71, 5.50 and 6.61 start the game from power-on without a button. 3.52 shows the disc in the menu and needs cross.
- **MP3 on 5.50.** The run gave eight warnings that the result of a VME operation is a `guess`.
- **The JIT changes no result.** With build `762365d`, the first start of all four versions gave the same pictures and the same saved state with the [JIT](jit.md) and with the interpreter. The silent MP3 and the sleep of 5.50 and 6.61 were also equal.
- **Sound.** No person heard sound in these runs. The MP3 is silent, and nobody listened to the WAV file or to a game.
- **Not tried:** more than the title and the next page of a game, saved data of a game, real sound, a sleep in a game, videos, the other settings, a real GPU, and a second game on 5.50. We did not compare the pictures with a console.

### Tests with 1.51, 1.52, 2.00 and 2.01

On 2026-12-27, `tools/start.py --setup-only` made a new console for each version, from our updater and in an empty clone at commit `0962421`. A script then pressed the buttons that [the setup page](setup.md#quickstart) tells. All results are correct for these versions:

| Test | 1.51 and 1.52 | 2.00 and 2.01 |
|---|---|---|
| First start | The blue page, C, four times right, X, and the menu at frame 1740 | No blue page. Four times right, X, and the menu at frame 1440 |
| Second start | The menu, with no question. It shows the empty stick of the setup with 1022 MB | The same |
| Saved state | A run from a state in the menu gives the same end state as the run without a load | The same |
| Sleep | The menu comes back after two sleeps, and it obeys the buttons | The same |
| Memory Stick | The menu shows an insertion, a removal and the title of our program. The format gets to "Format completed." | The same |
| Disc | The menu shows the title of the [invented disc](formats/invented-disc.md) | The firmware starts the disc itself, and shows "The game could not be started. (80020148)", because the disc has no program. After circle, the menu shows the title |

- **The button presses** are those of the [firmware suite](testing.md#tier-3-firmware-suite), 240 frames earlier for 2.00 and 2.01. These two also need one more press of down before the format, because "System Settings" has the new line "Character Set". The suite itself still operates with 1.50 only.
- **Two updaters of 2.00.** The files are different, but they give the same NAND image.
- **Keys.** The clone had a copy of our key file, so we did not try the download of the keys.
- **Not tried:** a window, a real GPU, the sound, a real game, a start of our program and the power-off. We did not examine the files of the stick after the format.
- **More warnings than 1.50** for 2.00 and 2.01 with the disc: the drive invented the answer to [packet `0xFC`](hardware/umd.md#disc), and the video unit gave 0 for the values of the macroblocks.

### Tests with 2.50

| Test | Result |
|---|---|
| Memory Stick | The menu shows the stick after an insertion, the free space and the titles. After a format, the next run shows an empty stick. This needs a [write without a count](hardware/memory-stick-media.md#write-without-a-count) |
| Saved state | A run from a state in the menu gave the same 26 pictures and the same changes to the NAND as a run without a load |
| Settings | We changed the language to German. The next run had the language and asked no questions |
| Sleep and power-off | A short press starts the sleep, and the next press wakes the console. A press of 2.5 seconds switches it off, and the next press starts it again |
| Our own program | The firmware [refuses it](guest-programs.md#firmware-250-refuses-the-programs) |
| Stick with FAT32 | After a format of a stick with 4 GB, the next run shows 4093 MB of free space and no titles |
| "Delete" | The menu deletes a title of the stick. The next run does not show it |
| Sleep with a stick | After the wake-up, the menu shows the free space and the titles again |
| Data of a game | A real game saves its data on the stick. The next run finds the data and loads it. For this, the firmware uses KIRK command 5 with the [key of the emulated console](hardware/kirk.md#key-of-the-console) |
| Pictures on the stick | The menu shows a BMP with 24 bits, a PNG, a GIF and a TIFF with no compression on the full screen. The colors were correct at the points that we examined |
| Music on the stick | The menu shows two WAV files with their length and plays them with [audio output 1](hardware/audio.md#output-1). We recorded 4 seconds of each one for the host. The frequencies were correct: 440 Hz from a file with 44,100 Hz, and 660 Hz from a file with 22,050 Hz. No value was missing, but we did not listen to them |
| Sound of a game | The sound of the title and of the menu has no gap and no value at the limit. We measured 39 seconds, but did not listen to them |
| `Save` and `Load` in a game | With 11 pairs in two runs, all pictures and the changes to the stick are equal to those of the runs without them. Four saves were during a command of the disc drive, and one during a write to the stick |
| Load of a game state in a later run | 300 pictures and the changes to the stick are equal to those of the run without a load |
| Sleep in a game | The console sleeps in the menu of a game. After the wake-up, the game shows the same page, accepts the buttons and continues. We tried this two times, with a disc and a stick |
| Menu pages of a game | The settings, the profile, the extras and the texts of the tutorials show with no fault that we saw. The next run has the changed settings |
| Video and first level of a game | The first video of a campaign plays, and START ends it. The first level then shows. We looked at one of each 50 pictures for 1350 frames, and did not play |
| Complete video of a game | A video with 3,220 pictures plays to its end, with no error of the decoder. Then the game shows its next page. The sound has a value in each frame of the video |
| Play in the first level | The help texts show, and cross closes them. The player walks and turns with the stick, fires, reloads, and locks on an enemy. An enemy comes, shoots, and the health goes down. The player then gets to a village, and the game shows its messages. There was no stop in 5,700 frames, up to frame 15,100. The level has no end yet, because we did not play it further |
| Sound of the first level | The sound has no gap. While a help text was open, 58 frames were almost silent, and all other frames had sound. The shots of a machine gun get to the limit of the values, which is possibly correct. We measured it, but did not listen to it |

- The first five tests used `2c7b3a3` with the change for the write without a count. The tests of pictures and of the sound of a game used `3b25485`, and the test of music used `6a09a55`. The sleep in a game and the menu pages used `43217fc`. The video and the first level used `62770b8`, without the option `--video-never-ready`. The complete video used `94d546b`, and the play in the level used `e2fa260` with a change that writes the sound to a file. The other tests used `54b4b67`.
- The runs with the game had the option `--video-never-ready`. A later start without it also showed the logo of the firmware and the game. The usual stick had FAT16 and 128 MB.
- The pictures and the WAV files came from our own script. The pictures had 480 x 272 pixels.
- In the level, many layers of smoke make the picture dark. This is an [open question](hardware/graphics-engine.md#open-questions).
- The play in the level is a chain of runs. Each one loaded the state of an earlier one. In some places, two runs used the same state, so the enemy hit the player in only one of them.
- We did not try videos on the stick with 2.50, saved data from a real console, or a sleep in a game without a stick.

### Media files with 2.50

On 2026-12-29, 2.50 opened the same files as [1.50](#media-files-with-150), with the build `4e55b12` and the software driver. The stick also had a JPEG with 640 x 480 pixels in `DCIM/100MSDCF`, and WAV files with invented sounds. The files gave no new warning.

| Test | Result |
|---|---|
| Folder of a camera | The menu shows it as "Digital Camera Images" with "1 Image". The photo opens with the correct proportions |
| JPEG with 480 x 272 pixels, usual and progressive, with 1440 x 816 and with 300 x 600 | All show on the screen as on 1.50. R goes to the next photo |
| JPEG without its second half | The top half shows, and the other part is gray |
| Text file with the name `TEXT.JPG` | The menu shows "Corrupted Data", and "This image cannot be displayed. The data is corrupted." after a press of X |
| Text file and WAV file with the end `.MP3` | The menu shows "Corrupted Data", and "This track cannot be played. The data is corrupted." after a press of X |
| List of the tracks | A WAV file has the symbol "PCM", and a [silent MP3](formats/silent-mp3.md) has the symbol "MP3" |
| Playback of two WAV files | The time runs. The second track starts after the first one without a gap, and the menu shows the list after the end |
| Pause, continue and next | START stops the sound and the time, and the next START continues. R goes to the next track |
| Sleep during a WAV file | After the wake-up, the menu shows the music column and the stick. The track does not continue |
| Silent MP3 | The Media Engine stops at [operation `0x1C4`](hardware/vme.md#mp3-decoder) of the VME, 23 frames after the press of X |

**The photo is equal to its file.** We compared the screen with the usual JPEG of 480 x 272 pixels, which a program of the host decoded. All pixels have the same colors. The small differences of [1.50](#media-files-with-150) do not occur here.

**The sound agrees with its file.** The two WAV files had 8 and 6 seconds, with a sweep on one channel and noise on the other one. Thus a lost or repeated part would show.

- All 352,800 words of the first track are equal to the words of the file, in the correct sequence. The rate was 44,100 Hz.
- At a pause, a press of R, the end of the last track and the first sounds after the wake-up, the sound becomes silent in a line over 512 words. The firmware makes this, because the emulator has no such function. `inferred`
- **An open question.** The last track ends approximately 0.27 seconds before the end of its file. A pause also skips approximately 0.27 seconds. The player probably drops the sound data that it has in its queue. This is a `guess`. To measure it, play the same file on a console with 2.50 and record the output for headphones.
- After the wake-up, 0.06 seconds of the old track sound. It is a `guess` that a console does the same.

**The MP3 decoder has the same configurations as on 1.50.** The [VME page](hardware/vme.md#mp3-decoder) has the comparison. Until the stop, the Media Engine used 15 commands of the VME DMA: `0x21` nine times, `0x58` and `0x5B` two times each, and `0x04` and `0x18` one time each. The first run already needs `0x1C4`. Thus we could not try the time, pause, next, the end, the silence or a sleep with an MP3.

An MP3 after a WAV file stops the emulator approximately 0.3 seconds before the end of the WAV file, because the player then prepares the next track.

**Not tried:** zoom, rotation and the slide show on 2.50, a WAV file with a different form, a photo of a real camera, or a GPU. We did not listen to the sound.

### Media files with 6.61

On 2026-12-29, 6.61 with ARK-4 played our own sound files from a Memory Stick, with the build `9787de6` and the software driver. A change that is not in the repository wrote the words of the sound output to a file. Each WAV file had 8 seconds, with a different sweep on each channel. We did not listen to the sound.

| Test | Result |
|---|---|
| Forms of a WAV file | The menu plays all seven: 44,100, 48,000, 32,000 and 22,050 Hz with two channels, 44,100 and 11,025 Hz with one channel, and 8 bits with 44,100 Hz |
| Length and time | The player shows the correct length, and the time runs |
| End of a track | The next track starts. After the last one, the menu shows the list |
| Pause and continue | Cross stops the sound and the time, and the next press continues |
| R and L | R goes to the next track. L goes to the start of the same track after some seconds of playback |
| [Silent MP3](formats/silent-mp3.md) | The Media Engine stops at [operation `0x1C4`](hardware/vme.md#mp3-decoder) of the VME, 21 frames after the press of X |

**The sound agrees with its file.** We compared each word that the firmware gave to [audio output 1](hardware/audio.md#output-1) with the sample of the file. Left and right are correct, and one channel goes to the two sides. The parts that differ are at these places:

- **Start.** Five of the seven files start with their first sample. The files with 11,025 and 32,000 Hz lost their first 1,024 samples, 93 and 32 ms. The [page about the sound](hardware/audio.md#lost-buffer-after-a-change-of-the-rate) has the cause. It is possible that a console does not do this.
- **End before a track with the same rate.** All 352,800 samples are there, and the next track follows without a gap.
- **End before a track with a different rate.** The sound becomes silent in a line over a maximum of 512 samples. The changed or absent part has a maximum of 1,023 samples.
- **Pause and last track.** The sound also becomes silent over 512 samples. A pause skips 0.29 seconds of the file, and the last track ends 0.29 seconds too early. 2.50 has the [same open question](#media-files-with-250).

The emulator has no function that makes the sound silent in a line, so the firmware does this. `inferred` For a rate that is not the rate of output 0, the [conversion for the host](hardware/audio.md#sound-for-the-host) is a `guess`. We compared the words before this conversion.

**The MP3 decoder needs no other operation than on 1.50.** The [VME page](hardware/vme.md#mp3-decoder) has the comparison. The Media Engine stops before the first sound of the track. Thus we could not try the time, the end, pause, next, the silence or a sleep with an MP3.

**Not tried:** a sleep during a WAV file, other compressed sound, a real MP3, or a GPU.

## Boot ROM

Firmware from 2.60 needs the exact bytes of the real boot ROM. Thus a dump is necessary for 2.71, 3.52 and 6.61, and probably also for 5.50. We started 5.50 only with a dump. See [hardware/boot.md](hardware/boot.md#why-the-boot-rom-is-important).

The owner made a [dump of a PSP-1001](hardware/boot-rom-psp-1001.md) on 2026-12-29. The owner plans no dump for the other models. A user must [make their own dump](dump-your-boot-rom.md).

## Custom firmware

Custom firmware (CFW) is Sony firmware that other persons changed. The emulator must also run it. It must operate because the emulated hardware is correct. Do not add special code for a CFW.

The first CFW is PRO on 6.61. ARK-4 is the second one. The owner selected them.

A person can install a CFW in different ways:

- **In memory.** A program on the Memory Stick starts the CFW. ARK-4 calls this a "live" CFW: the person must start the program again after each start of the console. `documented` [1]
- **In the NAND.** The person installs a changed IPL, a cIPL. Then the CFW starts with the console. `documented` [2]
- **From the Memory Stick.** The Time Machine of ARK-4 starts 6.61 and the CFW from the Memory Stick. Despertar del Cementerio also starts from it, with a service battery or with the new cIPL. `documented` [1]

### What CFW needs from the hardware

| Need | Reason | Evidence | What we have now |
|---|---|---|---|
| The Sony firmware for that CFW | The new cIPL of ARK-4 needs 6.60 or 6.61 | `documented` [2] | 6.61 gets to the menu, [with ARK-4](#firmware-661-with-ark-4) and [without it](#firmware-661-without-a-custom-firmware). We did not try 6.60 |
| The exact bytes of the boot ROM, for versions from 2.60 | The IPL decrypts its second stage with them. See [Boot ROM](#boot-rom) | `documented` in [boot.md](hardware/boot.md#why-the-boot-rom-is-important) | A user can supply a dump. The official 6.61 starts with the [dump of one PSP-1001](hardware/boot-rom-psp-1001.md). The new cIPL [does not need it](fasterark.md#how-it-operates) |
| A Memory Stick | The installation programs and the plugins are on it. The CFW reads games from it | `documented` [1] | The controller and a stick with an image file of the user. See [memory-stick.md](hardware/memory-stick.md) |
| A NAND that keeps its changes after the emulator stops | The installation writes modules to the flash. A cIPL is also in the NAND | `documented` [1] [2] | The device can erase and write pages. The option `--nand-changes` keeps the changes in a different file. See [nand-changes.md](formats/nand-changes.md) |
| A boot ROM that accepts a classic cIPL | This cIPL contains a false block, and the boot ROM of old models accepts it | `documented` [2] | We did not test this. A dump of the boot ROM does the same as the console, if our KIRK is correct |
| The correct effect of a reset on the boot ROM | The new cIPL uses an error in the reset, and the boot ROM is then not in the memory map | `documented` [2] | A reset hides the boot ROM and keeps the CPU registers. The new cIPL then [starts the IPL of 6.61](hardware/cfw-start.md#trial-of-the-new-cipl) |
| The start from the Memory Stick | The boot ROM reads GPIO pin 4. If it is 1, the boot ROM loads the IPL from the Memory Stick. IPL block N starts at sector `16 + 8 * N` | `documented` in [boot.md](hardware/boot.md#sequence) for the pin. The sector is `inferred` from the [boot ROM of a PSP-1001](hardware/boot-rom-psp-1001.md#ipl-from-the-memory-stick) | Our boot ROM starts the IPL of a stick in the [service mode](hardware/syscon.md#service-mode), only in tests. See [The magic Memory Stick](magic-memory-stick.md#in-the-emulator) |
| The signal of the service battery | A service battery makes the console start from the Memory Stick. Syscon possibly knows it by the serial number `0xFFFFFFFF`, and then possibly sets GPIO pin 4 | `documented` [1] for the start. The serial number and the work of syscon are a `guess` | Syscon has no battery. The [service mode](hardware/syscon.md#service-mode) of the tests makes the pin high at the start |

The PSP-1000 accepts the classic cIPL. `documented` [2] It also starts a program from the Memory Stick with a service battery. `verified` on a PSP-1001 with our [dump program](rom-dump.md)

The `guess` about the serial number comes from a search result. We could not read the page, so it is not a source.

### Sequence of the work

Games also need the first four steps.

1. Get a picture from 1.50. This is complete.
2. Add the buttons and the analog stick. This is complete.
3. Add the Memory Stick, with an image file of the user. This is complete.
4. Keep the changes of the NAND between runs. This is complete. The changes are in a different file.
5. Get a [dump of the boot ROM](hardware/boot-rom-dump.md) from a console, and start 6.61 with it. This is complete.
6. Start PRO on 6.61 as a live CFW. It does not need a cIPL or a service battery.
7. Start a CFW from the NAND with a cIPL. This is complete for ARK with its [new cIPL](fasterark.md#tests).
8. Add the service battery and the start from the Memory Stick. Only [tests](magic-memory-stick.md#test-in-the-emulator) can start from the stick now, and there is no battery.

## Open questions

- **How does syscon tell the boot ROM about a service battery?** Read the serial number of the battery and GPIO pin 4 on a console, with the two types of battery.
- Does the boot ROM of our console agree with [2]? Start a classic cIPL on a PSP-1001.
- Which IPLs use the boot ROM as key material? The IPLs of [2.71](hardware/boot.md#why-the-boot-rom-is-important) and [6.61](hardware/cfw-start.md#first-part-of-the-661-ipl) do. Decrypt the first stage of each other IPL to answer this.

## Sources

1. ARK-4, [README](https://github.com/PSP-Archive/ARK-4/blob/7c03c3735503dc3fad999f4687b890fefef6467d/README.md#L47-L104) and [Installation on PSP](https://github.com/PSP-Archive/ARK-4/wiki/Installation-on-PSP)
2. ARK-4, [cIPL](https://github.com/PSP-Archive/ARK-4/wiki/cIPL)
