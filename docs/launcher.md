# Desktop app

This page describes the design of the desktop app in `launcher/`. With the app, a person uses the emulator without a terminal: it does the setup, and it manages consoles, Memory Sticks and discs.

**If you want to use the app, read [Use the app](use-the-app.md).** It has the commands for the start and all steps.

One function is absent in the window, but `consoles.rs` has it: the backup of a console in a folder that the person selects.

`tools/launcher.py` builds the app and starts it. With 3 jobs of cargo on an AMD computer, the build needed 6 minutes, and the largest program used 1.2 GB of memory. The app needs all packages of the [emulator](../README.md#build), and also `libfontconfig-dev` and `libxkbcommon-x11-dev`.

## Decisions

- The app uses GPUI, and the emulator does not. The owner asked for this on 2026-12-26.
- The app starts the emulator as a separate program. The window of the emulator does not change.
- `launcher/` is a different workspace with its own `Cargo.lock`. Thus GPUI does not make the build of the emulator slower.
- `launcher/core` has the logic and does not use GPUI. Its tests need no display.
- The app does not do the setup itself. It starts the same tool as a person at the terminal.

## Consoles

A console is a folder. See [Files of a console](playing.md#files-of-a-console). The name of the folder is the name of the console. `consoles.rs` obeys these rules:

- **Lock.** Each change first takes the lock of the emulator. If the emulator uses the console, there is an error and no change.
- **State.** To find out if a console runs, the app takes the lock for a moment. If the emulator starts in this moment, it reports that the folder is in use. The app thus does not read the states while it starts the emulator.
- **Copies.** A copy has the name `.NAME.new` until it is complete, and the list does not show it. Empty parts of a Memory Stick use no space in the copy.
- **Name.** GPUI has no field for text, so `new_name.rs` has a small one. It writes only at the end of the name, and it has no support for an input method, for example for Japanese.
- **Deletion.** The app deletes a folder only if it knows each file in it. It never follows a link.

**The app has no setting for the type of the window.** The [GPU draws it](design.md#window). If the picture is not smooth, start the same console without the app. Replace the name of the folder:

```bash
target/fast/psp --console firmware/consoles/psp-150 --sdl-window
```

For a disc, add `--disc` and the path of its ISO file. See [If the picture is not smooth](playing.md#if-the-picture-is-not-smooth).

## Discs

The app reads the title, the number and the oldest firmware from `PARAM.SFO` in an ISO file. See [PARAM.SFO](formats/invented-disc.md#paramsfo). The value `PSP_SYSTEM_VER` has the oldest firmware. The page [UMD drive](hardware/umd.md) tells what the firmware does if it is older. A disc without this value has no warning.

An ISO file stays at its place. The app writes only its path into `firmware/launcher-discs.txt`. It also shows the ISO files in `firmware/games`.

## Memory Sticks

The app writes new data only into `stick.changes`, as the emulator does. See [the format](formats/stick-image.md). `partition.rs` shows the first partition of the stick with these changes. A write has an effect only after `save`, so an error in the middle changes nothing.

`stick.rs` lists, adds, copies and deletes files with `fatfs`. Before its first write to a stick with changes, it copies them to `stick.changes.first`. This copy then stays. The tests read each result with the Python tools of this project, on FAT16 and FAT32. A [trial](#trial-with-real-sticks) did the same with a stick that the firmware wrote.

`sticks.rs` manages complete sticks. A stick is in a console, or it is free. A free stick is in `firmware/sticks/`, as `NAME.img` and `NAME.changes`. These rules apply:

- A change of a stick in a console first takes the lock of this console.
- The files of a stick always move together, because `stick.changes` is correct only for its own image.
- During a job of the app, no stick moves and no stick is deleted, because a free stick has no lock.
- `Load` in the menu bar of the emulator refuses a state if the stick changed after `Save`. See [playing](playing.md#save-your-progress). If the console has such a state, the page of the stick tells this.
- If the computer stops during a move, `stick.changes` can be at a different place than its image. The page then shows its path.
- A backup is a free copy with the present files. The app deletes only free sticks.
- `tools/stick_image.py` makes each new stick.
- If a person adds a single `EBOOT.PBP`, `placement.rs` selects a folder of its own in `PSP/GAME`. The PSP does not find it at a different place.

## Setup

`setup_tool.rs` starts `tools/start.py` and reads one event from each line of its output. The page [Setup for a different program](setup-events.md) has the events. `setup.rs` keeps the state of the page. These rules apply:

- The tool asks before it uses the network. The app shows the question, and the tool waits for the answer.
- The app never installs a program. If one is absent, it shows the commands. The person starts them and tries again.
- If the tool writes an unknown line or stops without a reason, the person sees an error with the full output.
- The person selects the updater, and for 6.61 also the folder of ARK-4. The app makes the name of the console from the version.
- **6.61 also needs the folder of an ARK-4 release.** The app examines the folder with `--check`, and the setup starts only if `can_start` is true. If files are absent, the app shows the names in `absent`, because the text in `reason` is for a person in a terminal.
- The app never sends the folder with a different updater. If the version is also different, the setup gets a new console, because the old folder has the facts of its own version.
- The file `setup-updater` in the console folder has the path of the updater. The button "Continue the setup" uses it. `ark-path` has the folder of ARK-4.
- **A console is not complete** if it has no image, or if it has `setup-updater` and no `stick.img`. The app removes `setup-updater` and `ark-path` after a complete setup, and also when the person takes the stick out. Thus a console without a stick is not a setup that stopped. A setup from the terminal does not have `setup-updater`, so the list cannot show that its stick is absent. The first version of the app never removed its file `updater-path`. Thus this file only gives the path to continue a setup.
- The app shows the steps of the first start before this start, and while the console runs for the first time. New consoles of 1.50 to 1.52 show a blue page about corrupted settings. An older console of 2.x can also show it, because its image does not have the empty folders of `flash1`. The version alone does not tell this, so all consoles have the same text.
- The button "Stop" sends SIGTERM, so that the tool can remove its incomplete files.

## Packages

These are the direct packages. Only `launcher/` uses them.

| Package | Use | License |
|---|---|---|
| [`gpui`](https://crates.io/crates/gpui/0.3.0) and `gpui_platform` 0.3.0 | The window | Apache 2.0 |
| [`fatfs`](https://crates.io/crates/fatfs/0.3.6) 0.3.6, 54 KB | The files on a Memory Stick. An error in our own code can destroy saved games | MIT |
| [`serde_json`](https://crates.io/crates/serde_json/1.0.150) 1.0.150 | The events of the setup. GPUI also uses it | MIT or Apache 2.0 |

On Linux, the app has 441 packages with GPUI 0.3.0 and its options for Wayland and X11. `Cargo.lock` has more, because it is for all systems. The [list of licenses](https://www.gnu.org/licenses/license-list.html) of the GNU project tells these facts:

- **Apache 2.0** is compatible with version 3 of the GPL, but not with version 2.
- **MPL 2.0** permits a combination with the GPL. Only `option-ext` 0.2.0 has this license. A package can refuse this with a note, "Incompatible With Secondary Licenses". The files of `option-ext` do not have the note. Only the text of the license has its general example.
- **CC0** is compatible with the GPL. Only `tiny-keccak` 2.0.2 has it.
- **Unicode 3.0** is not on this list. The list has only an older license of Unicode, which is compatible. 22 packages have the new one.

## Tests

`launcher/check.sh` does all checks of this folder. The tests make their own consoles and discs, and they need no firmware.

On 2026-12-26 we opened the real window for 10 seconds with Wayland and with X11. Both used the GPU through Vulkan. We did not try a drop on the window, or the installation of the packages.

On the same day, the wizard made a complete console of 1.50 in an empty clone, and `nand.bin` was equal to the one of `tools/start.py`.

`app/tests/clicks.rs` does the steps of [Use the app](use-the-app.md) only with clicks and keys. A test answers the dialog for a file, so the real dialog has only the [trial with real clicks](#trial-with-real-clicks-and-keys).

`app/tests/guide.rs` makes the pictures of [Use the app](use-the-app.md), with invented consoles and discs.

### Trial with real clicks and keys

On 2026-12-26 we used the app in `Xephyr`, a second display in a window, with X11 and the software driver. The X server made the clicks and the key presses. The display had its own desktop portal with the GTK dialog. The consoles, the program and the disc were ours.

| Part | Result |
|---|---|
| Name of a console | The keys changed `Trial` to `Trip 2-Z`, with a space, capital letters, a hyphen and Backspace |
| "Add folders" | The dialog selected `COLORS` and `COLORS%` together, and the app added both |
| "Add a disc" | The dialog selected `COLORS.ISO` |
| "Play" | The app asked for the console. The real emulator started the disc, and we saw the picture of the program |
| State in the list | "Runs now" during the run, and "Ready" after "End" |
| No portal | The app showed "The dialog cannot open: ... Drop the file on this window." |

We did not try the dialog of GNOME, the dialog with Wayland, or a different keyboard layout.

### Trial with the real setup

`app/tests/real_setup.rs` uses the wizard with the real `tools/start.py`, and it needs an empty clone, an updater and the network. The normal checks do not start it. Replace the two values with full paths, because the test runs in a different folder:

```bash
CLONE=FOLDER UPDATER=EBOOT.PBP cargo test --manifest-path launcher/Cargo.toml -p launcher --test real_setup -- --ignored
```

For 6.61, add `ARK=FOLDER` with the folder of an ARK-4 release. The test then gives an empty folder first, and examines that this makes no console.

On 2026-12-26 we did this with the updater of 6.61 and a real ARK-4 release:

- For the empty folder, the page showed the names of all 8 absent files.
- With the correct folder, the setup was complete after less than one minute. The Rust packages were already on the computer.
- `nand.bin`, `firmware-version` and `custom-firmware` were equal to the files of `tools/start.py` in the same clone.

The next trial starts such a console from the app.

On 2026-12-27 we did it with the updater of 2.01. The test passed after 32 seconds, with the build of the emulator. `nand.bin`, `stick.img` and `firmware-version` were equal to the files of `tools/start.py`. We did not try the wizard with 1.51, 1.52 and 2.00, but it uses the same tool for all versions. The clone had a copy of our key file, so the wizard did not get the keys.

### Trial of the first start

On 2026-12-26 we made two consoles in the window at commit `1b5c12d`, and started them there. We did the same with 1.50 at commit `d5c568d`. The app and the emulator ran in the same display as in the [trial with real clicks](#trial-with-real-clicks-and-keys), with the software driver. The clone was empty, and the updaters and the ARK-4 release were real.

| Step | 6.61 with ARK-4 | 2.50 | 1.50 |
|---|---|---|---|
| Select the files in the dialog | The updater, and then the folder | The updater | The updater |
| Setup in the wizard | Complete after 51 seconds, with the build of the emulator | Complete after 6 seconds | Complete after 40 seconds, with the build of the emulator |
| Click "Start" | The questions, with no blue page | The questions, with no blue page | The blue page. The key C goes to the questions |
| Do the steps of the text | Four presses of the right arrow key, then X, and the menu | The same | The same |
| Click "End" | "Ready", without the text for the first start | The same | The same |
| Start it again | The menu, without a question | The same | The same |

Then we added our [invented disc](formats/invented-disc.md) on the page "Discs", and clicked "Play". Firmware 1.50 read the disc and started its program, which showed its colors. We did not try the disc with 2.50 and 6.61 in this trial.

The setups of 6.61 and 1.50 were fast, because the Rust packages were already on the computer. The trial has these limits:

- We changed no setting in the questions, and we opened no entry of the menu.
- We did not start a console of 1.51, 1.52, 2.00 or 2.01 from the app. The text of the app is correct for them, because [the same presses](targets.md#tests-with-151-152-200-and-201) operate without the app. For the wizard, see [the trial with the real setup](#trial-with-the-real-setup).
- We did not try the GPU, Wayland or a controller, and we did not listen to the sound.

### Trial with real sticks

`app/tests/real_stick.rs` adds a program to a stick that the firmware wrote, and to a new stick. `PROGRAM` is the folder of a [program](guest-programs.md) without `%`. `PROJECT` is an empty clone with two consoles that have completed settings: `old` with a used stick, and `new` without a stick. Give full paths:

```bash
PROJECT=FOLDER PROGRAM=FOLDER cargo test --manifest-path launcher/Cargo.toml -p launcher --test real_stick -- --ignored
```

On 2026-12-26, the used stick had a file that a program saved through firmware 1.50. The Python tools found all old files without a change, and the new files were equal to the originals.

The app also made a new stick of 1 GB and added the program `colors`. The menu of 1.50 showed the free space of 1022 MB and the program, "Invented colors". The program started, and the run ended during the animation of the firmware. Thus we did not see the picture of the program.
