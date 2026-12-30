# Tests

## Test-driven development

Use this cycle for each change of behavior:

1. **Red.** Write one small test. Run it. Make sure that it fails, and that it fails for the correct reason.
2. **Green.** Write the minimum code that makes the test pass.
3. **Commit** the test and its code together. Write in the commit message how the test failed before the code.
4. **Refactor.** Improve the code while all tests pass. Commit this separately.

A test that fails because the code does not compile is not red. Add an empty function first, and then run the test.

Get the expected value before you write the code. Take it from a source or from a console. Do not copy it from the output of the emulator.

Documents and spikes do not need a test first. All other changes do.

All tests pass in each commit. Thus `git bisect` can find a bad change.

## Regression tests for bugs

Each bug gets a test before it gets a fix.

1. Reproduce the bug.
2. Make the smallest test that shows it, in the lowest tier that can. If firmware found the bug, make a tier 1 or tier 2 test that does not need firmware.
3. Make sure that the test fails without the fix.
4. Correct the bug. Make sure that the test passes.
5. Give the test a name that tells what went wrong. Add the issue link in a comment.

Keep regression tests permanently. If new evidence shows that a test is wrong, change it in a separate commit. Give the evidence.

## Tiers

| Tier | What it examines | What it needs | When it runs |
|---|---|---|---|
| 0 Hygiene | Files in git and scripts | Nothing | Each change |
| 1 Unit | One instruction or device | Nothing | Each change |
| 2 Guest | Our small PSP programs, from the reset vector | Nothing. The built programs are in git | Each change |
| 3 Firmware | Real firmware gets to known milestones | Your files in `firmware/` | Only when a person starts it |
| 4 Console | The same guest programs on a real PSP | A PSP-1001 | Manually, to answer a hardware question |

