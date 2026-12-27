# Use the app

The desktop app makes PSP consoles on your computer, and starts them in a window. You do not need a terminal after the first command. You need these files:

- **The updater of a firmware from 1.50 to 2.50, or of 6.61.** It is a file with the name `EBOOT.PBP`. This project has no firmware, and this page does not tell where to get it.
- **The folder of an ARK-4 release,** only for firmware 6.61. [Firmware 6.61 with ARK-4](#firmware-661-with-ark-4) has the steps.
- **An ISO file,** if you want to start a disc.

If you want to use only a terminal, read the [quickstart](setup.md#quickstart).

## Start the app

These commands get everything and start the app on Debian 13. You can paste them without a change:

```bash
sudo apt install -y git python3 &&
git clone https://github.com/JustAWhiteBloodCell/psp-hardware-emulator.git &&
cd psp-hardware-emulator &&
python3 -I tools/launcher.py
```

The last command shows the absent programs, and it installs them after you press Enter. Then it builds the app. The first time, this needs the Internet and some minutes.

**If you have the folder already,** and each time later, use this command in the folder `psp-hardware-emulator`. It gets the newest version, and it also builds the emulator again if a console uses it:

```bash
git pull && python3 -I tools/launcher.py
```

Do not close the terminal while you use the app.

## Make a console

A console is one PSP with its firmware, its settings and its Memory Stick.

1. Click "Consoles" at the left, and then "New console".
2. Click "Select the file", and select your updater. You can also drop the file on the window.

This page of the app tells you which file to select:

![The page "New console" with the buttons "Cancel" and "Select the file"](pictures/app-new-console.png)

3. Wait while the app examines the file. If the emulator cannot start this firmware, the app tells it here in red.
4. If the app asks "Can the app use the internet?", click "Yes". It gets the keys from the address that it shows.
5. Wait for the text "The console is ready." The first setup builds the emulator, which takes some minutes.

The name of the new console is its version, for example "PSP 2.50". If you click "Stop" or an error comes, nothing is lost. Click "Continue the setup" on the page "Consoles", or "Try again".

### Firmware 6.61 with ARK-4

ARK-4 is custom firmware. The emulator starts 6.61 only with files of ARK-4, because we have no copy of the [boot ROM](hardware/boot.md) of the PSP. This project does not have ARK-4, and this page does not tell where to get it.

1. If your ARK-4 release is a ZIP file, extract it first.
2. Do the steps of [Make a console](#make-a-console) with the updater of 6.61. The app then asks for ARK-4.
3. Click "Select the folder", and select the folder of the release. You can also drop the folder on the window.

This is the page for the folder:

![The page that asks for the folder of ARK-4, with three buttons](pictures/app-ark-folder.png)

If the app shows names of absent files, select a different folder, or extract the release again. If you selected the incorrect updater, click "Select a different updater".

When the folder is correct, the setup starts immediately. The page "Consoles" shows "Firmware 6.61 with ARK-4" for this console.

### The first start

1. Click "Start". A new window shows the console.
2. If a blue page tells that the settings are corrupted, press the key C. This is correct for 1.50 to 1.52, because a new console has no settings. A console of 2.00 to 2.50 from an older version of this project can also show it.

   With 6.61, do not press it. This repair [destroys the partition table](formats/nand-image.md#repair-with-661) of the console. A new console of 6.61 does not show the page. If you see it, click `End` and make a new console.
3. Select your settings. The right arrow key goes to the next page.
4. On the last page, press the key X.
5. When you see the menu, click `End` above the picture. This writes your settings.

The app shows the same steps while a console runs for the first time:

![The page "Consoles", with one console that is ready, and the steps of the first start below one that runs](pictures/app-consoles.png)

## Use a console

[Buttons](playing.md#buttons) has the keys, and [Menu bar](menu-bar.md) tells what is above the picture. Always end a console with `End`, or close its window.

| You want to | Steps |
|---|---|
| Start a console | Click "Start" |
| Copy a console | Click "More", and then "Duplicate". The app selects the name of the copy |
| Change the name of a console | Click "More", and then "Change the name". Type the name, and click "Save" |
| Delete a console | Click "More", and then "Delete". Read what you lose. Then click "Delete it" or "Keep it" |

A copy has the same settings and the same Memory Stick. You cannot change a console while it runs, so it has no buttons.

**To make a backup,** duplicate the console. All consoles are folders in `firmware/consoles`, and the name of a folder is the name of the console. You can copy the complete folder to a different disk while the console does not run.

## Use a Memory Stick

A new console has an empty Memory Stick. Click "Memory Sticks" at the left to see all of them.

**End the console first.** You cannot change the Memory Stick of a console that runs.

### Copy a file to the Memory Stick

1. Click "Show the files" at your Memory Stick.
2. Click "Programs" for a program, or "Saved games" for a saved game.
3. Click "Add files" for one `EBOOT.PBP`, or "Add folders" for a folder. You can also drop files on the window.

**A program for firmware 1.50 can have two folders,** `NAME` and `NAME%`. Select both of them in the dialog. The program does not start without the second one.

### Copy a saved game to your computer

1. Click "Show the files" at your Memory Stick, and then "Saved games".
2. Click "Copy to the computer" at the saved game.
3. Select a folder on your computer. The app makes the copy in it.

The picture shows one saved game on a Memory Stick:

![The files of a Memory Stick, with the folder of one saved game and its buttons](pictures/app-stick-files.png)

To bring it back, click "Saved games" and then "Add folders". Select the folder of the saved game.

### Make a backup

1. Click "More" at the Memory Stick, and then "Make a backup copy".
2. Wait until the new Memory Stick is in the list, with the text "in no console".

A Memory Stick in no console is in the folder `firmware/sticks`, as `NAME.img` and `NAME.changes`. For a copy on a different disk, always copy both files. The Memory Stick of a console is in the folder of the console.

### Use a different Memory Stick in a console

1. To make a new one, click "New Memory Stick", and select a size. With "Select a folder", it gets the contents of a folder of your computer.
2. A console has only one Memory Stick. Click "More" at the present one, and then "Take it out". It stays in the list with all files.
3. Click "More" at the new one, and then "Put it in" with the name of your console.

"Delete" and "Change the name" are only for a Memory Stick that is in no console.

**Before you change a Memory Stick,** save in the game, and not only with `Save` above the picture. After a change, `Load` above the picture refuses the old state. The app tells you if a console has such a state.

## Start a disc

1. Click "Discs" at the left, and then "Add a disc". Select an ISO file, or drop it on the window. The file stays at its place.
2. Click "Play".
3. If more than one console is possible, select one of them.

Each disc tells which firmware it needs:

![The page "Discs" with two invented discs. One needs firmware 1.50, and the other one needs 2.50](pictures/app-discs.png)

The app also shows the ISO files in the folder `firmware/games`.

## Messages

Click "Close" next to a message to remove it.

| Message | What to do |
|---|---|
| "the emulator cannot start firmware ..." | Use an updater from 1.50 to 2.50, or of 6.61 |
| "This folder is not a complete ARK-4 release." | Extract the release again, and select its folder |
| "... is not a correct updater" | Select a different file. A firmware file has the name `EBOOT.PBP`, but a program for the PSP has the same name |
| "Open a terminal, and start these commands." | Click "Copy the commands", and start them in a terminal. Then click "Try again" |
| "the setup cannot continue without the network" | Click "Try again", and then "Yes" |
| "The setup stopped, and it did not tell the reason." | Click "Show details". Then click "Try again" |
| "A setup runs now." | Wait for its end, or click "Stop" on the page "Setup" |
| "The emulator cannot start: ..." | Make a new console. This builds the emulator |
| "The emulator stopped because of an error: ..." | Read the reason after it. [Errors](playing.md#errors) has the usual ones |
| "The console runs now. Close its window first." | Click `End` in the window of the console |
| "This name is not possible." | Use a different name, without the characters that the message shows |
| "This name is in use." | Use a different name |
| "Each console has a Memory Stick." | Take one out first |
| "The folder also contains ..., which is not from a console." | Move this file to a different folder. The app deletes only its own files |
| "The app does a different job now." | Wait until the text about the job goes away |
| "The Memory Stick is full." | Delete files from it, or use a larger one |
| "This file has saved data, but its Memory Stick is absent" | Do not delete the file. The computer probably stopped while the app moved the Memory Stick |
| "The folder has ... already." | Select a different folder for the copy |
| "This disc needs a console that is ready ..." | Make a console with this firmware or a newer one, or end the one that runs |
| "This file is compressed." | Change it to an ISO file with the program that made it |
| "This file is not the image of a PSP disc." | Select a different file |
| "The dialog cannot open: ..." | Drop the file on the window |
| "The disk is full." | Delete files from your computer |

## How we made the pictures

This command makes the pictures again. It needs no firmware, and all names in them are invented:

```bash
cd launcher && PAGES=../../docs/pictures cargo test --locked -p launcher --test guide
```
