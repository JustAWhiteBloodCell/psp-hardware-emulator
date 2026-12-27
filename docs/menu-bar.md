# Menu bar

The window of the emulator has one line of text above the picture. Use it to change the console during a run. The bar is not part of the PSP.

In this picture, the bar is above the test picture. Only `End` is white, because the other items cannot operate without a console:

![The menu bar with six items above the color bars of the test picture](pictures/menu-bar.png)

This command makes the picture again:

```sh
python3 -I tools/doc_pictures.py --only menu-bar
```

## Use

- **Mouse.** Click an item to start it.
- **Keys.** F10 opens and closes the selection. The left and right arrow keys select an item. Return starts it, and Escape closes the selection. On some desktops, F10 opens a menu of the window manager. Then use the mouse.

The machine continues to run while the selection is open. The PSP then does not get the keys, but it gets the buttons of the controller. A key that you hold when the selection opens or closes does nothing until you press it again.

You cannot select a gray item, because it cannot operate now. After the last step, only `End` operates.

| Item | Function |
|---|---|
| `Remove stick`, `Insert stick` | Removes the Memory Stick or inserts it again, with its changes. It needs `--memory-stick`. The label tells what the item does now |
| `Remove disc`, `Insert disc` | Removes the UMD disc or inserts it again. It needs `--disc` |
| `Power` | Holds the power switch while the mouse button or Return is down. See the text below |
| `Save` | Saves the state of the console in the file of `--menu-state`. Then the bar shows "Saved" next to the items for 2 seconds. Gray without this option |
| `Load` | Loads this state again. Gray without this option |
| `End` | Ends the run and closes the window. The program writes the same files as after the last step |

A short press of `Power` starts the sleep of 1.50, and a new press ends it. The window is black during the sleep. If you hold the switch for more than 2 seconds, 1.50 switches the console off. In our run, this was 2.3 seconds after the press. The window is then black, and a new press starts the console again. See [the design](design.md#power-off). The key P has the same function.

If the window loses the focus, the mouse no longer holds the switch.

## Save and load

The option `--menu-state FILE` gives the file. The run has one state in this file, and the file can also come from an earlier run. The file contains data of Sony and of your console, so do not share it or commit it.

A state does not have [the changes of the Memory Stick](design.md#saved-states), so the program keeps a copy of them in its memory at a save. It also keeps the places of the stick and the disc.

- **Load in the same run.** The stick gets the changes that it had at the save. The stick and the disc go back to their places of that time.
- **Load in a later run.** The program has no copy then. The stick must have the same changes as at the save, and the stick and the disc must be in the same places. If they are not, the load fails with the reason.
- **An error changes nothing.** The machine, the stick and the disc continue as before. The bar shows the reason, and the terminal shows the complete text.
- **A load makes a new machine.** It has the same options as the first one, for example `--refuse-disc`. It uses the same GPU device, but it shares no buffer and no image with the old one. Draws that still wait in the old machine go away with it. The old machine goes away only after the load succeeded, and also a missing renderer is an error of the load.
- **The frame number goes back.** After a load, the run continues with the step and the frame number of the state. Thus `--press`, `--move-stick`, `--remove-disc`, `--remove-memory-stick` and `--save-state` apply again to these frames. `--pictures` replaces the pictures that this run wrote for them.
- **The state must be before the last step.** If it is not, the load fails.
- **The files for the next run agree with the last machine.** Approximately 2 seconds after the load, the program writes `--nand-changes`, `--syscon-state` and `--memory-stick-changes` [again](design.md#files-during-the-run). They then do not have the data of the old machine.
- **Only a saved state.** A save replaces a saved state, but no other file. It first writes a new file, so an error keeps the old state.

## Rules

- **The picture stays exact.** The bar has 12 lines of 480 pixels. The picture is below it and has its usual 480 x 272 pixels.
- **Files do not contain the bar.** `--picture` and `--pictures` read the picture from the machine. `--capture` removes the bar, and `--capture-window` keeps it.
- **Between two frames.** An item operates at the end of a frame, as the buttons do. If you start more than one item in one frame, only the last one operates. If you use the menu, two runs can be different.
- **The last change wins.** `--remove-memory-stick` and `--remove-disc` move the stick or the disc only at the start of the first frame and after the last frame. Between these frames, the menu can move it. If the two do the same change for one frame, the change occurs one time.
- **Messages.** The bar can show a text in place of the items, with a maximum of 58 characters. The next click on the bar, or F10, only removes it. After a save, "Saved" is to the right of the items, so all items continue to operate.
- **Text.** SDL draws it with its debug font, which has 8 x 8 pixels for each character. Thus the bar has space for 60 characters, and we have no font file. SDL has this function from version 3.2.0.

## Code

- `crates/psp/src/menu.rs` has the items and the selection. It does not use SDL.
- `crates/psp/src/controls.rs` gives each event to the menu or to the PSP.
- `crates/psp/src/menu_bar.rs` draws the bar on the window, or on a surface in the memory.
- `crates/psp/src/layout.rs` calculates the place of the bar and the picture in the window. A window with a different shape has black areas around them. The mouse uses this calculation, and a test compares it with the one of the SDL renderer.
- `crates/psp/src/session.rs` starts the items between two frames.
- `crates/psp/src/menu_state.rs` has the state of `Save` and `Load`.
