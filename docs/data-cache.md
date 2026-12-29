# Data cache: result of a trial

The emulator has [no data cache](hardware/cpu.md#cache). A read of the main CPU always gives the value in the memory. This page has the results of a trial with a cache, for a later decision of the owner. The code is on the branch `spike/data-cache`, and it is not in the emulator.

**Result:** the cache corrects the lists of the internet browser of 6.61. It costs 0.1 to 1 ms for each frame in the menus and in a game title, and about 10 ms in a mission. All other scenes looked correct without it.

## What a program cannot do without a cache

- **Two values at one place.** A program writes a value around the cache, and then a different one with the cache. On a console, the memory keeps the first value until a write back. In the emulator, the second value replaces the first one immediately. The browser of 6.61 does this. See [Unknown behavior](unknown-behavior.md#data-cache).
- **Remove a change.** A `cache` instruction can discard a line that was not written back. In the emulator, the change is already in the memory.
- **Find its own faults.** A program that forgets a write back operates in the emulator, but not on a console.
- **Read the tags.** The instructions that read a tag give 0.

## How the cache of the trial operates

The variable `PSP_DATA_CACHE` switches it on. Without the variable, there is no cache.

| Behavior | Evidence |
|---|---|
| 16 KiB with lines of 64 bytes, in 128 sets of 2 lines. Address bits 6 to 12 select the set | `documented` [1] |
| A new line replaces the line of the set that was not used for the longest time | `documented` [1] |
| A write goes only to the cache. A write without a line reads the line first | `documented` [1] |
| The graphics engine, the DMA and the Media Engine use the memory, and not this cache | `documented` [1] |
| Operation `0x14` writes back and removes only the older line of a set | `documented` [1] |
| Operation `0x18` makes a changed line and does not read the memory | `documented` [1] |
| After operation `0x18`, the line keeps its old bytes | `guess` |
| Operation `0x19` removes a line without a write back | `documented` [1] |
| Operation `0x10` gives the tags. Bits 0 to 18 have the address from bit 13, bit 19 tells that the line is valid, and bit 20 that it has a change | `inferred` from the kernels of 1.50 and 6.61 |
| The address in a tag has bit 31 of the segment | `inferred` from the kernels of 1.50 and 6.61, which compare it with a range at `0x8...` |
| An access finds a line only if the segment is the same | `guess`. A trial without this rule gave the same pictures |

Addresses with `0x4000_0000` go around the cache. The instructions also go around it. The boot ROM has no cache in the trial. A miss costs about 55 to 70 cycles on a console, which is `documented` [2]. The trial does not add this time.

A saved state writes all lines back first, so its format did not change.

## What was equal and what was different

Each scene ran with and without the cache, with the software driver. We compared one picture in each 60 frames.

| Scene | Equal pictures | Result |
|---|---|---|
| Start of 6.61 | 21 of 21 | |
| Three walks through the menu of 6.61 | 52 of 52 | |
| Settings of 6.61 | 19 of 19 | |
| Start of 6.61 with a disc | 33 of 33 | |
| First 460 frames of 6.61 | 7 of 7 | The CPU was at a different address at the end |
| Our programs for the dialogs and the saves, on 1.50 | 121 of 121 | |
| A game title and a save of the game | 13 of 13 | |
| Start and menu of 1.50 | 45 of 48 | The number in the nickname was different |
| A mission | 0 of 3 | The camera and the persons were at slightly different positions. The pictures looked correct |
| Internet browser of 6.61 | Not compared | 93 lists were correct, and then it stopped |

- The firmware possibly makes the number in the nickname from a random value. This is a `guess`.
- We do not know the cause of the difference in the mission.
- We found no fault of our boot ROM, our programs or the sequence of our DMA in these scenes.

**The browser** writes a matrix with the cache over a list for the graphics engine. The list starts about 900 instructions later. In list 94, an interrupt in this time moved the line to the memory, and the engine read the matrix as commands. The cache alone thus does not prevent this. The emulator stopped there, because it did not know the [values after the end of a matrix](hardware/graphics-engine.md#values-after-the-end-of-a-matrix). It now knows them, and the browser runs without a cache.

## Cost

These are milliseconds for each frame at full speed. The time has all work and all waits for the GPU. Each number is the median of four alternate rounds with the GPU driver.

| Scene | Without the change | Cache off | Simple cache | Flat cache |
|---|---|---|---|---|
| Menu of 1.50 | 4.09 | 3.71 | 4.72 | 4.14 |
| Menu of 6.61 | 5.63 | 5.54 | 6.62 | 6.41 |
| A game title | 12.63 | 12.29 | 13.09 | 12.39 |
| A mission | 176.72 | 175.59 | 195.88 | 185.34 |

- "Simple" keeps each line as one value. "Flat" keeps the tags and the data in separate arrays.
- The rounds of one number were different by up to 1.8 ms, and in the mission by up to 12 ms. Only the direction is certain.
- An option that is off showed no cost.
- We did not try to keep the tag together with the page of the fast path. This can be faster.

## What can break

- A program of ours that starts a DMA or a list without a write back.
- A run with a saved state can become different from a run without one, because the save empties the cache.
- A wrong rule in the table above can stop the start of a firmware. In our first version, the tags had no segment. 1.50 then stayed black, and 6.61 stopped.

## What we do not know

- **Does an access find a line of a different segment?** Write a value through `0x0...` with the cache, and read it through `0x8...`. Then write the line back, and read it again.
- **Which bytes has a line after operation `0x18`?** Fill the two lines of a set, use the operation on a third address, and read it.
- **When does the console move the line of the browser to the memory?** The trial has no time for a miss, so this moment is not exact.

We did not run the full checks and the firmware suite with the cache. The scenes and the times are from the commit `6d064c8`. There, operation `0x14` wrote back the two lines of a set. The last commit has the correct operation, and it ran only in the browser and in the starts of 1.50 and 6.61.

## Sources

1. PPSSPP documentation, [caches](https://www.ppsspp.org/docs/psp-hardware/cpu/caches/)
2. PPSSPP documentation, [timing](https://www.ppsspp.org/docs/psp-hardware/cpu/timing/)
