# Install ARK with FasterARK

FasterARK is a program for the PSP that installs the custom firmware ARK on the official firmware 6.61. This guide does it in the emulator, with one new console. The [FasterARK project](https://github.com/PSP-Arkfive/FasterARK/) makes the program. [1]

This repo has no file of FasterARK.

## Do you need this?

| Your situation | Use this |
|---|---|
| You only want 6.61 with a custom firmware | [6.61 with ARK-4](setup.md#start-661-with-ark-4). It is easier: one command, and no dump |
| You have no [dump of your boot ROM](dump-your-boot-rom.md) | [6.61 with ARK-4](setup.md#start-661-with-ark-4). FasterARK needs the official 6.61, which does not start without a dump |
| You have a dump, and you want the newer ARK or the same steps as on a real PSP | This guide |

`tools/start.py --ark` refuses the folder of FasterARK, because its files have a different form.

## How it operates

```mermaid
flowchart TD
    A[Official 6.61, with your dump] --> B[Start FasterARK from the stick]
    B --> C[ARK is active until the next start]
    C --> D[Start CustomIPL and install the cIPL]
    D --> E[ARK is active after each start]
    E --> F[The dump is not necessary]
```

A cIPL is a custom version of the [IPL](hardware/boot.md), which is the first program in the flash memory. The one of ARK does not need the bytes of a real boot ROM. Thus the console also starts with the boot ROM of this project.

## Before you start

You need three things:

- The updater of 6.61, with the name `EBOOT.PBP`.
- The [dump of your boot ROM](dump-your-boot-rom.md).
- A release of FasterARK, extracted into a folder. We tried only [this one](#release-that-we-tried).

First do [step 2 of the setup](setup.md#2-get-the-source). Do all steps below in the folder of this repo.

> **Do these steps only in the emulator.** We did not try them on a real PSP. There, an error during the installation of an IPL can make the console useless.

## Steps

### 1. Make a new console

Replace the two paths:

```bash
python3 -I tools/start.py /path/to/EBOOT.PBP --boot-rom /path/to/dump.bin --console firmware/consoles/fasterark --setup-only
```

The last line tells `The console is ready`. Your other consoles do not change.

### 2. Put FasterARK on the stick

The folder of the release must have the folder `PSP`. Replace the path:

```bash
ls /path/to/FasterARK_psp_full
```

You must see `PSP`. If you see a different folder, use the path of the folder that contains `PSP`. Then make the stick:

```bash
python3 -I tools/stick_image.py /path/to/FasterARK_psp_full firmware/consoles/fasterark/stick.img --megabytes 1024
```

The command replaces the empty stick of step 1. Do this before the first start of the console.

### 3. Start the console

```bash
python3 -I tools/start.py /path/to/EBOOT.PBP --boot-rom /path/to/dump.bin --console firmware/consoles/fasterark
```

1. Select your language, and press the right arrow key. Do the same for the time zone, the date and the nickname.
2. On the page "Setting List", press the key X.
3. Wait for the menu.

### 4. Start FasterARK

1. In the column "Game", select "Memory Stick" with the arrow keys. Press X.
2. Select "PSP FasterARK", which has a picture with the text "ARK". Press X.
3. Wait. Do not press a key. The PSP logo shows, the window becomes black, and then the menu of the console comes back.

ARK is now active, but only until the next start. Continue with step 5 immediately.

> **Do not start a function that makes new console IDs.** This installation does not need it, and we did not try it.

### 5. Install the cIPL

1. Go to "Game", "Memory Stick" again.
2. Select "cIPL Flasher". Press X.
3. Wait for the page with the three items "Install cIPL", "Revert to original IPL" and "Cancel and exit".
4. Make sure that "Install cIPL" is selected. Press X.
5. Wait for the text "Install complete. Restarting in 5 seconds...". The console then starts again.
6. When you see the menu, click `End` above the picture.

### 6. Start the console without the dump

Use this command for each later start:

```bash
target/fast/psp --console firmware/consoles/fasterark
```

To start a game, add `--disc /path/to/game.iso`. Do not use `tools/start.py` for this console now. It does not know that you installed a cIPL, so it continues to ask for the dump.

**To see that ARK is active,** press SELECT in the menu, which is the key Backspace. The menu of ARK opens. You can also start "cIPL Flasher" again, and select "Cancel and exit". The official 6.61 refuses this program.

## If it fails

| You see | Cause and correction |
|---|---|
| "This game cannot be started. The data is corrupted." for "cIPL Flasher" | ARK is not active. Do step 4 again, and do not end the emulator before step 5 |
| No programs in "Memory Stick" | The folder of step 2 was not correct. Move `stick.img` and `stick.changes` out of the folder of the console, and do step 2 again |
| `these changes are for a different Memory Stick image` | You made a new `stick.img` after a start. Move `stick.changes` to a different folder |
| `start: ... needs your dump of the boot ROM at each start` | You used `tools/start.py` without `--boot-rom`. After step 5, use the command of step 6 |
| A black window without the dump | The cIPL is not installed. Start with the command of step 3, and do the steps 4 and 5 again |
| `syscon does not support the switch command and value 0x3201`, or `a drawing area that is wider than the stride of the depth buffer` | Your emulator is too old. Get the newest source, and build it again. If the first text came after "Install complete", the cIPL is installed |

If you want to start again, make a new console with a different name.

## Tests

On 2026-12-29 and 2026-12-30 we did these steps in the emulator with an invented console, a dump of a PSP-1001, no display and the software driver. A script pressed the buttons. We did the steps 4 to 6 again with the emulator of the commit `778c4744`, from a start of the console, with the commands of this guide.

| Test | Result |
|---|---|
| "cIPL Flasher" on the official 6.61 | The firmware refuses it |
| FasterARK on the official 6.61 | It starts with no question, and the console goes back to its menu |
| "cIPL Flasher" after FasterARK | It starts |
| New start before the cIPL | The menu. SELECT has no effect, so ARK is probably not active |
| "Install cIPL" | "Install complete. Restarting in 5 seconds...", and then the console starts again by itself |
| SELECT after this restart | The menu of ARK opens, and it shows "Bootloader: cIPL" |
| The command of step 6, with our own boot ROM and no dump | The menu. SELECT opens the menu of ARK. "cIPL Flasher" also starts |

**Not tried:** a real PSP, the version "lite", the programs "Time Machine" and "ARK DC Installer", "Revert to original IPL", a game, plugins, the settings of ARK, and an update through the network. The emulator has no Wi-Fi.

### Release that we tried

The project replaces the files of its releases, so your file can be different. Ours was `FasterARK_psp_full.zip` with 34,375,604 bytes, and its newest file is from 2026-12-21. We downloaded it on 2026-12-24. On 2026-12-29, no release on the page of the project had this size.

## Sources

- [1] The [README of FasterARK](https://github.com/PSP-Arkfive/FasterARK/blob/797dc166a2e6fd27ff26eed6979957e993116b76/README.md), read on 2026-12-29. It gives the sequence for a PSP with official firmware 6.60 or 6.61.