Tiers 0, 1 and 2 must pass on a new clone. The computer must have Rust, the SDL3 development files and the software Vulkan driver of Mesa. The tests of `crates/gpu` and of the renderer use this driver without a display, so each computer uses the same type of GPU. See [Setup](setup.md#1-install-the-packages-rust-and-the-psp-compiler). Tier 2 and tier 4 are only a design now.

## Complete features

A feature is complete only if a program of the [feature suite](feature-suite.md#when-a-feature-is-complete) examines it and passes on 1.50. If no program is possible, the table of features on that page gives the reason. The suite does not run on each change.

## Calculations on the GPU

This rule is for the transformation and the light, which only the shaders calculate. See [design.md](design.md#decisions).

- The tests have a small reference in Rust. It calculates the same result on the CPU. It is only test code, and not a second renderer.
- Write the reference from the formulas in [graphics-engine.md](hardware/graphics-engine.md), and not from the shader. Then one error does not get into both.
- A test draws with the software Vulkan driver, downloads the pixels and compares them with the reference.
- The software driver needs approximately 1.2 seconds for the compute programs of a process, and 87 ms for each [pipeline](design.md#shared-pipelines). Thus all scenes of one test share the compute programs, the two shaders and the pipelines. With this, the renderer tests need approximately 2 minutes with 3 threads, and not 6.
- All other parts of the renderer are new in each scene: the images, the buffers, the textures, the waiting draws and the counters. Each test has its own process and its own device.
- Shared pipelines can hide an error when a renderer makes a pipeline again, or when it releases one. The tests in `renderer/pipelines.rs` examine this with renderers that have their own pipelines.
- Each comparison has a tolerance. The page gives the reason for it.
- Include unusual values: W of 0 or less, vertices behind the camera, very large coordinates and a scale of 0. Examine all types of light.
- Put vertices exactly at each limit. A random position is almost never there, so a comparison with random shapes does not find `>=` in place of `>`. The tests in `renderer/limits.rs` examine the limits of a shape. `renderer/light.rs` has a test for the limit of a spot light, and `renderer/texture_levels.rs` has one for a pixel on the upper side of a triangle.

## Tier 2: guest programs

- We write these programs and build them with pspdev. The source is adjacent to the binary.
- They use invented keys. Thus we can test the full path from the boot ROM to the IPL without Sony keys.
- They report through the serial port. Each check has one line. The last line is `PASS` or `FAIL`.
- Write them so that they can also run on a console. The console output can make a fact `verified`.

## Tier 3: firmware suite

The default test run does not include this suite. A person starts it with this command:

```bash
python3 -I tools/firmware_suite.py
```

The suite operates with 1.50 only. [targets.md](targets.md) lists the other versions, which have no cases yet. Give the name of a case to run only that case and the cases that it needs. The exit code is then not `0`, because the suite is not complete.

### Files that the suite needs

| File | How to get it |
|---|---|
| The updater of 1.50, in `firmware/updaters/` | The owner supplies it. The suite finds it by its SHA-256 |
| `firmware/keys.txt` | See [firmware/README.md](../firmware/README.md#keys) |
| `bootrom/build/bootrom.bin` | `make -C bootrom build/bootrom.bin` |
| The software Vulkan driver of Mesa | See [Setup](setup.md#1-install-the-packages-rust-and-the-psp-compiler) |

The suite makes the NAND image from the updater each time, so it also tests our tools. It uses no data of a console and no game. It writes only into `firmware/suite/`, which Git ignores.

### Cases

| Case | What it does |
|---|---|
| `first-start` | Starts with no settings. It presses the buttons for the repair and for the first questions, until the menu shows |
| `menu` | Continues from the end of `first-start`. It goes to Settings and opens System Settings |
| `memory-stick` | Continues from the end of `first-start` with a stick that has an invented title and no program. The menu shows the insertion, a removal and the title. Then "Format Memory Stick" formats the stick |
| `sleep` | Continues from the end of `first-start`. The console sleeps and wakes up two times. After each wake-up, the menu shows the same item as before and accepts a button |
| `second-start` | Starts again with the kept NAND changes and syscon state. The menu shows with no message |
| `saved-state` | Continues from a state in the middle of `menu`. The state at the end must be equal to that of `menu`, byte for byte |
| `disc` | Starts with an invented region table and an [invented disc](formats/invented-disc.md). The menu shows the title |

`first-start` and `disc` run first. The suite makes new states in each run, and it starts a maximum of three programs at the same time. All cases together need 6 to 9 minutes, and more if the computer is busy.

A case passes only if all these results are correct:

- The program gets to the last step and does not stop.
- The warnings are the same. An absent warning is also a difference.
- The selected pictures have the same SHA-256.
- For `memory-stick`, the file with the changes of the stick has the same SHA-256. Thus the case also examines what the firmware writes. Two equal runs gave the same file.

A run needs approximately 0.4 GB in `firmware/suite/`. If the disk is full, the case or the complete suite fails, and the text gives the reason.

The exit code is `0` if all cases passed, and `1` if a case failed. It is `2` if a file is absent or a case did not run, also if the other cases passed. **A skip is not a pass.**

### Expected results

`tools/firmware_suite/150.txt` has the expected results. It contains hashes, step numbers, warnings and our names for the screens. It does not contain data of the firmware.

- **A hash is not evidence.** It comes from our emulator. It shows that a picture changed, and not that a console draws the same picture.
- **Only the software driver.** Each GPU can round differently. The suite selects the software Vulkan driver of Mesa, and refuses each other driver.
- **Time changes a picture.** The menu has animations. If a change makes the emulated hardware faster or slower, the same frame shows a different moment, and its hash changes. Compare the two pictures before you update a hash.
- **Different versions.** Another version of Mesa can possibly give other hashes. This is a `guess`. The case then fails, and the suite shows the two versions.
- **Equal runs.** The suite gives the program no clock and no variable of the host. The kept files are new in each run.

After a failure, the suite keeps the output of the program and the changed pictures. It shows their paths. Remove these files after you examine them. They show graphics of Sony, so do not commit them.

If a change of the emulator correctly changes the results, do these steps:

1. Run `python3 -I tools/firmware_suite.py --update "REASON"`. It shows the old and the new hash of each changed picture.
2. Look at each new picture.
3. Commit `150.txt` together with the change. Give the reason in the commit message.

The suite does not write the file if a case is not complete. To stop the suite, press Ctrl+C. It then stops its programs and removes their files.

### Rules for more versions

- **Milestones.** These are the points that a version must get to:
  1. The updater is parsed.
  2. The updater is unpacked.
  3. The NAND image is built.
  4. The IPL starts.
  5. The second stage of the IPL starts.
  6. The kernel starts.
  7. The first frame shows.
  8. The home menu operates.
- **No steps back.** For 1.50, the cases replace the milestones. For a version that does not show the menu, put its last milestone in git. If the version stops before it, the suite must fail.
- **Identify files by SHA-256.** Do not trust the version in the file. Our 3.80 updater says `9.99`, and our 1.00 updater gives no version.
- **Repeatable.** Each run uses a fixed number of steps, a fixed clock and a fixed random seed. The output gives the emulator commit and the SHA-256 of the updater. It also tells if the boot ROM is real or recreated.

## Trial of the feature suite

The automatic tests of the [feature suite](feature-suite.md) use invented results and do not start a program. Thus they cannot find a program that writes its result to a file with a wrong name. This fault occurred. This trial finds it:

```bash
guest/test.sh
python3 -I tools/feature_suite.py --console FOLDER --only threads --ways disc
```

`FOLDER` is a console folder with 1.50 and completed settings. The line of `threads` must show `PASS`. The exit code is `2`, because one program is not the complete suite.

A person must do this trial after a change to one of these parts:

- `guest/suite/common/` or `guest/program.mk`
- `tools/feature_suite.py`, `tools/feature_runs.py`, `tools/feature_results.py` or `tools/stick_changes.py`
- An option of the emulator that the suite uses

Write the result in the report of the change. The trial needs the firmware of the user, so `tools/check.sh` does not do it.

## Console checksums

The [exact](https://github.com/hrydgard/pspautotests/tree/46f66ae/tests/gpu/exact) tests of pspautotests have 136 jobs for the graphics engine. A job is a display list with its data. For each job, the author gives the CRC-32 of the pixels or the depths that a console calculated.

- One wrong bit changes the checksum, so an equal checksum is strong evidence. A different checksum does not show which pixel is wrong.
- We run the display lists with our renderer, outside git. pspautotests has no license, so its data is not in this repository.
- The checksums do not tell the model of the console.
- The state stays from one job to the next one. Each job starts with the clear of the library, which sends the address and the width of the color buffer, but not its pixel format. Without this rule, six jobs are different.

## Recording of the VFPU

The [VFPU recorder](../tools/vfpu_record/README.md) runs on a console and writes the results of the VFPU to a file. This command compares all of them with our CPU:

```bash
VFPU_RECORDING=$PWD/firmware/vfpu/vfpu.bin cargo test --release -p psp-core --test vfpu_recording -- --ignored --nocapture
```

- The default test run does not include this test. Without a file, it fails with the text "NOT RUN".
- The table has one line for each section, with the number of equal, different and stopped calculations. A calculation is stopped if our machine does not emulate the instruction. It is not a pass.
- Each line with a difference has one example.

## Recording of cases

The [case recorder](../tools/case_record/README.md) will run short programs for the CPU, the FPU and the VFPU on a console. This command compares its file with our CPU:

```bash
CASE_RECORDING=$PWD/firmware/cases/cases.bin cargo test --release -p psp-core --test case_recording -- --ignored --nocapture
```

- There is no recording yet. The tests of the reader and of the comparison use invented cases.
- The default test run does not include this test. Without a file, it fails with the text "NOT RUN".
- The table has one line for each group, with the number of equal, different and stopped cases. A stopped case is not a pass.
- Each different case has a line with its instructions, and with each register that is different.
- If a case stopped the console, the file ends after the last complete group. The test compares these groups, shows the table and fails at its end.

## Speed of blended triangles

This program measures the two methods for [old colors](design.md#positions-from-the-gpu) with the GPU of the computer:

```bash
cargo run --release -p psp --example triangle_speed
```

It needs Rust, the SDL3 development files and a Vulkan driver, but no file of the user and no firmware. It draws invented triangles, and it writes no files. The result is text with the names of the GPU and of the driver, and one line for each scene.

- "a pass for each" is the time of a draw without the positions, and "read back" is the time with them. If "read back" is faster from a different number of triangles, change `FEWEST_TO_READ`.
- "same pixels" must always be "yes". If not, there is an error in the renderer or in the driver.

`tools/check.sh` runs only a small test of this program, with the software driver.

## Commands

| Command | Function |
|---|---|
| `tools/check.sh` | Runs tier 0. It also runs the Rust checks when the workspace is in git |
| `tools/shaders.sh build` | Compiles the shaders with `glslc`. Run it after you change a shader or a `.glsl` part, and commit the results |
| `tools/shaders.sh check` | Finds a compiled shader that does not agree with its source. It does not need `glslc` |
| `guest/test.sh` | Builds [our own programs for the PSP](guest-programs.md) and examines their form |
| `guest/ipl/test.sh target/debug/psp` | Starts [our own IPL](own-ipl.md) in the emulator, with an invented key |
| `guest/rom-dump/test.sh target/debug/psp` | Starts the [dump program for the boot ROM](rom-dump.md) in the emulator, with an invented key |
| `python3 -I tools/rom_dump_stick.py` | [Adds this program](rom-dump.md#parts-on-the-stick) to a Memory Stick, and reads the dump |
| `python3 -I tools/firmware_suite.py` | Runs the [firmware suite](#tier-3-firmware-suite) |
| `python3 -I tools/feature_suite.py --console FOLDER` | Runs the [feature suite](feature-suite.md) with the firmware of a console folder. `--results FOLDER` shows the results from a Memory Stick, and `--stick IMAGE CHANGES` reads them from an image |
| `python3 -I tools/doc_pictures.py --console FOLDER` | Makes the [pictures of our own programs](documents.md#pictures) again. The console needs 1.50 and completed settings. `--only NAME` makes one picture, and `test-picture` and `menu-bar` need no console |
| `python3 -I tools/fw_inventory.py` | Lists the files that the suite can use |
| `python3 -I tools/pbp.py` | Lists, extracts, builds and verifies [PBP packages](formats/pbp.md) |
| `python3 -I tools/invented_disc.py` | Makes a [disc image with invented contents](formats/invented-disc.md) |
| `python3 -I tools/silent_mp3.py` | Makes a [silent MP3](formats/silent-mp3.md) |
| `python3 -I tools/stick_image.py` | Makes a [Memory Stick image](formats/stick-image.md#make-an-image-from-a-folder) from a folder |
| `python3 -I tools/vfpu_record/recording.py` | Examines a file from the [VFPU recorder](../tools/vfpu_record/README.md) |
| `python3 -I tools/ge_time_record/times.py` | Shows the costs in a file from the [GE time recorder](../tools/ge_time_record/README.md) |
| `python3 -I tools/wiki.py OUTPUT_FOLDER` | Makes the [pages of the wiki](documents.md#publication) |
| `python3 -I tools/ge_division_record/measurement.py` | Examines a file from the [GE division recorder](../tools/ge_division_record/README.md) |
| `python3 -I tools/ge_division_record/depths.py` | Examines the file of its run [`depths`](../tools/ge_division_record/README.md#sequence-of-the-depths) |
| `git config core.hooksPath .githooks` | Starts the commit hooks. Do this one time for each clone |
