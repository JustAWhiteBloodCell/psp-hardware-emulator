# Menu bar

The window of the emulator has one line of text above the picture. Use it to change the console during a run. The bar is not part of the PSP.

## Use

- **Mouse.** Click an item to start it.
- **Keys.** F10 opens and closes the selection. The left and right arrow keys select an item. Return starts it, and Escape closes the selection. On some desktops, F10 opens a menu of the window manager. Then use the mouse.

The machine continues to run while the selection is open. The PSP then does not get the keys, but it gets the buttons of the controller. A key that you hold when the selection opens or closes does nothing until you press it again.

You cannot select a gray item, because it cannot operate now. After the last step, only `End` operates.

| Item | Function |
|---|---|
| `Remove stick`, `Insert stick` | Removes the Memory Stick or inserts it again, with its changes. It needs `--memory-stick`. The label tells what the item does now |
| `Remove disc`, `Insert disc` | Removes the UMD disc or inserts it again. It needs `--disc` |
| `End` | Ends the run and closes the window. The program writes the same files as after the last step |

## Rules

- **The picture stays exact.** The bar has 12 lines of 480 pixels. The picture is below it and has its usual 480 x 272 pixels.
- **Files do not contain the bar.** `--picture` and `--pictures` read the picture from the machine. `--capture` removes the bar, and `--capture-window` keeps it.
- **Between two frames.** An item operates at the end of a frame, as the buttons do. If you start more than one item in one frame, only the last one operates. If you use the menu, two runs can be different.
- **The last change wins.** `--remove-memory-stick` and `--remove-disc` move the stick or the disc only at the start of the first frame and after the last frame. Between these frames, the menu can move it. If the two do the same change for one frame, the change occurs one time.
- **Text.** SDL draws it with its debug font, which has 8 x 8 pixels for each character. Thus the bar has space for 60 characters, and we have no font file. SDL has this function from version 3.2.0.

## Code

- `crates/psp/src/menu.rs` has the items and the selection. It does not use SDL.
- `crates/psp/src/controls.rs` gives each event to the menu or to the PSP.
- `crates/psp/src/menu_bar.rs` draws the bar.
