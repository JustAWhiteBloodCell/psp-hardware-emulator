# Setup for a different program

`tools/start.py` is for a person in a terminal. The launcher app starts the same tool with the options of this page, and reads one line of JSON for each event. The code is `tools/setup_events.py`.

## Commands

| Command | What it does |
|---|---|
| `python3 -I tools/start.py --check UPDATER` | Writes one event `check`. It changes nothing |
| `python3 -I tools/start.py --events --setup-only UPDATER` | Does all steps of the setup, and does not start the emulator |

- `--ark FOLDER` gives the folder of an ARK-4 release. 6.61 needs it or `--boot-rom`, and all other versions refuse it. The option also operates with `--check`. A console that has its image and its stick does not need it again.
- `--console FOLDER` selects the folder of the console, which must be in `firmware/consoles`. Without it, the folder is for example `firmware/consoles/psp-250`.
- With `--events` or `--check`, the standard output has only the events. The text of the started programs goes to the standard error.
- `--setup-only` also operates without `--events`, for a person.
- The tool never installs a program with `--events`.

## Events

| Event | Values |
|---|---|
| `check` | `version`, `can_start`, `reason`, `needs_ark` and `absent`. `reason` is null if the emulator can start this version with the given options. `needs_ark` is true for 6.61, also if the folder of ARK-4 is correct. It is false for `--boot-rom` without `--ark`, because the [official 6.61](setup.md#start-the-official-661) needs no file of ARK-4. `absent` is a list with the names of the absent files of ARK-4. It is empty if no file is absent, and also without `--ark` |
| `steps` | `steps`, a list with the `id` and the `text` of each necessary step |
| `start`, `done` | `step`, the id of the step that starts or ends |
| `progress` | `step`, `done` and `of`. Only the step `nand` has this event. `done` is the number of complete parts |
| `ask` | `id`, `text` and `address`. See [The question](#the-question) |
| `error` | `step`, `code`, `text` and `commands`. `step` is null before the first step. `commands` is a list of the commands that a person can start, and it can be empty |
| `ready` | `console`, the full path of the folder. This is the last event of a correct setup |

The names in `absent` start from the folder that has the files. For a release, this is its inner folder `DCARK`, and for each other folder it is the folder itself. An example is `kd/ark_inferno.prx`.

The ids of the steps are `programs`, `keys`, `boot-rom`, `emulator`, `nand` and `stick`.

## The question

The event `ask` with the id `network` comes before the first use of the network. The tool then waits for one line on its standard input: `{"answer": "yes"}`. Each other line and the end of the input mean no, and the tool stops with the code `refused`. The answer is for the complete run.

The tool uses the network for the keys, for an updater with a web address, and for the Rust packages. If the folder `target` exists, it does not ask before the build. After an update of the emulator, the build can thus load a new package without a question.

## Codes of an error

| Code | Cause |
|---|---|
| `no-file` | The updater, the disc or the file of `--boot-rom` does not exist |
| `wrong-boot-rom` | The file of `--boot-rom` does not have 4,096 bytes |
| `not-an-updater` | The file is not a correct updater |
| `cannot-start` | The emulator cannot start this version, or `--ark` came with a version that is not 6.61 |
| `needs-ark` | 6.61 needs `--ark` with the folder of an ARK-4 release, or `--boot-rom` with a dump of the boot ROM |
| `needs-boot-rom` | The firmware 2.71, 3.52 or 5.50, or the console with the official 6.61, needs `--boot-rom`, and it is absent |
| `absent-keys` | No command gives some of the necessary keys. The text has their names |
| `unknown-ipl` | The updater has more than one IPL for this model |
| `ark-files` | The folder of `--ark` has not all necessary files. Only this error has one more value, the list `absent` with their names |
| `wrong-folder` | The folder of `--console` is not in `firmware/consoles` |
| `console-exists` | The folder has the image of a different firmware, or the other type of 6.61. A stopped setup without an image does not cause this error |
| `absent-programs` | A program is absent. `commands` has the installation |
| `refused` | The answer to the question was not yes |
| `no-network` | A download failed |
| `no-regions` | The image cannot read a disc. Only without `--setup-only` |
| `command-failed` | A started program failed. Its text is in the standard error |
| `file-error` | The tool cannot read or write a file |
| `interrupted` | The tool got SIGTERM or SIGINT |

## End

The exit code is 0 after `ready` or `check`, 1 after `error`, 143 after SIGTERM, and 130 after SIGINT. Wrong options give 2, and no event.

After SIGTERM, the tool first ends the program that it started, and then removes the incomplete files. The keys, the console image and the stick get their names only when they are complete. Complete parts stay, so a new start continues from there.

## Files of the console

The setup writes two small files into the folder of the console, so the app does not have to read the image:

| File | Contents |
|---|---|
| `firmware-version` | The version, for example `2.50` |
| `custom-firmware` | `ARK-4`. Only a console with ARK-4 has this file |

## Tests

`tools/test_start.py` examines each event with stand-ins for the programs. `tools/test_setup_programs.py` examines that a stop waits for the started program.

On 2026-12-26 we also used the real tools in an empty clone on Debian 13, with a stand-in for the build of the emulator:

- A complete setup of 2.50 gave the events of this page, and ended with `ready`.
- Six stops with SIGTERM during the step `nand` left no incomplete file. A new start then made the same image of 1.50 as a setup without a stop.

We did not try an absent network, a stop during the build, or the launcher app.
