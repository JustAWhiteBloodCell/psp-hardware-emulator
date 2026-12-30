# Speed

This page tells where the time of the emulator goes, and compares the ways to make machine code for the main CPU (a JIT). It is a base for the decisions of the owner. From its proposals, the emulator has [more waiting draws](#more-waiting-draws), [kept buffers](#kept-buffers), a [larger fast path](#possible-changes) and [short loops](#the-two-cpus-at-work) for the two CPUs.

**Result.** In a heavy scene, the renderer has the largest cost. With the software driver, this cost is the wait for the drawing. With the GPU in our virtual machine, it was the [creation of new buffers](#one-frame-of-the-mission), and the renderer now [keeps them](#kept-buffers). It also [keeps the images](#kept-targets) of several color buffers. A JIT alone does not help there. After the graphics are faster, the main CPU becomes the limit, and full speed then needs faster machine code. The [first trial](#jit-trial) of a JIT gave almost no gain. The [present JIT](#the-jit) also translates the FPU and the VFPU, and a frame of the mission needs approximately 27 ms less CPU time. The GPU in our virtual machine is now faster than the software driver. With it and without a window, the title is [faster than full speed](#one-frame-now), but the mission is not. [With a window](#with-a-window), the title is also slower than full speed.

## Conditions

All times and counts on this page are `inferred` from the emulator, and no number is from a console.

- The two scenes are from a real game on 6.61: its title, and the start of a mission.
- **Measured with a software driver** (llvmpipe with 8 threads), except in [The GPU in a virtual machine](#the-gpu-in-a-virtual-machine). The waits and the times of a real GPU are very different.
- The program is a release build of commit `6d18eaf`, without a window and without pictures. A window reads each picture, so it needs more time.
- At this commit, the main CPU always has 222 MHz. The later [clock of the CPU](design.md#ticks) gives it a maximum of 333 MHz in this game. Only the sections before [Where the time goes](#where-the-time-goes), the [JIT trial](#jit-trial), [The two CPUs at work](#the-two-cpus-at-work) and [The fast path of the main CPU](#the-fast-path-of-the-main-cpu) use the later clock.
- No other large program ran during the measurement of the times. The first 20 frames after the load of the state are not in the numbers.
- There were two runs for each scene. The tables have the first one. All large parts of the second one differ by less than 4 %.
- The instrument was a patch outside git. A thread read the active part of the emulator each millisecond.

## With the correct clock

We measured the two scenes again on 2026-12-26, at commit `fab64d8`. The method is the same, but the title starts from a different saved state. No other large program ran. The numbers are for the first run and the second run.

| Measured with a software driver | Title, 300 frames | Mission, 60 frames |
|---|---|---|
| Time on the console | 5.0 s | 0.99 s |
| Time of the run | 12.9 s and 13.2 s | 72.7 s and 66.0 s |
| Speed | 39 % and 38 % | 1.4 % and 1.5 % |
| CPU time of all threads | 22.6 s and 22.8 s | 134 s and 126 s |
| Load of the computer (`uptime`) at the start | 5.5 and 3.2 | 4.1 and 2.0 |
| Draws in each frame | 11 | 9,177 |
| Waits for the positions in each frame | 1 | 37 |

The mission is slower than in the table below, because the faster main CPU makes more draws in each frame (`inferred` from the two counts).

## The GPU in a virtual machine

The computer of these tests is a virtual machine. It uses the real GPU of its host through the driver Venus (Mesa 25.0.7, AMD Radeon 780M). **We did not measure a GPU without a virtual machine**, and these numbers do not tell its speed.

We measured on 2026-12-26 at commit `fab64d8`, with a load between 1.1 and 4.8. There were two rounds, and each run had a maximum of 60 s with its start. The first frame after the load of the state is not in the numbers.

| Measured with the GPU in a virtual machine | Title | Mission |
|---|---|---|
| Measured frames | 62 and 108 | 2, only one round |
| Time for each frame | 0.78 s and 0.45 s | 11.1 s |
| The same with the software driver | 0.04 s | 1.1 s to 1.2 s |
| CPU time in the system for each frame, all threads | 0.42 s and 0.26 s | 6.3 s |
| Submissions in each frame | 13 | 285 |
| Waits for the GPU in each frame | 3 | 38 |
| New pipelines | 2 | 11 |

- **The mission has only one round with 2 frames**, so its numbers are not exact. In the other round, the time limit stopped the program before it wrote its numbers.
- **The two rounds of the title are very different.** The slow one had the highest load. We do not know if this is the only cause.
- **The creation of the buffers has the largest cost, not the submissions.** A [later test](#one-frame-of-the-mission) showed this. For each submission, the CPU time in the system is 20 ms to 33 ms. But the number of new buffers changes together with the submissions.
- **A new pipeline** usually needs less than 0.5 ms. In four of the six mission runs, with the runs of the changes below, one of them needed 19 ms to 25 ms. With the software driver, each one needs 78 ms to 116 ms.
- **All compute programs together** need 3 ms to 6 ms, and 1.1 s to 1.4 s with the software driver. The host can keep compiled programs, so the first start can be slower than our numbers.

**Two pixels are different.** The GPU and the software driver give different results for the same commands (`inferred` from runs from the same saved state):

| Picture of the mission | Pixel | Software driver | GPU in a virtual machine |
|---|---|---|---|
| Frame 8317 | (5, 40) | (16, 20, 24) | (24, 32, 41) |
| Frame 8324 | (129, 1) | (0, 8, 8) | (57, 69, 82) |

All other pixels of these two pictures are equal. In the title, 158 pictures were equal. We do not know the cause, and we have no picture from a console. It is thus a `guess` which value is correct. A picture of the same frame from a console can give the answer.

## The first start

On 2026-12-28 we measured the start of 1.50 with an invented console and the offscreen driver of SDL. The software driver was llvmpipe of Mesa 25.0.7 with LLVM 19. Each value has two rounds, and the load was between 0.7 and 2.5.

Frame 118 is the first frame that uses the compute shaders. Without a shader cache, the software driver now needs approximately 8 seconds for it, and it needed more than 20 before:

| Work of frame 118, software driver, empty cache | Round 1 | Round 2 |
|---|---|---|
| Before, commit `d73f429` | 21.4 s | 21.7 s |
| Now, with [the writes in one place](#the-writes-in-one-place) | 8.5 s | 8.1 s |

### Before the change

We measured this at commit `d73f429`:

| Work of frame 118 | Software driver | GPU in a virtual machine |
|---|---|---|
| Empty shader cache | 21.4 s and 21.7 s | 0.33 s and 0.31 s |
| Full shader cache | 0.24 s and 0.24 s | 0.39 s and 0.34 s |

- **The cause is the compiler of the driver.** During the long wait, one thread of the driver used the CPU, and 99.8 % of its samples were in LLVM. The main thread waited.
- **Almost all of the time is for one shader.** We used each compute shader one time before the first frame, without a cache:

  | Shader | First use |
  |---|---|
  | `bones.comp` | 0.19 s and 0.20 s |
  | `surface.comp` | 0.86 s and 0.91 s |
  | `transform.comp` | 0.96 s and 0.99 s |
  | `clip.comp` | 17.3 s and 18.2 s |

- **`End` waits too.** The main thread reads the events only at the end of a frame. With SIGTERM 10 s after the start, the program ended 18.5 s and 19.8 s later.
- **Limit of the numbers for the GPU.** The host of the virtual machine can have its own cache with our shaders from earlier runs, and we cannot empty it. Thus the first start on a new GPU can be slower. We did not measure a GPU without a virtual machine.
- **A first use before the first frame does not help.** Frame 118 then needed 2.6 s and 2.7 s, but the program waited 19.3 s and 20.4 s before the first frame.

### The writes in one place

`clip.comp` wrote complete triangles in many places, and the driver compiled each place again. The shader now puts the six corners into an array, and `main` writes them in one loop. It also calculates the corners in one place. We used each version one time without a cache, in two rounds:

| Version of `clip.comp` | First use, software driver |
|---|---|
| Before | 17.7 s and 17.5 s |
| Only one value for each write, with wrong results | 5.4 s and 5.4 s |
| Without the table for 1 / W, with wrong results | 10.4 s and 10.3 s |
| Only the writes in one place | 9.3 s and 9.3 s |
| The two changes, commit `c3d33da` | 3.8 s and 3.8 s |

The two versions with wrong results only show which part costs the time.

**On the GPU, only the start is shorter.** These times are complete runs with the start of the program, on the GPU in a virtual machine. The rounds were alternate, with a load between 1.1 and 2.5. Each value is a mean:

| Scene | Measurement | Before | Now | Difference |
|---|---|---|---|---|
| Title of a game, 300 frames | First, 4 rounds | 7.14 s | 6.19 s | 0.95 s |
| Title of a game, 300 frames | Second, 2 rounds | 6.63 s | 6.22 s | 0.41 s |
| Mission of a game, 30 frames | First, 4 rounds | 9.42 s | 8.54 s | 0.88 s |
| Mission of a game, 30 frames | Second, 2 rounds | 8.93 s | 8.60 s | 0.33 s |

In each measurement, the two scenes save almost the same time, although one has 300 frames and the other has 30. A gain for each frame gives different times. Thus the gain is probably in the start of the program. `inferred` from these numbers and the next table

A second measurement does not contain the start and the first frames after the load of a state. It also has alternate rounds on this GPU. Each value is the median for one frame:

| Scene | Rounds | Before | Commit `c3d33da` |
|---|---|---|---|
| Menu of 6.61 | 16 | 4.80 ms | 5.14 ms |
| Mission of a game | 8 | 154.75 ms | 157.43 ms |

**The mission has no clear difference.** The median of the differences in each round is 0.1 ms, and the new shader is the faster one there. But single rounds differ by up to 20 ms.

**The menu of 6.61 was slower with this commit.** It was slower in 14 of 16 rounds, and the median of the differences is 0.32 ms.

**The cause was corners that no shape uses.** The commit calculated four corners for each shape. But a rectangle or a line needs only two, and a point needs one. The shader now calculates only the necessary corners.

We measured this on 2026-12-29. One program read each shader from a file, so only the shader was different. The menu had 16 alternate rounds on the same GPU, without the start. The first use is with the software driver, in two rounds:

| Version of `clip.comp` | Median of the differences to the shader before `c3d33da` | Slower in | First use |
|---|---|---|---|
| Commit `c3d33da` | +0.49 ms | 16 rounds | 4.0 s and 4.2 s |
| Now, only the necessary corners | -0.10 ms | 5 rounds | 3.8 s and 4.4 s |
| An early end for shapes that are not visible | +0.45 ms | 16 rounds | 3.8 s and 4.3 s |
| An array of four corners, not six | +0.43 ms | 15 rounds | 3.9 s and 4.2 s |

The -0.10 ms is not a proven gain. The title and the mission of a game have no clear difference in 6 rounds.

**The position of data in the program also changes the times.** In 9 rounds, 113,920 bytes of unused data made a frame of this menu approximately 0.4 ms longer. Thus a difference below approximately 0.5 ms between two programs does not prove a change.

Between the first two measurements, we gave a known value to one vertex that the shader does not use. We do not know why the second gain is smaller.

**The results are equal.** A trial program gave 1,048,576 random shapes of all five types to the two shaders, also with infinity, NaN, 0 and very large numbers. All bits were equal, with the software driver and on the GPU. A version without the test for visible shapes gave differences. This program is not in git, because it needs the old shader. The pictures of the two scenes were also equal. The present shader has the same result in this trial, and the 134 pictures of the menu of 6.61 are also equal with the two drivers.

**We did not measure** a GPU without a virtual machine, a different game or a different version of Mesa.

### Other slow frames of the start

We measured these frames on 2026-12-28 with a copy of commit `d73f429` that writes the times. There were two rounds with each driver, and the load was between 1.4 and 1.8.

**Frames 1 to 29 need approximately 100 ms each,** with the two drivers. The console asks the NAND controller again and again if it is ready, and the emulator does each read.

| Part of frames 1 to 29 | Time |
|---|---|
| Complete work | 2.91 s to 2.99 s |
| The emulated machine | 2.79 s to 2.89 s |
| KIRK, a part of the machine | 0.01 s to 0.02 s |

- **The number of reads.** The console makes 5,425,140 accesses to device registers in these frames. Most of them read `0x1D101024` in frames 1 and 2, and `0x1D101038` after that. See [the registers of the NAND](hardware/nand.md#registers).
- **The time follows this number.** Frame 5 has 7,426 accesses and needs 21 ms. Frame 28 has 329,199 and needs 143 ms.
- **The cost of one read** is approximately 0.26 µs. We calculated it from a profile, in which half of the samples are in the reads.
- **The time of a page read controls the number of reads,** and this time is a [`guess`](hardware/nand.md#timing). With a different time on a console, these frames change.

**Frames 345 and 401 are slow only on the GPU in the virtual machine.** They need 0.26 s to 0.40 s there, but 38 ms and 65 ms with the software driver. The cause is not a new pipeline, because the program makes its three graphics pipelines before frame 118.

- **Frame 401.** The creation of two transfer buffers needs 0.17 s to 0.19 s, and the creation of 21 images 0.03 s.
- **Frame 345.** In one round, the creation of two images needed 0.21 s. In the other round it needed 0.4 ms, but the program stopped for 0.2 s at a place without a call to the GPU.
- **The reason is a `guess`:** the virtual machine stops while its host gives new graphics memory. A run on a GPU without a virtual machine can give the answer.

## More waiting draws

**The emulator has change A of the [possible changes](#possible-changes). Change B is only a trial, and the emulator does not have it.** With A, a maximum of 16,384 [draws can wait](design.md#waiting-draws), and their textures can have 64 MiB. Before, the maximum was 256 draws.

We measured the two changes on `fab64d8`, which has none of them. The later sections before [Where the time goes](#where-the-time-goes), [The two CPUs at work](#the-two-cpus-at-work) and the [JIT trial](#jit-trial) use commits with A, and also the measurements of D and E. The other times on this page are from commits without A.

| Mission | Without the changes | A | A and B (trial) |
|---|---|---|---|
| Software driver, 60 frames, two runs | 72.7 s and 66.0 s | 71.5 s and 80.4 s | 74.8 s and 71.2 s |
| GPU in a virtual machine, each frame, two rounds | 11.1 s, only one round | 4.2 s and 3.7 s | 3.6 s and 3.6 s |
| Submissions in each frame, 20 frames | 302 | 38 | 38 |
| Waits for the GPU in each frame, 20 frames | 40 | 8 | 8 |

- **With the software driver, there is no gain.** The waits for the positions become shorter, but the change of the target becomes longer by approximately the same time.
- **With the GPU in the virtual machine, the mission is approximately 3 times faster.** This factor is not exact, because the first column has only one round. B adds little.
- **The title has no proven gain.** In approximately 49 s, the GPU made 62 and 108 frames without the changes. With A it made 94 and 92, and with A and B 105 and 111.
- **The pixels are equal with the software driver**: 268 pictures of the menu of 6.61, 1,064 of the menu of 1.50, 301 of the title and 61 of the mission.
- With the GPU, the two different pixels above are the same with and without the changes.
- In the mission, a maximum of 3,488 draws waited, and their textures had 6.0 MB.

## One frame of the mission

We divided the time of one mission frame on 2026-12-27, at commit `fe0df18`, which has A. The load was between 0.8 and 2.4, and no other large program ran. The numbers are for each frame.

| Measured with the GPU in a virtual machine, two runs with 7 and 9 frames | Time |
|---|---|
| Complete frame | 3.60 s and 3.65 s |
| Creation of 53 new buffers | 2.20 s and 2.25 s |
| Recording of the compute calls | 0.40 s and 0.39 s |
| Calls that submit the commands | 0.27 s and 0.31 s |
| Emulator without the renderer | 0.23 s and 0.22 s |
| Waits for the GPU | 0.17 s and 0.13 s |
| All other parts | 0.33 s and 0.34 s |

- **The spread is large.** Two runs with an earlier version of the instrument needed 3.4 s and 5.0 s.
- **A test without the emulator shows the cause.** Two new buffers together need 19 ms to 47 ms. A submission without work needs 0.24 ms, with its wait.
- **A part of the creation can be a hidden wait for the GPU.** In a run that waits after each submission, the creation needs 1.49 s.
- **Passes, copies and triangles are not the limit on this GPU.** Runs without copies, without triangles or with one pass for each group needed 3.5 s to 3.8 s.

| Measured with the software driver, 19 frames | Time |
|---|---|
| Complete frame, three runs | 1.16 s to 1.19 s |
| Drawing of the triangles: the difference to a run without them | 0.73 s |
| Copies of the old colors: the difference to a run without them | 0.02 s |
| Compute work, from a run that waits after each submission | 0.12 s |
| Emulator without the renderer | 0.17 s |
| Creation of the new buffers | less than 0.001 s |

| Counts | Each frame |
|---|---|
| Draws, and those that read the old colors | 8,488 and 7,614 |
| Groups of waiting draws | 2.6 |
| Render passes, almost all with a copy of the old colors | 2,236 |
| Copied pixels | 9.6 million |
| Submissions | 37 |
| Waits for the GPU | 8 |

Each group ends because the game changes the address of the color buffer. The depth buffer stays the same.

These are the three proposals from the study. The gains are calculated, except for the last one. The emulator now has the first one, with the [measured gain](#kept-buffers) below.

| Proposal | Largest gain for each frame | Limit |
|---|---|---|
| Keep the buffers and use them again | 1.5 s to 2.2 s with the GPU in the virtual machine. Less than 0.01 s with the software driver | The renderer must not write into a buffer that the GPU still uses |
| Keep the depth buffer on the GPU while its address stays the same | Less than 0.1 s | The CPU and other targets can use the same memory |
| Sort the draws into fewer passes | 0.25 s with the software driver, measured with incorrect pixels. No visible gain with the GPU | The sequence of the draws must stay correct |

**We did not measure** a GPU without a virtual machine, so the slow creation of buffers can be a problem of this virtual machine only. We also did not measure other scenes or the cost of the instrument. SDL has no timestamps for the GPU, so we do not know the time of the shaders. The cause of the time in the compute calls is also not known.

## Kept buffers

The renderer now [keeps its buffers](design.md#kept-buffers). We measured the gain on 2026-12-27, against commit `fe0df18` and with the same frames. Each value is the time for one frame, from two alternate runs:

| Scene and driver | New buffers each time | Kept buffers |
|---|---|---|
| Mission, 6 frames, GPU in a virtual machine | 4.17 s and 3.88 s | 0.45 s and 0.48 s |
| Title, GPU in a virtual machine | 630 ms and 887 ms | 32 ms and 28 ms |
| Mission, 19 frames, software driver | 1.15 s and 1.15 s | 1.14 s and 1.13 s |
| Title, 180 frames, software driver | 43 ms and 47 ms | 41 ms and 42 ms |

- **The title had 65 frames in each run with the GPU**, but the last run with new buffers had only 48.
- **The load was between 1.3 and 3.0.** It was 4.8 at the start of the first mission run with new buffers.
- **The gain is larger than the calculated one.** Possibly the first use of a new buffer also has a cost (`guess`).
- **SDL seldom makes memory in secret.** In 67 frames of the mission on the GPU, approximately 5 of 1,267 uploads were slow. They needed approximately 0.7 s together. The title had none in 395 frames. After the textures also got a kept buffer, almost no upload was slow.
- **The pixels are equal with the software driver**: 268 pictures of the menu of 6.61, 1,064 of the menu of 1.50, 301 of the title and 61 of the mission. With the GPU, 34 pictures of the title and 7 of the mission are equal. The version with new buffers made no more of them in 52 s.
- **We did not measure a GPU without a virtual machine.** The gain can be much smaller there.

## One frame now

Full speed needs 16.7 ms for each frame. We measured the complete frame on 2026-12-27, with two runs for each value. The program was commit `8b31da4`, which has the short loops for the two CPUs, with the kept buffers and the two changes of the renderer below:

| Time for one frame | GPU in a virtual machine | Software driver |
|---|---|---|
| Title | 14.1 ms and 13.9 ms | 25.2 ms and 25.5 ms |
| Mission | 311 ms and 307 ms | 1,020 ms and 1,025 ms |

- **These are not the newest times.** With [kept targets](#kept-targets), the frames are shorter.
- **The title is faster than full speed with the GPU.** This is without a window, without sound output and without pictures. It is one scene with 300 frames, so other scenes can be slower.
- **The mission needs approximately 18 times the time of full speed with the GPU**, and approximately 61 times with the software driver.

**The two changes of the renderer.** We measured them before the short loops, against commit `9617668` and with the same frames. This commit is from a trial outside `main`. It has the kept buffers and the FPU on the fast path:

| Time for one frame | Commit `9617668` | Compute data without single bytes | Also one upload buffer for all textures |
|---|---|---|---|
| Mission, GPU in a virtual machine | 462 ms to 479 ms | 408 ms and 413 ms | 344 ms and 344 ms |
| Mission, software driver | 1,085 ms to 1,144 ms | 1,028 ms to 1,213 ms | 1,027 ms to 1,058 ms |
| Title, GPU in a virtual machine | 26.8 ms to 27.0 ms | 27.1 ms and 29.2 ms | 26.6 ms and 26.6 ms |
| Title, software driver | 40.0 ms to 40.4 ms | 40.0 ms and 40.3 ms | 39.7 ms and 39.9 ms |

- **Two of nine runs in the second column were slow** with the software driver, with 1,211 ms and 1,213 ms. The others needed a maximum of 1,120 ms. We do not know the cause.
- **The time for new images of the textures also went away**, but the renderer still makes them. Possibly it was a cost of the new buffers (`guess`).

**The parts of one frame before the short loops.** They are from commit `9617668` with the two changes, as a mean of two runs. The instrument makes a frame up to 6 % longer. The emulator needs less time now. The [next section](#images-that-nobody-reads) has later parts for the GPU.

| Part | Mission, GPU | Mission, software driver | Title, GPU | Title, software driver |
|---|---|---|---|---|
| Emulator without the renderer | 162 ms | 148 ms | 22 ms | 25 ms |
| Of it, the Media Engine, its VME and the loop | 45 ms | 38 ms | 15 ms | 17 ms |
| Waits for the GPU | 126 ms | 825 ms | 2.7 ms | 13 ms |
| Preparation and recording of the draws | 64 ms | 96 ms | 0.9 ms | 1.4 ms |
| All other parts of the renderer | 12 ms | 22 ms | 2.0 ms | 2.4 ms |

- **The emulator had the largest part of the title**, and the Media Engine had most of it. The short loops made this part shorter.
- **The mission with the GPU had two large limits**: the emulator and the waits for the GPU. The main CPU needed approximately 103 ms of the emulator time.
- **The drawing limited the mission with the software driver.**

## Images that nobody reads

We examined the mission on the GPU again on 2026-12-27, at commit `862a83a`. A frame is 1/60 s of the PSP. These are two runs, and the instrument makes a frame approximately 5 % longer:

| Part of one frame | Mission | Title |
|---|---|---|
| Complete frame, with the instrument | 329 ms and 322 ms | 14.5 ms and 14.8 ms |
| Main CPU | 97 ms and 92 ms | 2.7 ms and 2.7 ms |
| Media Engine and VME | 20 ms and 19 ms | 5.0 ms and 5.1 ms |
| All other parts of the emulator without the renderer | 12 ms and 13 ms | 1.4 ms and 1.5 ms |
| Wait for the colors | 94 ms and 94 ms | 2.1 ms and 2.1 ms |
| Wait for the positions of the triangles | 31 ms and 31 ms | 0.3 ms and 0.3 ms |
| Wait for the depths | 0.9 ms and 1.0 ms | 0.3 ms and 0.3 ms |
| Work of the renderer on the CPU | 74 ms and 72 ms | 2.7 ms and 2.8 ms |

**The game read the result of no wait.** In 39 frames, all 105 groups of draws had the same end:

- **Colors and depths.** The game continues with its second color buffer. The renderer had only one color buffer on the GPU, so it wrote the old one to the memory. It now [keeps both](#kept-targets). No CPU, DMA channel or copy of the GE read it. With a displayed picture, the picture is the only reader, one time for each frame.
- **Positions.** The renderer needs them itself, to [divide the draws into passes](design.md#positions-from-the-gpu).

**The GPU got its work late.** The renderer submitted the draws only when it needed the pixels, and then it waited. Before that, the emulator worked for 26 ms to 127 ms, and the GPU had nothing to do.

**The mission draws 2.67 images for each displayed frame.** These are 160 images in one second, and the title draws exactly one for each frame. The mission changes its two buffers without a wait for the display. The probable cause is that a list [takes no time](hardware/graphics-engine.md#emulation) in the emulator, so the game never waits for the GE (`guess`). On a console, the memory can also be slower.

**This measurement on a console is missing:** the time from the start of a list to its end, for different numbers of vertices, pixels and textures. The number of images that the same scene draws in one second is also necessary. Without them, we do not give the lists a time.

## Kept targets

The renderer now [keeps several color buffers and depth buffers](design.md#kept-targets) on the GPU. We measured the gain on 2026-12-27 with commit `aa5ca77`, against `9fa6c78` and with the same frames. Each value is the time for one frame, from two alternate runs with the GPU in a virtual machine (Venus, Mesa 25.0.7):

| Scene | One target of each kind | Kept targets | Change of the mean |
|---|---|---|---|
| Mission | 297 ms and 304 ms | 183 ms and 186 ms | -39 % |
| Title | 13.6 ms and 13.4 ms | 9.4 ms and 9.6 ms | -30 % |
| Menu of 1.50 | 6.8 ms and 6.8 ms | 3.6 ms and 3.6 ms | -48 % |
| Menu of 6.61 | 7.8 ms and 7.7 ms | 4.7 ms and 4.7 ms | -40 % |

- **The only wait that stays is the one for the positions.** It needs 31 ms in a frame of the mission, and 0.3 ms to 0.6 ms in the other scenes. We counted this with the instrument, before the change was on `9fa6c78`.
- **No target moved between the memory and the GPU in these frames.** Before, the mission had 5.3 write-backs in each frame.
- **These runs have no pictures.** A picture reads the color buffer, so it causes a wait.
- **The mission still needs approximately 11 times the time of full speed.**
- **The load was between 1.3 and 6.0 at the start of a run.** It was highest at the first run of each scene without kept targets, because it was still high from earlier programs.
- We did not measure a GPU without a virtual machine.

## Early submission

The renderer gives the waiting draws to the GPU when a different part needs the pixels, or when the buffers change. In a trial, it also did this at the end of a display list, so the GPU could start earlier. **This trial is not in the emulator**, because it gives no gain with [kept targets](#kept-targets).

We measured it on 2026-12-27 and 2026-12-28, on top of commit `aa5ca77`. Each value is the time for one frame without pictures, from two alternate runs with the GPU in a virtual machine:

| Scene | Without the trial | With the trial |
|---|---|---|
| Mission | 186.0 ms and 184.3 ms | 185.5 ms and 184.5 ms |
| Title | 9.44 ms and 9.46 ms | 9.63 ms and 9.52 ms |
| Menu of 1.50 | 3.62 ms and 3.59 ms | 3.62 ms and 3.64 ms |
| Menu of 6.61 | 4.65 ms and 4.67 ms | 4.74 ms and 4.80 ms |

- **The trial made the wait for the colors shorter, but kept targets removed this wait.** Before them, the trial alone made a frame of the mission 33 % shorter (one run). The wait for the positions did not change: 32.3 ms without the trial and 32.0 ms with it.
- **It helps if a part reads each picture from the memory.** We measured complete runs that save each picture in a file. The title was 11 % faster and the mission 7 % faster. A window that reads the pictures can have a similar gain, but we did not measure it.
- **This gain needs a read of the picture.** If the window shows the image of the GPU directly, there is no read, so we expect no gain. We did not measure this.
- **Many short lists can become slower.** The trial collected 8 draws or more before a submission. In an invented image, 64 lists of 8 draws needed 23.0 ms and not 20.9 ms (one run). This was the worst case.
- **The pixels were equal** in all pictures of the four scenes with the software driver, and of the mission and the title with the GPU.

## With a window

All other times on this page are from runs without a window. A window also reads each picture from the GPU and shows it. We measured this cost on 2026-12-27 at commit `862a83a`, with timers in a trial program. Each value without the speed limit has two runs. A run of the menu has 900 frames with the GPU and 300 with the software driver, and a run of the title has 300.

| Time for one frame, without the speed limit | No window | Window |
|---|---|---|
| Menu of 1.50, GPU in a virtual machine | 6.9 ms and 7.4 ms | 12.7 ms and 11.3 ms |
| Menu of 1.50, software driver | 29.7 ms and 29.4 ms | 34.6 ms and 34.4 ms |
| Title, GPU in a virtual machine | 14.6 ms and 14.3 ms | 18.3 ms and 18.2 ms |

**The menu is at full speed in the window with the GPU, but the title is not.** With the speed limit, the menu needs 16.68 ms (one run with 600 frames, and no late frame). The title needs 19.6 ms to 20.7 ms.

These are the parts of one frame of the title in the window, with the GPU and without the speed limit:

| Part | Time |
|---|---|
| Emulator with its draws | 10.9 ms |
| Read of the picture | 5.4 ms |
| New texture and copy | 0.7 ms |
| Presentation | 1.3 ms |
| Events and sound | less than 0.1 ms |

- **The read of the picture has the largest cost.** It waits for the GPU and copies the pixels to the memory of the PSP. Without a window, nobody reads this picture. A part of the wait then goes into the draws, so the difference is smaller than the read.
- **The program does not wait for the display or for the sound.** Only `pace.rs` limits the speed.

**Sound.** SDL keeps 7 words when it converts the rate, but the program saw only 0 words as an empty queue. Thus it did not add the [silence](design.md#interfaces) again after a gap. In these runs of the title with 300 frames, a queue with less than 1 ms is empty:

| Program | Empty queue |
|---|---|
| Before the correction | 215 and 196 times |
| With the correction | 18 and 20 times |

The remaining gaps come from the low speed.

**Lost time.** After a slow frame, `pace.rs` now makes the next frames shorter. We measured this with our [program with two tones](guest-programs.md#invented-tones), which was at full speed. In a run of 1,200 frames, the trial program made each 60th frame 30 ms longer. Each value has one run, and the two have the correction of the sound:

| Speed limit | Time for one frame | Empty queue |
|---|---|---|
| The lost time does not come back | 17.00 ms | 7 times |
| Up to 50 ms come back | 16.68 ms | 1 time |

The trial program lost all time if a frame was more than 50 ms late. The present code gives the last 50 ms back also then, and we did not measure this difference. For the title alone, there was no clear gain.

These are the conditions and limits:

- **The window was in a nested display** (Xephyr), and not on a usual desktop. It has no access to the GPU, so SDL used OpenGL with the software driver for the window. A real display can have a different time for the presentation.
- **The renderer used the GPU only with `MESA_VK_WSI_DEBUG=sw`** in this display. Without it, SDL finds no GPU there. The setting changes only how Vulkan shows a picture in a window, and the renderer does not do this.
- **The menu made no sound.** The sound of the other programs was silence on the real sound device. We counted the empty queue, and we did not listen.
- **The runs of the title differ by up to 1 ms** with the same settings.
- **The window now [keeps its texture](design.md#interfaces).** The times are from before this change, and we did not measure it. Its gain is less than 0.7 ms.

## With a window of the GPU

The GPU draws the [window](design.md#window), and with `--sdl-window` the renderer of SDL draws it. We measured the two on 2026-12-27 with one trial program and the GPU in a virtual machine. Each value has two runs with 300 frames.

| Median time for one frame, without the speed limit | Renderer of SDL | GPU |
|---|---|---|
| Menu of 1.50, no display | 7.5 ms and 7.5 ms | 7.4 ms and 7.3 ms |
| Title, no display | 15.4 ms and 15.5 ms | 14.8 ms and 14.7 ms |
| Menu of 1.50, Xephyr | 10.4 ms and 10.3 ms | **13.5 ms and 13.5 ms** |
| Title, Xephyr | 17.4 ms and 17.6 ms | 16.7 ms and 16.6 ms |

- **"No display" is the offscreen driver of SDL.** The program does all its work for a window, but no screen shows it. The renderer of SDL had one frame of 63 ms to 359 ms in each of these runs, so the table has the median and not the mean.
- **With the speed limit and no display**, the title needs 16.68 ms with the GPU, which is full speed. Approximately half of the frames are late, and the next ones are shorter.
- **The menu is slower in Xephyr.** The upload and the presentation need 0.7 ms with the GPU, and 1.8 ms with the renderer of SDL. But then the read of the events needs 4.9 ms, not 0.04 ms. With the speed limit, 106 and 112 of the 300 frames were late.
- **The cause is a copy of each picture to Xephyr.** See [The late frames in Xephyr](#the-late-frames-in-xephyr).

**We did not measure a real display.** The driver usually does not make this copy there. The measurement below can show other causes.

### Your display

The GPU is the default [by a decision](design.md#window), because no person measured a real display. If the renderer of SDL is better on your display, start the emulator with [`--sdl-window`](playing.md#if-the-picture-is-not-smooth).

This command compares the two types of window on your display. Do the [first setup](playing.md#6-do-the-first-setup) of the console before it, and replace the name of its folder:

```bash
cargo run --profile fast -p psp -- --measure-windows firmware/consoles/psp-150
```

1. Close the other programs that use the GPU or much time of the CPU.
2. Start the command in the folder of this repo. The firmware starts without a window. This part has 2,400 frames, and it needed 35 seconds in our virtual machine.
3. A window shows the menu for 21 seconds, and the GPU draws it. Do not click or press a key.
4. A second window does the same with the renderer of SDL.
5. The program shows a table like this one. The numbers here are invented:

```text
window            median      mean  with wait         late
SDL renderer     7.50 ms   7.60 ms   16.68 ms    0 of 1200
SDL_GPU          7.40 ms   7.40 ms   16.68 ms    0 of 1200
```

| Column | Meaning |
|---|---|
| `median` and `mean` | The time for one frame, without the wait of the speed limit |
| `with wait` | The mean with this wait. Full speed is 16.68 ms |
| `late` | The frames that had no time to wait. After a slow frame, the next ones can also be late, until the lost time is back |

The program reads the files of the console, but it does not write them. Only the empty file `lock` can be new in the folder. It prevents a second program with the same console. If you close a window, there is no table.

We tried the command two times in Xephyr on 2026-12-27, with a console of 1.50 and the GPU in a virtual machine. All files of the console stayed equal. These are the results:

| Window | Median | Mean | Late frames of 1,200 |
|---|---|---|---|
| Renderer of SDL | 11.3 ms and 11.5 ms | 11.5 ms and 11.7 ms | 6 and 1 |
| GPU | 13.3 ms and 13.9 ms | 14.7 ms and 15.2 ms | 492 and 593 |

### The late frames in Xephyr

**The driver of the GPU copies each picture through the connection to the X server, and our program waits for this connection.** We measured this on 2026-12-28 with a trial program from `7cc7ac6`, the menu of 1.50 and the GPU in a virtual machine. A small library recorded the calls on the connection. Each run has 1,200 frames with the usual speed.

1. The program gives the picture to the GPU, and `pace.rs` waits. These parts operate as we expect.
2. The thread "WSI swapchain queue" of the driver sends the picture with `xcb_put_image`. These are 2.18 MB for each frame, which is the size of the window. The copy needs 6 ms to 7 ms for each megabyte.
3. After its wait, the program reads the events of SDL. This needs the same connection, so it waits until the copy is complete. This occurs in approximately 40 % of the frames, and the median of this wait is 13 ms.
4. The next frame starts too late, so it has no time to wait. `pace.rs` gets the lost time back, and the mean stays 16.68 ms.

Almost each late frame comes immediately after such a read: 421 of 427, 445 of 448 and 426 of 426 in three runs. Usually, a late frame is alone, and the next one comes 2 or 3 frames later.

| Trial | Late frames of 1,200 | Data for each frame |
|---|---|---|
| Usual window, three runs | 427, 448 and 426 | 2.18 MB |
| Window with scale 1 | 0 | 0.55 MB |
| Window with scale 3 | 1,200, with 33.6 ms for each frame | 4.91 MB |
| The same draw without a presentation | 0 | 0 |
| No X server (offscreen driver) | 0 | 0 |
| Mode "immediate" | 503 | 2.18 MB |
| Mode that waits for the display | 560 | 2.18 MB |
| 1 or 3 frames in flight, and not 2 | 460 and 384 | 2.18 MB |
| Read of the events before the wait of `pace.rs`, two runs | 96 and 79 | 2.18 MB |
| Renderer of SDL | 1 | 0 |
| Renderer of SDL with scale 3 | 6 | 0 |

- **Our code does not wait at a wrong place.** The wait for an image of the window needs 0.02 ms, and the submit needs 0.5 ms. `pace.rs` counts no time twice.
- **The driver makes this copy only in its software way without shared memory.** We select the software way with `MESA_VK_WSI_DEBUG=sw`, because Xephyr has no DRI3. In the usual way, the driver sends only a reference to the image (`documented` in [`wsi_common_x11.c`](https://sources.debian.org/src/mesa/25.0.7-2+deb13u1/src/vulkan/wsi/wsi_common_x11.c/) of Mesa 25.0.7, functions `x11_present_to_x11` and `x11_present_to_x11_sw`). Thus this cause does not occur on a usual display with DRI3 (`inferred`).
- **It can occur with the software driver of Vulkan.** In Xephyr, this driver also sent 2.18 MB for each frame. But there, one frame of the menu needs 33 ms for other reasons.
- **An earlier read of the events is not in the emulator.** It has less late frames in Xephyr, but it reads the buttons approximately 9 ms earlier, so the console gets older values. It has no known gain on a display without the copy.
- We did not measure Wayland, a real display or a display with DRI3.

## The picture without the memory

The renderer can give a picture to the [screen image](design.md#screen-image) and not to the memory. We measured this on 2026-12-27 with the GPU in a virtual machine, without a window and without the speed limit. Each value is the mean of 300 frames, and there are two runs. A [window of the GPU](design.md#window) uses this way.

| Time for one frame | Menu of 1.50 | Title |
|---|---|---|
| The picture comes from the memory | 6.5 ms and 6.0 ms | 11.9 ms and 11.9 ms |
| `show_picture` | 3.6 ms and 3.3 ms | 9.2 ms and 9.3 ms |
| No picture | 3.3 ms and 3.3 ms | 9.3 ms and 9.4 ms |

- **All 300 pictures of each run used the short way.** Its copy needs 0.03 ms, and the read of the picture needs 2.0 ms to 2.3 ms. The remaining gain is probably in the draws, which then need no new upload (`inferred` from the counts of the uploads in the tests).
- **The slow path of the memory is not a problem in these scenes.** Without a read of the picture, the graphics memory [stays closed](design.md#closed-graphics-memory), so each access of the CPU to it is slow. The menu has 155 of these accesses in each frame, and the title has 5,415. All of them are writes. The number is the same if the picture comes from the memory, because one closed area is sufficient for the slow path.
- **These writes need 0.005 ms and 0.16 ms in each frame.** One more run with a clock in the slow functions gave this. It does not include the longer way of the CPU to these functions, which we did not measure alone.
- **The window of the GPU needs less time for a usual frame.** We compared the program before and after the change with [`--measure-windows`](#your-display) in Xephyr on 2026-12-28. The two versions had two runs each, with the menu of 1.50 and 1,200 frames for each window.

| Window | Median | Mean | Late frames of 1,200 |
|---|---|---|---|
| GPU, picture from the memory | 10.3 ms and 11.6 ms | 13.3 ms and 14.0 ms | 386 and 441 |
| GPU, with the screen image | 7.0 ms and 6.7 ms | 11.3 ms and 11.1 ms | 444 and 428 |
| Renderer of SDL, before | 10.3 ms and 10.5 ms | 10.4 ms and 10.7 ms | 2 and 10 |
| Renderer of SDL, after | 10.6 ms and 10.2 ms | 10.8 ms and 10.3 ms | 3 and 0 |

- **The late frames in Xephyr stay.** The mean is thus still longer than with the renderer of SDL. The cause is the [copy of each picture to Xephyr](#the-late-frames-in-xephyr), and the screen image does not change this copy.
- **The pixels are equal.** A trial program drew the contents of the window into an image and compared this with the memory, for 210 frames of the menu and 210 frames of the title. It used the GPU in the virtual machine. 209 and 208 of the pictures came from the screen image, and no byte was different.
- **We did not measure a mission.** A program that writes many pixels with the CPU can have much more of these accesses.

## Where the time goes

This section and the next ones use commit `6d18eaf`, with the slower clock.

| Measured with a software driver | Title, 300 frames | Mission, 60 frames |
|---|---|---|
| Time on the console | 4.99 s | 0.99 s |
| Time of the run | 11.5 s | 43.4 s |
| Speed | 44 % | 2.3 % |
| CPU time of all threads | 20.1 s | 80.4 s |
| CPU time of the emulator thread | 7.2 s | 14.6 s |
| Draws in each frame | 11 | 6,060 |

These are the parts of the emulator thread. The numbers are times of the run, so they contain the waits.

| Measured with a software driver | Title | Mission |
|---|---|---|
| Main CPU, [fast path](design.md#decoded-code) | 0.70 s | 2.19 s |
| Main CPU, single steps | 0.64 s | 3.08 s |
| Media Engine CPU | 2.79 s | 1.21 s |
| VME | 0.86 s | 0.30 s |
| Devices, events, loop and idle ticks | 1.46 s | 0.39 s |
| Lists, vertices, textures and preparation of the draws | 0.03 s | 1.27 s |
| Recording of the GPU commands | 0.27 s | 5.77 s |
| Change of the target: write the old buffer back, read the new one | 4.59 s | 3.26 s |
| Wait for the [positions](design.md#positions-from-the-gpu) of triangles | 0.12 s | 25.95 s |

In the mission, one thread of the driver alone needs 24.0 s of CPU time (measured with a software driver). Of this, 16.8 s are time of the system. We do not know the cause.

## Single steps of the main CPU

At `6d18eaf`, the fast path did only instructions of the CPU that use registers and memory. Now it also does [most of D](#possible-changes). `Machine::step` or `Cpu::step` does all others. These are the 216 million steps of the main CPU in the mission:

| Reason, measured with a software driver | Steps | Part of all steps | Part of the single steps |
|---|---|---|---|
| None: the fast path does it | 142.7 million | 65.9 % | |
| Load or store of the FPU | 19.7 million | 9.1 % | 26.6 % |
| Calculation or branch of the FPU | 15.9 million | 7.3 % | 21.5 % |
| Load or store of the VFPU | 7.7 million | 3.5 % | 10.4 % |
| Calculation or branch of the VFPU | 4.4 million | 2.0 % | 6.0 % |
| The Media Engine works, so the two CPUs go tick by tick | 21.6 million | 10.0 % | 29.3 % |
| Skipped slot of a likely branch | 1.5 million | 0.7 % | 2.1 % |
| All others: devices, interrupts, COP0, cache, `ext`, `ins` and unaligned access | 3.0 million | 1.4 % | 4.1 % |

- The FPU and the VFPU are 22 % of all steps, and 65 % of the single steps.
- They also divide the fast path. It does a mean of only 2.8 instructions before it must stop.
- A step on the fast path needs a mean of 15 ns, and a single step 42 ns (calculated from the two tables). The start of the fast path is thus possibly a large part of its time (`guess`).
- At the title, the main CPU is halted in 95 % of the steps in which the Media Engine works (measured with a software driver). There, the FPU and the VFPU are only 2 % of the steps of the main CPU.

## Waits for the positions

At `6d18eaf`, the renderer collected a maximum of 256 [waiting draws](design.md#waiting-draws). Now this limit is 16,384. If 8 shapes or more need the [old colors](design.md#old-colors), it waits for their positions. In the mission, each group of waiting draws needed one wait.

| Mission, measured with a software driver | Number |
|---|---|
| Waits in each frame | 25 |
| Time of each wait | 18 ms |
| Draws in each group, so between two waits | 246 |
| Draws of them that need the old colors | 210 |
| Triangles that one wait reads, after the clipping | 1,981 |
| Groups that ended because 256 draws waited | 1,372 of 1,479 |
| Groups that ended because a draw had a different target | 107 of 1,479 |

**Which state makes the old colors necessary.** It is only blending. No draw had a stencil test, a write mask or a logic operation, and no drawing area was wider than the stride.

| Blending, measured with a software driver | Draws in 60 frames |
|---|---|
| Source alpha and its inverse | 298,616 |
| The full old color, plus or minus the new color with its alpha | 11,787 |
| None | 53,237 |

**Most of these draws are opaque.** For 80 % of the draws that need the positions, and for 84 % of their triangles, each vertex and each texel has an alpha of 255 (measured with a software driver). The usual case is a palette in format 5650. With this alpha, the [formula of the blending](hardware/graphics-engine.md#blending) gives exactly the new color. We calculated all 65,536 pairs of a new and an old color.

### One copy for adjacent draws

**The calculation was only a small part of the wait.** The renderer copied the positions of each draw with a separate command. A frame of the mission had 7,789 of these copies in 2.7 waits. The draws are almost all adjacent in the buffer, so the renderer now [joins them](design.md#positions-from-the-gpu), and 34 copies are sufficient.

We measured this on 2026-12-28 with the programs before and after the change, in alternate rounds. Each value is the mean of all rounds:

| Time for one frame | Before | After | Wait before | Wait after | Rounds |
|---|---|---|---|---|---|
| Mission, GPU in a virtual machine | 187 ms | 168 ms | 32.5 ms | 5.9 ms | 4 |
| Title, GPU in a virtual machine | 10.4 ms | 10.0 ms | 0.67 ms | 0.64 ms | 4 |
| Menu of 6.61, GPU in a virtual machine | 5.1 ms | 4.8 ms | 0.92 ms | 0.79 ms | 4 |
| Menu of 1.50, GPU in a virtual machine | 3.9 ms | 3.9 ms | 0.82 ms | 0.74 ms | 3 |
| Mission, software driver | 995 ms | 961 ms | 734 ms | 713 ms | 2 |

- **Only the mission has a clear gain**, of 14 ms to 23 ms in each round. In the other scenes, the difference is not larger than the changes between the rounds.
- **The wait has all waits for a download.** With the software driver, it also has the drawing before it.
- **The pixels are equal.** We compared each picture of all five scenes: 45, 300, 260, 1,090 and 25 pictures.
- **The full frame gains less than the wait**, 19 ms and not 27 ms. We do not know the cause.
- We did not measure a GPU without a virtual machine.

## The two CPUs at work

These numbers are from the mission on 2026-12-27: 60 frames at commit `407d309`, without the work of the renderer.

- **The two CPUs work in 27.5 million ticks.** This is 12 % of all ticks. They have 41.2 million instructions of the main CPU and 20.6 million of the Media Engine.
- **Only 1.5 % of these ticks have an event**, for example an access to a device, an interrupt or a `halt`. In 84 % of them, the Media Engine uses one of its private devices.

These ticks needed 3.53 s. This is the mean of three runs, and the instrument made the runs 5 % slower.

| Part of the tick | Main CPU | Media Engine | The two CPUs |
|---|---|---|---|
| Fetch the instruction | 0.17 s | 0.17 s | |
| Execute it | 0.97 s | 0.46 s | |
| Examine the interrupt and count | 0.19 s | 0.18 s | |
| Clock, state and interrupt lines | 0.33 s | 0.60 s | |
| Private devices and VME | | 0.25 s | |
| Shared devices, time of the bus and end of the tick | | | 0.23 s |

**The shared RAM.** In one period with the two CPUs at work, no CPU used a word of the main RAM that the other one changed, and no CPU changed a word that the other one used. The count contains the DMA of the VME, but not the other DMA channels, the graphics engine and KIRK. This result is from one scene of one game. It is no proof that one CPU can run ahead of the other one, so the emulator does not do this.

**The loop for these ticks.** The emulator now does them [in step](design.md#two-cpus-in-step), with the same sequence as single steps. These are times of the CPU part, as the means of 4 to 10 runs. They contain the load of the state.

| Scene | Before | With the loop |
|---|---|---|
| Mission, 60 frames | 8.49 s | 7.29 s |
| Title, 60 frames | 1.06 s | 1.04 s |
| Start animation of 2.50, 199 frames | 2.58 s | 2.60 s |
| Menu of 2.50, 200 frames | 1.05 s | 1.05 s |

The mission needs 20 ms less for each frame. The loop alone gives approximately a third of this, and the decoded code gives the other part. In a complete run with the software driver, the mission is only 3 % faster, because the graphics need most of the time.

## The fast path of the main CPU

These numbers are from the mission on 2026-12-27: 60 frames, without the work of the renderer. The main CPU needed approximately 97 ms for each frame, and this was the largest part of the CPU part. An instrument measured the parts at commit `862a83a`:

| Part of the main CPU | Time for each frame |
|---|---|
| Execute on the fast path (11 ms of it are the FPU) | 48 ms |
| Find the decoded instruction | 17 ms |
| VFPU, as single steps | 13 ms |
| Loop of the fast path | 9 ms |
| Accesses to devices | 5.3 ms |
| Fetch of the single steps, start and end of the runs, and others | 3.5 ms |

Each frame had 5.2 million instructions on the fast path and 244,000 single steps. Of these single steps, 125,000 were for the VFPU, 43,000 for skipped slots, 24,000 for `ins` and `ext`, and 12,000 for `lwr`.

**The changes.** These are times of the CPU part at commit `0962421` and after each change, as the means of 6 alternate runs. They contain the load of the state. The runs of one version differ by up to 4 %, so the small gains are not exact.

| Mission, 60 frames | Time | Gain for each frame |
|---|---|---|
| Before | 7.38 s | |
| `lwl` and its relatives, operations with bits, and skipped slots | 7.19 s | 3.1 ms |
| Calculations of the VFPU | 7.07 s | 2.0 ms |
| [One page of code](design.md#the-page-of-a-run) at a time | 6.83 s | 4.0 ms |
| The address calculation in the loop of the fast path | 6.72 s | 1.9 ms |
| One rounding for each result of the FPU | 6.48 s | 3.9 ms |

The total is 14.9 ms for each frame, or 12 % of the CPU part. No other scene became slower, as the means of 4 runs:

| Scene | Before | After |
|---|---|---|
| Title, 60 frames | 1.04 s | 1.00 s |
| Start animation of 2.50, 199 frames | 2.68 s | 2.28 s |
| Menu of 2.50, 200 frames | 1.07 s | 1.04 s |

- **The pictures, the saved states and the messages stayed equal** in complete runs of these four scenes with the software driver.
- **The position of the code has a large effect.** With the loads and stores in their own function, the mission needed 8.05 s and not 7.21 s. Measure each change of `cpu/fast.rs` in the mission.
- **A shorter path for operands without a prefix gave no visible gain.** We tried it for the scalar product, and the emulator does not have it.

## The two CPUs stay open

On 2026-12-29, we measured the loop that keeps the [two CPUs open](design.md#two-cpus-in-step) during many ticks. Before this change, each tick examined the interrupts, the mode, the timer and the page of code of each CPU again. The base is `e904374`.

These are times for each frame of the mission, on the GPU of a virtual machine with the profile `fast`. A clock in the program measured approximately 39 frames, after the first 5 frames. "Without the lists" is the frame without the work for the graphics lists. Each number is the mean of two alternate runs. The position of the code can change the times, so we built each program with three positions:

| Position of the code | Frame before | Frame after | Without the lists, before | Without the lists, after |
|---|---|---|---|---|
| Usual | 184.8 ms | 176.8 ms | 110.7 ms | 101.4 ms |
| Blocks at 32 bytes | 186.3 ms | 176.5 ms | 111.1 ms | 100.1 ms |
| Blocks at 64 bytes | 183.2 ms | 173.9 ms | 108.0 ms | 99.1 ms |

- **The gain is 8 ms to 10 ms for each frame**, or approximately 5 %. The new program was faster in each of the six pairs, by 6.5 ms to 13.2 ms.
- **The inline functions are necessary.** Without `#[inline(always)]`, the compiler made a call for each instruction. The part without the lists was then 1 ms to 9 ms slower than before in each of the six pairs.
- **The other scenes stay the same.** These are the means of 4 alternate runs, for each frame:

  | Scene | Before | After |
  |---|---|---|
  | Title, 180 frames | 11.66 ms | 11.67 ms |
  | Menu of 6.61, 247 frames | 5.89 ms | 5.68 ms |
  | Menu of 1.50, 400 frames | 4.53 ms | 4.51 ms |

- **The pictures and the saved states are equal**: 46 pictures of the mission, 201 of the title, 268 of the menu of 6.61 and 1,064 of the menu of 1.50. We compared one saved state at the end of each scene.

## Five changes without a gain

On 2026-12-27 and 2026-12-28, we tried five small changes in other parts of the emulator. None of them gave a reliable gain of 1 ms for each frame, so the emulator has none of them.

These are times of 60 frames of the mission without the work of the renderer, as the means of alternate runs. They contain the load of the state. Compare only the times in one row, because the computer was slower on the second day. A gain of 1 ms for each frame is 0.06 s.

| Change | Without it | First form | Second form | Runs |
|---|---|---|---|---|
| The VME gets each address from the last one, without a division | 6.474 s | | 6.450 s | 9 |
| The same change, in an earlier measurement | 6.484 s | 6.488 s | | 5 |
| The clock of a CPU divides only after a change of the speed | 6.474 s | 6.401 s | | 9 |
| The same change on `f0f442e` | 6.774 s | 6.823 s | | 9 |
| The loop of the two CPUs examines interrupts, mode and timer only after a single step | 6.326 s | 6.540 s | 6.333 s | 7 |
| Each CPU keeps its [page of code](design.md#the-page-of-a-run) between two runs, with a counter for lost pages | 7.001 s | 7.551 s | 7.017 s | 7 |
| A draw finds the memory of all its vertices one time | 6.823 s | 7.010 s | 7.166 s | 9 |

The first three rows are on commit `0469643`. The two rows for the CPUs are on the same commit with the new clock, and the last row is on `f0f442e` with the new clock.

- **The two rows for the CPUs have a later form with a gain.** See [The two CPUs stay open](#the-two-cpus-stay-open).
- **A profile does not tell the gain of a change.** It gives the time in a part, and not the time that its removal saves. From the profile we expected 6 ms to 8 ms for each frame from the five changes together. Before you write a complete change, measure a trial that removes the part.
- **A change below approximately 0.2 s for 60 frames is not reliable here.** The position and the inlining of the code of the fast path possibly change the time by the same quantity. This cause is a `guess`. The last change is an example: it is only in the graphics engine, and it made the mission slower. A count of the instructions of the host, with a tool such as `perf`, can test this.
- **Measure a small gain again on a different base.** The gain of the clock was not there on the second base.

## The mission after the kept targets

[A later section](#the-parts-of-a-mission-frame) has the times after more changes.

One frame of the mission needs 184 ms with the GPU, and full speed is 16.7 ms. We measured this on 2026-12-28 at commit `f0f442e`, with the instrument of a study program. The values are the means of three runs of 60 frames. They do not contain the load of the state or the first frame. The runs have no window and no pictures.

| Part of a frame | Time |
|---|---|
| Main CPU alone | 50.6 ms |
| Two CPUs in step, with the VME | 33.4 ms |
| Renderer on the CPU of the host | 56.7 ms |
| Wait for the positions, 2.7 times | 33.3 ms |
| Display lists and vertices | 7.3 ms |
| Usual steps, and the Media Engine alone | 2.5 ms |

These are the parts of the renderer on the CPU of the host:

| Part of the renderer | Time |
|---|---|
| Corners, groups, pieces and shared passes | 18.8 ms |
| Record the draws, in 2,217 passes | 7.0 ms |
| Models, for 8,953 draws | 5.5 ms |
| Compute passes and their uploads | 5.4 ms |
| Other work for the waiting draws, and their release | 3.9 ms |
| Other work for each draw | 3.7 ms |
| Copy and convert the positions | 3.4 ms |
| Steps, and the search for the pipeline | 2.8 ms |
| Compare the textures with the kept ones | 2.4 ms |
| Start and end of the passes | 1.2 ms |
| Each other part | Less than 0.8 ms |

The decoding, the new images and the upload of the textures need approximately 550 ms in the first frame after a load. Then they need less than 0.3 ms for each frame.

**Two removals show the limits of a gain.** An environment variable removes the part in the same program. Thus the position of the code does not change.

| Removed part | Frame before | Frame after | Result |
|---|---|---|---|
| The wait for the positions. One run records them, and the next run uses them again | 184 ms | 156 ms | Exact: the saved states at the end are equal |
| The search for groups. All triangles of a draw are one group | 192 ms | 179 ms | The pixels are incorrect |

- **The wait is now shorter.** After this measurement, [one copy for adjacent draws](#one-copy-for-adjacent-draws) removed most of it.
- **Positions from the CPU of the host can save a maximum of approximately 28 ms.** The calculation of the positions has its own cost, which is not in this value.
- **A faster search for groups can save a maximum of approximately 13 ms.** The part then still needs 6.5 ms. [A later change](#a-faster-search-for-groups) saves approximately 10 ms of the frame.
- **The graphics alone cannot give full speed.** Without the renderer and its wait, a frame still needs approximately 94 ms.
- **The present method needs the wait.** Without the positions, a frame has 36,900 passes and needs 593 ms.
- We did not measure other scenes, a window, or a GPU without a virtual machine.

## A faster search for groups

A frame of the mission needs 179 ms with the faster search, and not 189 ms. The pictures are equal. We measured this on 2026-12-28 on commit `1fe7f14`, with the change on top of it. The builds in this section have the profile `release`.

Most draws are small. A frame of the mission has 7,734 searches for [groups](design.md#old-colors), and 88 % of them have 16 triangles or fewer. The search before this change made a new table of 1,024 tiles for each draw. Now there are two rules:

- All draws that wait together use one table. The number of a triangle continues from draw to draw, so an old entry is always before the present group. Thus nothing clears the table.
- A draw with 16 triangles or fewer does not use the table. It compares the triangles directly.

These are the times for one frame of the mission with different limits. The runs had no window and no pictures, and a load of 0.9 to 1.7. We started the programs in alternate rounds, because the same program can differ by more than 10 ms.

| Program | Four rounds | Median |
|---|---|---|
| Before the change | 192.5, 197.0, 186.5, 185.8 ms | 189.5 ms |
| One table, no direct comparison | 191.6, 185.3, 183.8, 183.7 ms | 184.5 ms |
| Limit of 8 triangles | 186.3, 186.6, 179.6, 184.5 ms | 185.4 ms |
| **Limit of 16 triangles** | 184.7, 178.8, 179.8, 178.6 ms | **179.3 ms** |
| Limit of 32 triangles | 186.2, 177.3, 178.9, 181.1 ms | 180.0 ms |

The limits 16 and 32 are equal in this measurement. We use 16, because the work of a direct comparison increases with the square of the number of triangles.

**On a newer commit, the gain is larger.** The table compares `7cc7ac6` with `e70fb0c`, which has the change. The two already copy the positions of adjacent draws together. The load was 1.2 to 3.1, and the sequence of the programs changed in each round.

| Program | Six rounds | Median |
|---|---|---|
| Before the change | 169.1, 160.9, 166.4, 202.8, 171.5, 170.5 ms | 169.8 ms |
| With the change | 153.5, 151.6, 150.3, 185.8, 153.9, 161.1 ms | 153.7 ms |

The new program was faster in each round, by 9 ms to 18 ms. We do not know why this gain is larger than the 10 ms before. We also do not know why the fourth round was slow for the two programs.

The other scenes do not change. These are the medians of four rounds, with a load of 0.9 to 2.1:

| Scene | Before | After |
|---|---|---|
| Title of the game | 9.77 ms | 9.78 ms |
| Menu of firmware 1.50 | 3.79 ms | 3.79 ms |
| Menu of firmware 6.61 | 5.00 ms | 4.93 ms |

We compared the pictures of the two programs. No pixel is different in the four scenes with the software driver, or in the mission and the title with the GPU. This shows only that the change has no effect. It does not show that the pictures are correct.

**Trials show the limits of the other gains.** Each trial replaces a part with a recording or removes it. These are from commit `71b4bcf`, where a normal frame needs 189 ms:

| Trial | Gain |
|---|---|
| Groups and passes from a recording | 21 ms |
| Points, corners, matrices and lists of the vertices from a recording | 4 ms |

- **A change of the vertex data is not worth its work.** The gain is a maximum of 4 ms.
- **The profile was misleading there.** It gives more than 12 ms for the parts of the vertex data, but their removal saves only 4 ms. We do not know the cause.
- **There is no valid result for the recording of the draws.** The trial without it was not faster than the normal program, and we do not know the cause. Do not use it as a limit.
- **One round is not sufficient.** Our first trial had one round and showed a gain of more than 50 ms, which was not there in the next rounds.

The GPU is in a virtual machine, so these values do not tell the speed without one. We did not measure a window.

## Repeated settings

A frame of the mission is approximately 5 ms faster, because a pass does not get the same pipeline or the same images again. The pictures are equal. We measured this on 2026-12-28 on commit `e70fb0c`, with the change on top of it. [The design](design.md#repeated-settings) has the rule.

The builds in this section have the profile `release`, if the text does not name a different one. A user gets the profile `fast`, and [the gain is the same there](#the-gain-with-the-profile-fast).

Each piece of a draw has six settings. We counted those that are equal to the setting before them in the same pass. The run had 270,544 pieces in 99,752 passes:

| Setting | Equal to the one before |
|---|---|
| Rules for the pixels | 97 % |
| Viewport | 63 % |
| Numbers for the texture | 60 % |
| Images | 57 % |
| Pipeline | 57 % |
| Scissor | 17 % |

**Complete runs were not sufficient to find the gain.** Without all repeated settings, six rounds gave a median gain of 5.9 ms. Six later rounds of the same trial gave 1.7 ms, with values from -9.8 ms to 15.7 ms.

Thus a study program changed between the two ways with each command for the GPU, in one run. A second run had the opposite sequence, so each command had the two ways. The control always used the same way, and its result must be zero. These are the gains for each frame, with a load of 0.9 to 3.6:

| Settings that the pass gets only if they are new | Six rounds | Median |
|---|---|---|
| None (the control) | -0.5, 0.5, -0.7, -1.4, 1.0, -0.2 ms | -0.4 ms |
| Numbers for the shaders | 2.1, 2.1, 3.1, 1.5, 2.4, 3.5 ms | 2.3 ms |
| Pipeline, images and scissor | 3.9, 4.0, 5.6, 5.2, 3.6, 5.4 ms | 4.6 ms |
| All of these | 3.9, 5.5, 7.2, 5.8, 4.9, 5.8 ms | 5.6 ms |

- **We changed only the pipeline and the images.** The scissor is different for most pieces.
- **The numbers for the shaders still go to the GPU for each draw.** Their gain is smaller. A copy between two draws uses the same place, so the rule is also more difficult.

The final code has this gain with the same method:

| Program | Six rounds | Median |
|---|---|---|
| The control | -0.1, -0.3, -0.3, 0.8, -0.6, -0.2 ms | -0.2 ms |
| **The final code** | 5.2, 6.1, 5.6, 3.6, 5.2, 4.1 ms | **5.2 ms** |

### The gain with the profile fast

We measured this on 2026-12-29 on commit `ca0e015`, with the same method and a load of 1.1 to 3.5:

| Program | Eight rounds | Median |
|---|---|---|
| The control | 0.1, 1.6, 0.0, 0.3, 0.4, 0.1, 0.2, 0.7 ms | 0.2 ms |
| **The final code** | 5.4, 5.6, 5.5, 5.2, 5.1, 3.7, 4.8, 4.4 ms | **5.2 ms** |

We did not measure the menu of 6.61 with this profile.

### Complete runs

These are complete runs of the two programs, in alternate rounds with a load of 0.7 to 3.5:

| Scene | Rounds | Median before | Median after |
|---|---|---|---|
| Mission | 6 | 154.8 ms | 152.1 ms |
| Title of the game | 4 | 10.37 ms | 10.10 ms |
| Menu of firmware 1.50 | 4 | 3.75 ms | 3.74 ms |
| Menu of firmware 6.61, first time | 4 | 5.07 ms | 5.27 ms |
| Menu of firmware 6.61, second time | 14 | 4.77 ms | 4.93 ms |

**The menu of 6.61 is slightly slower, and we do not know the cause.** In the second measurement, the difference of the medians is 0.16 ms (3 %). The median of the differences in each round is 0.08 ms (2 %). A copy of the old program, as the control, had a median of 4.79 ms.

The work of the rule is too small to cause it. We counted 267 frames of this menu, on commit `e70fb0c`:

| For each frame of the menu | Number |
|---|---|
| Passes | 16.5 |
| Pieces | 29.2 |
| Pipelines that the pass does not get again | 11.7 |
| Pairs of images that the pass does not get again | 1.0 |

- **The change saves almost nothing here.** In the mission, one of these settings costs approximately 0.8 µs. Thus 13 of them are approximately 0.01 ms, and this is a calculation.
- **The comparisons are also too small.** There are 58 for each frame. Each one would need more than 2 µs, but it compares only one or two pointers.
- With the two ways in one run, the time to record a command became 5 µs shorter, and 1 µs shorter in the control. The two ways made the comparisons, so this alone does not show their cost.
- The cause is not known. The difference is smaller than the largest effect of [the position of the code](#the-position-of-the-code), so it does not prove that this change makes the menu slower.

**The gain stays with the [new shader for the positions](#the-first-start).** We measured four programs with the profile `release` in alternate rounds: commit `9e7518e`, with this change, with the shader of `c3d33da`, and with the two. The mission had 8 rounds with a load of 0.9 to 2.8, and the menu had 16 rounds with a load of 1.1 to 5.7.

| Median for one frame | Mission | Menu of firmware 6.61 |
|---|---|---|
| `9e7518e` | 154.75 ms | 4.80 ms |
| With this change | 151.72 ms | 4.87 ms |
| With the shader | 157.43 ms | 5.14 ms |
| With the two | 150.43 ms | 5.32 ms |

These are the effects of this change when the shader is there:

- **The mission is 4.8 ms faster.** This is the median of the differences in each round. It was faster in 7 of 8 rounds.
- **The menu is slower, and we do not know the cause.** The median of the differences is 0.14 ms, and the difference of the medians is 0.18 ms. It was slower in 12 of 16 rounds.

We compared the pictures of the two programs. No pixel is different in the four scenes with the software driver, or in the mission and the title with the GPU. This shows only that the change has no effect. It does not show that the pictures are correct.

The GPU is in a virtual machine, so these values do not tell the speed without one. We did not measure a window.

## Repeated work for each draw

We tested on 2026-12-29 if the renderer can omit work that it did for the draw before. The program was a copy of commit `d73f429` with the new `clip.comp`, clocks and switches. The emulator has neither of these two changes.

These are the counts for one frame of the mission, as means of 59 frames:

| Item | Number |
|---|---|
| Commands in the lists | 96,150 |
| Commands that set a value | 60,057 |
| Commands that set the value that is already there | 50,308 |
| Draws | 8,836 |
| Draws with the same state as the draw before | 7,131 |
| Texture data that the renderer compares with a kept copy | 78 MB |
| Vertex data | 1.41 MB |
| Vertex data as at the last read of the address | 1.37 MB |

Each trial had a clock around the part, and a switch in the same program. Each value is the median for one frame of the mission, on the GPU in a virtual machine:

| Removed part | Runs | Before | After | Difference |
|---|---|---|---|---|
| The comparison of the textures | 10 each | 5.4 ms | 1.0 ms | 4.4 ms |
| The matrices, the light, the bones and the steps of a draw with the same state | 8 each | 13.4 ms | 8.0 ms | 5.5 ms |

A frame needed approximately 190 ms in these runs.

- **The comparison of the textures stays.** The 4.4 ms is the largest possible gain. A correct change must find each write to a texture by the CPU, the DMA, the Media Engine and the graphics engine. This search also needs time.
- **The work for the same state is approximately 3 % of a frame.** The trial counted the changes of the state and used the values again for 7,386 draws. It ignored addresses, so this number is larger than in the first table. The pictures and the saved states of the title and the mission were equal, with the software driver and on the GPU. A change needs a list of the commands that have no effect on these values. An error in this list gives incorrect pixels.
- **We did not measure** if the read of 78 MB makes other work slower through the cache of the CPU. We also did not measure the cost of the counter in the trial, or a different game.

**Use a clock around the part for the mission.** Complete frames of the same program needed between 151 ms and 185 ms in one measurement. A fixed layout of the memory did not make the differences smaller. The comparison of the textures is the same work in each run, but its time followed the time of the frame, with a correlation of 0.94. Thus the speed of the complete computer probably changes. `inferred` from these runs

## The position of the code

**Do not believe a difference below 0.5 ms (10 %) in the menu of 6.61, or below 5 ms (3 %) in the mission, when you compare two programs.** Such a difference can come from the position of the code and the data alone. We measured this on 2026-12-29 on commit `07780fa`, with a GPU in a virtual machine and without a window.

Five programs did the same work. The build moved the code in three of them, because we added data or a function that nothing calls. The table gives the median of the differences from the first program in each round. The load was 0.7 to 2.6.

| Program | Code moved by | Menu of 6.61, 16 rounds | Mission, 8 rounds |
|---|---|---|---|
| A copy of the first program (the control) | 0 | -0.3 % | -0.8 % |
| 113,920 bytes of data | 113,952 bytes | -0.8 % | +2.2 % |
| 1,000 bytes of data | 1,040 bytes | +1.1 % | +2.7 % |
| A function that nothing calls | 80 to 1,696 bytes | +0.2 % | +0.8 % |

- **The CPU time of the emulator tells the same.** Its largest differences are 1.7 % in the menu and 2.9 % in the mission.
- **A different build showed a larger effect in the menu.** There, 113,920 bytes of unused data made a frame 0.38 ms (7 %) longer, in 9 of 9 rounds. With the same number of bytes, the table shows no such effect. That build used the profile `fast`, and the table uses `release`. We do not know if this is the cause. The limit of 0.5 ms comes from the larger value.
- **These limits are minimums.** Few positions do not show the worst one.
- **The limits are for the median of the differences.** The medians of two programs can differ more: in one measurement of 16 rounds, they differed by 4 % for two programs with the same work.
- **In the mission, most of the 3 % is not the position.** A single round can differ by more than 20 ms there, so 8 rounds are not sufficient for a smaller limit. To find a smaller effect, change between the two ways [in one run](#repeated-settings).
- **Compare only programs from the same rounds.** The same program needed 4.80 ms for the menu, and 5.77 ms some hours later with a similar load. We do not know the cause.

## The parts of a mission frame

A frame of the mission needs 176 ms, and full speed is 16.7 ms. The two CPUs need more than half of it, and the renderer needs a third. We measured this on 2026-12-29 at commit `ca0e015`, with the profile `fast` and with the GPU in a virtual machine. The runs had no window and no pictures, and a load of 1.1 to 2.1.

The table has the medians of six runs of 39 frames, without the first 5 frames after the load of the state. Each part has its own clock, and only one clock runs at a time. Only the rows of the two CPUs come from samples. The clocks make a frame approximately 3 ms longer, so the sum is 179.6 ms.

| Part of a frame | Time | Part of the frame |
|---|---|---|
| Main CPU | 85.5 ms | 48 % |
| Media Engine (14.8 ms) and VME (4.7 ms) | 19.5 ms | 11 % |
| Display lists and vertices in the core | 9.6 ms | 5 % |
| Renderer, with its wait | 62.6 ms | 35 % |
| Rest: devices, events and the loop of the machine | 2.6 ms | 1 % |

A frame has 8,800 draws in 2.7 groups of waiting draws. They become 6,080 pieces and 2,230 passes. These are the parts of the renderer:

| Part of the renderer | Time |
|---|---|
| State of a draw, its shapes and its model | 11.7 ms |
| Groups and pieces | 8.8 ms |
| Record the passes | 8.0 ms |
| Compute work: its data, uploads and commands | 7.4 ms |
| Textures: read, compare and decode | 5.3 ms |
| **Wait for the positions**, 2.7 times | 5.2 ms |
| Release of the draws | 4.1 ms |
| Shared passes | 4.0 ms |
| Steps, and the search for the pipeline | 3.7 ms |
| Add to the waiting draws | 1.7 ms |
| Convert the positions | 1.3 ms |
| Selection of the targets | 1.0 ms |
| Give the commands to the GPU | 0.4 ms |

**The positions are the only reason for a wait.** The fence needs 3.5 ms of the 5.2 ms, and the copy of 16 MiB for each frame is in the rest. No target went back to the memory: not for the main CPU, the Media Engine, a texture, the DMA or the display. With a window, the display can be different, and we did not measure it.

### Limits of the gains

These trials remove a part with each second group of waiting draws, so one run has the two ways. A second run has the opposite sequence. The groups, passes and positions come from a recording of the same scene. Each value is the median of six rounds:

| Removed part | Largest possible gain | Pixels |
|---|---|---|
| Nothing (the control) | 0.2 ms | Equal |
| Groups, pieces and shared passes | 11.6 ms | Equal |
| Only the shared passes | 3.9 ms | Equal |
| All passes, also their work on the GPU | 10.0 ms | Incorrect |
| Compute work and the wait for the positions | 10.3 ms | Incorrect |
| Only the wait, and the conversion of the positions | 4.4 ms | Equal |

- **We did not compare the pictures of the trials.** "Equal" is a conclusion, because the trial uses the results of the normal program.
- **One round without the passes was very different** (-6.4 ms). The five others gave 9.8 ms to 11.8 ms.
- **Most triangles in the search have no pixels.** In a part of the recording with 545,000 triangles, 76 % are only one point, and 5 % have three corners in a line. The clip shader always writes two triangles for each shape, also if it needs none. Such a triangle overlaps no other, but the search compared it. A [later change](#triangles-without-pixels) leaves out those at one point.

## The parts of the main CPU

The main CPU is the largest part of a [frame of the mission](#the-parts-of-a-mission-frame). **Only one of its costs became much smaller in a removal trial: the change between the two CPUs in each tick.** Its limit is 14.5 ms for each frame. We measured this on 2026-12-29 at commit `ca0e015`, with the profile `fast`, without a window and with the GPU in a virtual machine.

### The steps of a frame

A frame has 5.41 million steps of the main CPU. The fast path does 99.3 % of them, and 38,300 are single steps. These are the means of 20 frames, after the first 5 frames:

| Group on the fast path | Instructions | Part |
|---|---|---|
| Arithmetic, multiplier and operations with bits | 2,303,600 | 43 % |
| Memory: CPU 1,149,700, FPU 548,600, VFPU 216,900 | 1,915,300 | 36 % |
| Branches and jumps | 545,300 | 10 % |
| FPU | 442,700 | 8 % |
| VFPU | 125,500 | 2 % |
| Skipped slots | 43,100 | 1 % |

The instructions of the system are always single steps.

| Why a run of the fast path ends or does not start | Times |
|---|---|
| The Media Engine also works, so the limit is one tick | 458,700 |
| The instruction needs a single step | 31,500 |
| A masked interrupt waits, so the run does not start | 4,400 |
| Load or store at the address of a device | 1,400 |
| Next event, or the end of a part of the frame | 900 |

If only the main CPU works, a run has a mean of 367 instructions. This is without the runs that do nothing, because their first instruction needs a single step. If the two CPUs work, a run has 1 or 2 instructions. These ticks have 688,000 instructions, which are 13 % of all.

### The time of each group

A second thread stopped the emulator approximately each 0.5 ms and kept its exact place in the code. The table has the means of four runs of 39 frames, with 47,432 samples together. The samples make a frame approximately 2 % longer. The total also has the devices and the rest, so it is larger than the 85.5 ms in the other section.

| Part of the main CPU | Time | Four runs |
|---|---|---|
| Operands, selection of the operation and write of the result | 18.6 ms | 17.8 to 19.9 |
| VFPU | 13.7 ms | 13.0 to 14.7 |
| Memory: CPU 6.6 ms, FPU 2.4 ms, VFPU 3.1 ms | 12.1 ms | 11.8 to 12.5 |
| Search for the decoded instruction | 11.4 ms | 10.7 to 12.3 |
| Loop of the fast path, with its start and its end | 11.2 ms | 10.8 to 11.9 |
| FPU | 10.3 ms | 10.0 to 10.6 |
| Loop of the two CPUs: clock, time and checks | 5.0 ms | 4.7 to 5.4 |
| Arithmetic: only the calculation | 2.0 ms | 1.9 to 2.1 |
| Single steps | 1.8 ms | 1.4 to 2.2 |
| Accesses to devices | 1.5 ms | 1.4 to 1.6 |
| Branches: only the decision | 0.7 ms | 0.7 |
| Rest: events, clock and loop of the machine | 1.4 ms | 1.2 to 1.6 |
| **Main CPU** | **89.7 ms** | 86.3 to 92.9 |

- **An instruction needs 14 ns if only the main CPU works, and 35 ns if the two CPUs work.** The ticks of the two CPUs need 23.8 ms of the 89.7 ms.
- **The search** needs 7.2 ms in the same page, and 4.2 ms at the start of a run or for a different page.
- **Decode has almost no cost.** A frame finds only 22 empty entries.
- **One place needs 7.5 ms.** It is directly after the read of the first register. Possibly the host waits there for the result of the instruction before it (`guess`).

### Removal trials

One program has a switch that changes with each frame. A second run has the opposite sequence, so the comparison uses the same frames. The times are without the lists and the renderer. Three builds had a different position of the code. Two of them used an option of LLVM that aligns the blocks of the code. Each value is the median of two rounds.

| Removed part | Gain in the three builds | Saved state |
|---|---|---|
| Nothing (the control) | 0.4, 0.1 and 0.1 ms | Equal |
| Nothing, but a second copy of the loop (the control for the position) | 2.9, 1.2 and 2.7 ms | Not compared |
| Search at the start of a run and for a different page: 64 kept pages | 6.0, 1.2 and 2.6 ms | Equal |
| Search in the same page, and the check of the limit: blocks of 8 instructions | 0.3, -1.7 and 0.6 ms | Equal |
| The change between the CPUs in each tick: 64 ticks for each CPU | 14.5, 14.8 and 14.4 ms | **Different** |

- **The search looks expensive in the samples, but its removal gives almost no time.** Compare the trials with the copy of the loop. The kept pages then give 0 to 3 ms, and the blocks give nothing.
- **The 64 ticks are only a limit.** They change the sequence of the two CPUs and thus the result, so the emulator must not do this. The numbers of ticks in each loop stayed almost equal.
- **The limit agrees with the samples.** 688,000 instructions with 14 ns and not 35 ns are 14 ms less.
- **There is no trial for the selection of the operation.** We know no removal without a [JIT](#what-a-jit-can-give).

**Not tested:** other scenes, a window and a GPU without a virtual machine. We did not compare pictures. The comparison of the saved states was after 20 frames, with the switch on in each second frame.

## The lists, the Media Engine and the VME

These are the parts of a [frame of the mission](#the-parts-of-a-mission-frame) that had no removal trial before. **Two trials with an equal result have a limit of more than 3 ms: the vertices with 4.1 ms to 4.6 ms, and the runs of the VME with 3.3 ms to 3.5 ms.** These are limits for a complete removal, so a real change gives less. We measured this on 2026-12-29 at commit `8e6d02c`, with the profile `fast`, without a window and with the GPU in a virtual machine.

### The work of these parts

The times come from samples, as the means of four runs of 39 frames. The [loop that keeps the two CPUs open](#the-two-cpus-stay-open) already made the Media Engine faster: it needed 14.8 ms before.

| Part | Time | Work for each frame |
|---|---|---|
| Media Engine | 10.7 ms | 347,000 instructions on the fast path, and 15,000 single steps |
| Lists and vertices | 8.0 ms | 96,400 commands and 8,800 draws with 59,400 vertices |
| VME | 4.5 ms | 193 runs, 48 copies with 12,500 words, and 142 loads of a configuration |

- **Lists:** the read of the vertices needs 4.2 ms, the commands 1.9 ms, and the vertices of an open shape 1.0 ms. The other work of the draws needs 1.0 ms.
- **VME:** the runs need 4.0 ms. The calculation of the addresses is 1.5 ms of this.
- **Media Engine:** 97 % of its instructions on the fast path are in the ticks of the two CPUs.

### Removal trials of these parts

The method is that of the [main CPU](#removal-trials): one program with a switch for each second frame, and a second run with the opposite sequence. The times are without the renderer. Each value is the mean of two rounds of 39 frames, and each column has a different position of the code.

| Removed part | Usual | Blocks at 32 bytes | Blocks at 64 bytes | Saved state |
|---|---|---|---|---|
| Nothing (the control) | 0.2 ms | -0.8 ms | 0.0 ms | Equal |
| Nothing, but second copies of the three functions | -0.3 ms | 0.2 ms | 0.0 ms | Equal |
| All work for the vertices: they come from a recording | 4.2 ms | 4.1 ms | 4.6 ms | Equal |
| The copy of all vertices for an open shape, if there is none | 0.9 ms | 1.1 ms | 0.9 ms | Equal |
| The runs of the VME: their results come from a recording | 3.5 ms | 3.4 ms | 3.3 ms | Equal |
| The search for a private device before each access of the Media Engine to the main RAM | 0.4 ms | 0.4 ms | 0.2 ms | Equal |
| The change between the CPUs in each tick: 64 ticks for each CPU | 5.2 ms | 6.0 ms | 4.8 ms | **Different** |

- **The emulator does not make the copy for an open shape now.** `OpenShape::add` copied all vertices of each draw, also if no earlier shape continues. A new trial compared the real change with the old function. The lists need 1.1 ms, 1.0 ms and 0.9 ms less in the three programs, and 0.9 ms to 1.2 ms in the six rounds. They needed approximately 7.4 ms before. The noise hides the gain in the complete frame. The pictures of the menu of 6.61 (268), the title (201) and the mission (46) are equal, and also the saved states.
- **Counters for the addresses of the VME, without divisions, gave no gain.** The frame was 0.7 ms to 1.0 ms slower in the three programs, with equal saved states, so the emulator does not have them.
- **The emulator must not use the 64 ticks**, because the result is different. The limit was 14.5 ms before the CPUs stayed open, so most of this cost is gone.
- **The Media Engine has no other trial.** We know no exact removal of its instructions without a [JIT](#what-a-jit-can-give).
- **The other work of the lists has no trial.** The samples give it less than 3 ms: the commands and the other work of the draws.
- **One round of a control does not count.** Its frames 5 and 6 needed 1,179 ms and 326 ms, and all other frames were usual. We do not know the cause. Two new rounds replaced it, so this value has three rounds. The second row has four rounds in the same column.
- **The first trial of the vertices was wrong.** It gave only 0.3 ms to 1.6 ms, because the recording was not in the cache of the host. The program of the table copies each draw into a small buffer first, in all modes, and this time does not count. It had its own control: -0.2 ms, 0.2 ms and 0.1 ms. The complete frame, with this copy and the renderer, gained 3.1 ms to 3.5 ms.

**Not tested:** other scenes, a window, and a GPU without a virtual machine. We did not compare pictures. The comparison of the saved states was after 20 frames.

## Triangles without pixels

A frame of the mission is 7.4 ms faster if the searches for groups and [shared passes](design.md#shared-passes) leave out the triangles at one point. We measured this on 2026-12-29 on commit `da4078b` with the change, with the profile `fast` and with the GPU in a virtual machine. The runs had no window, and a load of 1.0 to 3.8.

The [table before this change](#limits-of-the-gains) shows that these are 76 % of the triangles. One program used the rule for each second group of waiting draws, and a second run had the opposite sequence. The control used the old way for all of them.

| Part | Gain in eight rounds | Median | Control |
|---|---|---|---|
| Complete frame | 6.5, 7.1, 8.4, 7.4, 7.0, 8.7, 7.4, 8.9 ms | **7.4 ms** | 0.0 ms (-1.1 to 1.4) |
| Groups and pieces, 11.8 ms before | 6.5 to 7.2 ms | 6.6 ms | 0.0 ms |
| Shared passes, 4.2 ms before | 0.9 to 1.1 ms | 1.1 ms | 0.0 ms |

- **The result is equal.** In 45 frames of the mission, the old and the new way gave the same 272,879 pieces and 100,554 passes. The pictures of the title (301), the mission (61) and the menu of 6.61 (268) had no different pixel, with the software driver and with the GPU.
- **The rule is exact.** It uses only triangles with three equal corners in the output of the clip shader. A line or an almost empty triangle stays in the search.

## Only X and Y of each corner

A frame of the mission is 4.6 ms faster if the CPU reads only the [positions](design.md#positions-from-the-gpu), and not the complete vertices. We measured this on 2026-12-29 on commit `a0edb96` with the change, with the profile `fast` and with the GPU in a virtual machine. The runs had no window, and a load of 1.4 to 6.5.

One program used the new way for each second group of waiting draws, and a second run had the opposite sequence. The control used the old way for all of them.

| Part | Gain in eight rounds | Median | Control |
|---|---|---|---|
| Complete frame | 2.3, 4.8, 5.0, 5.1, 4.5, 3.3, 6.1, 4.4 ms | **4.6 ms** | 0.0 ms (-2.2 to 2.9) |
| Read of the positions, 6.8 ms before | 3.0 to 3.7 ms | 3.3 ms | 0.0 ms (-0.2 to 0.5) |
| Pieces, 5.4 ms before | 0.6 to 0.8 ms | 0.7 ms | 0.0 ms (-0.1 to 0.1) |

- **The gain contains the cost of the second write.** The shader writes X and Y of all corners two times, also for draws that do not need them.
- **The positions are equal.** In 45 frames of the mission, the two ways gave the same bits for 3,274,652 triangles.
- **The pictures are equal.** The title (301), the mission (61) and the menu of 6.61 (268) had no different pixel, with the software driver and with the GPU.
- **The other scenes have no gain.** We compared the programs before and after the change, with a copy of the old program as the control. The load was 1.0 to 5.4.

  | Scene | Rounds | Before | Median of the differences | Control |
  |---|---|---|---|---|
  | Menu of 6.61 | 12 | 5.49 ms | 0.00 ms | -0.01 ms |
  | Title | 6 | 12.06 ms | 0.16 ms slower (1.3 %) | 0.01 ms |

  The differences of the title were -0.24 ms to 1.75 ms. Thus six rounds do not prove that it is slower.

## The renderer after the small read

**No part of the renderer has a known correct change that gives more than 5 ms.** Four parts have a larger limit, but a real change gets only a part of a limit. We measured this on 2026-12-29 on commit `43180c1`, in the same scene and with the same conditions as the [table before](#the-parts-of-a-mission-frame). That commit has the two changes before this section.

A frame needs 161 ms, and the renderer needs 54 ms of it. The two values were 176 ms and 63 ms before. The two measurements were at different times, so their difference is not an exact gain.

| Part of the renderer | Time | Six runs |
|---|---|---|
| Make a draw: its state, shapes and model | 11.8 ms | 10.5 to 13.5 |
| Compute work: its data, uploads and commands | 7.8 ms | 7.1 to 8.5 |
| Record the passes | 7.5 ms | 7.0 to 9.5 |
| Textures: read, compare and decode | 5.2 ms | 4.7 to 5.8 |
| Groups and pieces | 4.9 ms | 4.5 to 5.9 |
| Release of the draws | 3.9 ms | 3.3 to 4.9 |
| Steps, and the search for the pipeline | 3.6 ms | 3.3 to 4.2 |
| **Wait for the positions** | 3.1 ms | 3.0 to 3.3 |
| Shared passes | 2.8 ms | 2.5 to 3.2 |
| Add to the waiting draws | 1.6 ms | 1.4 to 2.1 |
| Selection of the targets | 1.0 ms | 0.9 to 1.2 |
| Convert the positions | 0.7 ms | 0.6 to 0.8 |
| Give the commands to the GPU | 0.4 ms | 0.4 |

The values are medians of 39 frames for each run, with a load of 1.1 to 6.7. The clocks make a frame longer: the median was 171 ms with them and 161 ms without them. The runs of one program differ by up to 35 ms, so this difference is not exact.

| In one frame | Number |
|---|---|
| Draws | 8,792 |
| Vertices and shapes in these draws | 59,200 and 39,600 |
| Waits for the GPU, all for the positions | 2.7 |
| Positions that the CPU reads | 1.7 MiB |
| Copy commands for them | 34 |
| Compute passes | 8 |
| Data for the compute shaders | 9 MiB |
| Render passes | 2,229 |
| Render passes with a copy of the old colors | 2,226 |
| Draw commands, one for each piece | 6,077 |

### Inside the largest parts

A second program had more clocks in the three largest parts:

| Part | Inside it | Time |
|---|---|---|
| Make a draw | Matrices, light and settings | 4.7 ms |
| | Copy of the vertices, and the corners of the shapes | 1.9 ms |
| | Rest: checks of the state, flat shapes and the clocks | 7.4 ms |
| Compute work | Bytes of the matrices and settings | 2.6 ms |
| | Bytes of the points | 1.4 ms |
| | Lists of groups and shapes | 1.0 ms |
| | Uploads | 0.8 ms |
| | Rest: commands, places and release of the lists | 1.7 ms |
| Record the passes | Pieces: settings and draw commands | 5.5 ms |
| | Begin and end of a pass | 1.6 ms |
| | Copy of the old colors | 1.0 ms |

Many of these clocks run for each draw. Thus the first part is 2 ms longer here than in the first table.

### Limits of the parts

The method is the same as in the [trials before](#limits-of-the-gains): each second group of waiting draws is without the part, and a second run has the opposite sequence. The removed results come from a recording of the scene. Each value is the median of eight rounds, with a load of 0.7 to 3.6:

| Removed part | Largest possible gain | Eight rounds | Pixels |
|---|---|---|---|
| Nothing (the control) | -0.2 ms | -1.2 to 1.2 | Equal |
| All passes, also their work on the GPU | 13.7 ms | -2.3 to 15.3 | Incorrect |
| Groups, pieces and shared passes | 6.9 ms | 5.4 to 8.5 | Equal |
| The models of the draws | 6.9 ms | 5.7 to 7.5 | Equal |
| Compute work and the wait for the positions | 6.9 ms | 4.9 to 8.7 | Incorrect |
| Only the wait, and the conversion of the positions | 2.1 ms | -0.1 to 4.2 | Equal |

- **We did not compare the pictures.** "Equal" is a conclusion, because the trial uses the results of the normal program. For the models, a separate run compared the bytes of all 389,766 recorded models that the trial can use with the new ones, and they were equal.
- **The models had their own rounds**, with a control of 0.0 ms (-2.1 to 8.6) and a load of 1.1 to 5.0. One round of this control was very different, and the seven others gave 0.9 ms or less.
- **Two rounds without the passes were very different** (-2.3 ms and -1.0 ms). The six others gave 12.8 ms to 15.3 ms. We do not know the cause.
- **The limits overlap, so do not add them.**

These are the conclusions for each part:

- **Passes.** The limit is only for a renderer that draws nothing. A real change must make fewer passes or cheaper pieces. The [repeated numbers for the shaders](#repeated-settings) are the only known example, and their gain was 2.3 ms.
- **Groups, pieces and shared passes.** The renderer needs their result, so a correct change can only make the search faster. The 6.9 ms are for a search that needs no time.
- **Models.** Most of this is the [work for the same state](#repeated-work-for-each-draw), which had a limit of 5.5 ms. The copy of the vertices and the corners is the other part, and its clock shows 1.9 ms.
- **Compute work.** The shaders are necessary. The CPU needs 5.0 ms for the bytes and the lists, and this is the calculated limit of a program that makes them without a cost.
- **The wait is no longer a large part.** Its limit was 4.4 ms before the CPU read only X and Y.

### The part of the driver

These statements are `inferred` from the places of the clocks. We did not measure the time in the driver itself, and we did not measure a GPU without a virtual machine.

- **The virtual machine probably makes three parts slower:** the record of the passes (7.5 ms), the wait for the positions (3.1 ms, with 2.9 ms in the fence) and the uploads (0.8 ms). They are mostly calls of SDL and the driver.
- **The passes also cost time outside their clock.** Their removal gives 13.7 ms, but the clock shows 7.5 ms. Possibly the GPU and the other threads of the driver make the emulator slower (`guess`).
- **The other parts are our own code:** the models, the groups, the textures, the release and the bytes for the shaders. A different GPU probably does not change them much.

## Opaque shapes

A frame at the start of the mission is approximately 34 ms faster, and a later one 79 ms, if [opaque shapes](design.md#opaque-shapes) do not read the old colors. We measured this on 2026-12-30 with the profile `fast`, the JIT, two threads and the GPU in a virtual machine. The program was a trial with the same renderer code. The runs had no window, and a load of 1.1 to 3.3. Each round has two runs of the old program, so their difference shows the error.

| Scene | Round | Before, two runs | After | Passes for each frame before | After |
|---|---|---|---|---|---|
| Start of the mission | 1 | 128.8 and 134.1 ms | 94.4 ms | 2,231 and 2,214 | 649 |
| | 2 | 133.3 and 127.5 ms | 98.9 ms | 2,231 and 2,247 | 649 |
| Later in the mission | 1 | 183.0 and 182.1 ms | 105.7 ms | 3,900 | 598 |
| | 2 | 181.5 and 179.8 ms | 100.3 ms | 3,900 | 598 |
| | 3 | 196.8 and 194.1 ms | 112.0 ms | 3,893 and 3,904 | 598 |
| | 4 | 177.1 and 183.4 ms | 103.5 ms | 3,893 and 3,904 | 598 |
| Title | 1 | 10.6 and 10.0 ms | 10.2 ms | 43 | 42 |
| Menu of 1.50 | 1 | 7.3 and 7.5 ms | 6.9 ms | 12 | 13 |

- **The wait for the GPU is much shorter.** Later in the mission, it was 121 ms to 124 ms in rounds 3 and 4, and it is now 13 ms to 19 ms. The thread of the emulator is now the limit there.
- **Two more rounds** of the later scene ran during a different measurement on the same disk. They gave 207 ms to 250 ms before, and 121 ms and 132 ms after. We repeated them as rounds 3 and 4.
- **The pictures and the states are equal.** With the software driver, we compared the start of the mission (21 pictures), the later scene (16), the title (46), the menu of 6.61 (268) and the menu of 1.50 (1,064). With the GPU, we compared the start of the mission (46) and the later scene (61).
- **Not measured.** The title and the menu of 1.50 have only one round, and we did not measure the time of the menu of 6.61. The GPU in the virtual machine does not tell the speed without one.

## Possible changes

This is a proposal. The gains are calculated limits, not measurements. The emulator has A, most of D, and E now, and B was only a trial. [More waiting draws](#more-waiting-draws) has the measured gains of the two.

| Change | Expected gain in the mission | Risk for the pixels |
|---|---|---|
| **A. Let more than 256 draws wait** (the emulator has this now) | A minimum of 2 waits in each frame, and not 25. If one thread of the driver keeps its present work of 24 s, the run cannot become shorter than this | None from the rule: the limit has no effect on the pixels. But more textures stay on the GPU, so a limit counts their bytes |
| **B. Draw opaque shapes without the old colors** | 84 % fewer triangles to read, and fewer copies. Alone, it removes only 17 % of the waits, because 1,230 of 1,479 groups also have other draws | Small. Each vertex and texel must have an alpha of exactly 255, also after the light and the linear filter. A test must compare the pixels with the present method |
| **C. Calculate the positions on the CPU of the host** | No waits for positions. The calculation has a cost that we did not measure | Medium. The CPU and the GPU can round differently, so two triangles can wrongly be in one group. The comparison needs a safe distance, and a proof for it |
| **D. FPU and VFPU loads and stores on the fast path** (the emulator has this now, and also the calculations of the FPU and the VFPU) | A part of the 3.08 s of the single steps, and longer runs of the fast path | None for the graphics. The rules for exceptions must stay the same |
| **E. A short loop for the Media Engine while the main CPU is halted** (the emulator has this now, with decoded code) | Very little in the mission. At the title, a part of its 2.79 s | None for the graphics. The loop must end at the same events as the [quiet steps](design.md#quiet-steps) |

- We expected A and B together to be better than each one alone. In the measurement, B added little.
- **D made the CPU part of the mission 17 % faster.** This is a measurement of 60 frames without the work of the renderer, as the mean of two runs. The time was 10.45 s before, 9.36 s with the loads and stores, and 8.67 s with the calculations and branches of the FPU too. With the software driver, the complete run is only approximately 3 % faster. The calculations of the VFPU came [later](#the-fast-path-of-the-main-cpu). [Decoded code](design.md#decoded-code) has the rules and the other scenes.
- **E made the CPU part of the title 43 % shorter.** That is 13 ms less for each frame. These are times on 2026-12-27 without the work of the renderer, as the means of four runs. The times contain the load of the state. [Quiet steps](design.md#quiet-steps) has the rules.

  | Scene | Before | Short loop | Short loop and decoded code |
  |---|---|---|---|
  | Title, 60 frames | 1.83 s | 1.42 s | 1.05 s |
  | Mission, 60 frames | 8.73 s | 8.89 s | 8.57 s |
  | Start animation of 2.50, 199 frames | 2.67 s | 2.79 s | 2.56 s |

- **The last step also made the main CPU faster.** The compiler must put the functions for the load and for the decoded instruction into the loop. Without a hint, it did not do this after the second CPU used them, and the animation became 6 % slower.
- Two larger changes of the renderer are in [design.md](design.md#positions-from-the-gpu).
- We measured A only with a software driver and with a GPU in a virtual machine. Measure it also on a GPU without a virtual machine, because a wait can have a very different cost there.

## What a JIT can give

These limits are older than [the JIT](#the-jit) and the faster graphics. We calculated them from the times above. "No time" is not possible, so a real JIT gives less.

| Part that needs no time, calculated from a measurement with a software driver | Title | Mission |
|---|---|---|
| Nothing (measured) | 44 % | 2.3 % |
| Main CPU | 49 % | 2.6 % |
| Main CPU and Media Engine CPU | 68 % | 2.7 % |
| Graphics | 77 % | 14 % |
| Graphics and main CPU | 98 % | 52 % |
| Graphics, main CPU and Media Engine CPU | 215 % | 143 % |

- **At that time, a JIT gave almost nothing in the mission.** The graphics were 84 % of the run.
- **Without a faster main CPU, the mission stays below 14 %**, also with graphics that need no time.
- **At the title, the Media Engine needs more time than the main CPU.** A JIT only for the main CPU gives little there.

These parts stay slow with a JIT, or make it difficult:

- **The two CPUs go tick by tick.** While the Media Engine works, the main CPU can do only one instruction before the other CPU continues. Blocks of machine code cannot do this. In the mission, it is 10 % of the steps. The emulator now has a [faster loop](#the-two-cpus-at-work) for these ticks. At the title, the main CPU is usually halted then, so blocks for the Media Engine are possible.
- **The FPU and the VFPU.** If the JIT does not translate them, a block ends after a mean of 2.8 instructions. Their special cases must agree with the interpreter bit by bit. A call of the present function is the safe first solution, and it is slower than machine code.
- **The end of a block.** The JIT must stop before the next event, the timer signal and an access to a device, as the fast path does.
- **Changed code.** `Memory` must remove a block when a write changes its bytes, as it does for the decoded code.
- **The VME, the devices and the graphics** do not change.

## JIT trial

**This first trial is not [the present JIT](#the-jit).** On 2026-12-27, we tried a JIT with Cranelift 0.139.1, outside `main` and from commit `fe0df18`. It translated only the main CPU, without the FPU and the VFPU. Each block needed 1,000 runs before its translation. The results were exact in the comparisons below, but the gain was too small.

**The translation is fast enough for a small number of blocks.** These numbers are for the first second of each scene, with the fastest settings of Cranelift:

| | Menu of 6.61 | Title | Mission |
|---|---|---|---|
| Different blocks | 3,292 | 4,846 | 15,701 |
| Translation of all blocks | 0.24 s to 0.28 s | 0.39 s to 0.41 s | 1.5 s |
| Blocks with 1,000 runs or more | 530 | 263 | 2,476 |
| Translation of only these blocks | 0.04 s | 0.02 s | 0.20 s |

One instruction needs approximately 16 µs. Thus the trial translated a maximum of 125 instructions in each frame, for approximately 2 ms. This limit does not use the clock of the host.

**The gain in 60 frames of the mission.** The first two rows are without the work of the renderer:

| Two runs, one for the last row | `main` | Trial, JIT on | Trial, JIT off |
|---|---|---|---|
| Fast path | 2.51 s and 2.57 s | 2.30 s and 2.34 s | 3.26 s and 3.27 s |
| Complete program without the renderer | 10.7 s and 10.6 s | 10.5 s and 10.5 s | 11.3 s and 11.5 s |
| Complete program with the software driver | 74.4 s | 73.6 s | 73.9 s |

- **With the JIT off, the fast path was slower than on `main`.** The cause is not known.
- The title had no gain. Its fast path needs only 0.1 s of 1.9 s.
- The optimized settings of Cranelift did not make the program faster.

**Why the gain is small.** The fast path starts 90 million times. In 75 million of these starts it does nothing, because the first instruction needs a single step:

| Kind of these single steps | Part |
|---|---|
| Load or store of the FPU | 38 % |
| Calculation or branch of the FPU | 31 % |
| Load or store of the VFPU | 15 % |
| Calculation or branch of the VFPU | 9 % |
| Skipped slot of a likely branch | 3 % |
| All others | 4 % |

The main CPU also did 27.5 million steps tick by tick, while the Media Engine worked. The blocks did none of them.

**Comparisons.** 95,356 runs of real blocks were equal to the interpreter. In 60 frames of the title and of the mission, the pictures and the saved states were equal.

**Not tested:**

- We did not run the firmware suite or the full `tools/check.sh`. We also did not use other games, a different host or runs of more than 60 frames.
- We compared single blocks of the menu, but not a complete run of a menu.
- We put 18 deliberate errors into the code, and the last tests did not find two of them. In the first, user mode can use the addresses of the kernel. In the second, blocks stay after their page loses its place in the decoded code. The real blocks found the first error in an earlier version.

## The JIT

[The JIT](jit.md) translates the main CPU, with the FPU and the frequent instructions of the VFPU. **In two scenes of a mission, it saves 28 ms and 26 ms CPU time for each frame** (medians of eight rounds, 2026-12-30). In the second scene, the complete time of a frame does not become measurably shorter.

We compared commit `8cc8b68` of `main` with the JIT directly after it. The JIT already had the decoded code of all pages. The programs had the profile `fast`, no window and the GPU of our virtual machine. Each round ran four programs, in a different sequence, and `main` ran two times:

| Median of a frame | `main` | `main` again | JIT on | JIT off (`--interpreter`) |
|---|---|---|---|---|
| First scene, 39 frames, CPU time | 113.5 ms | 115.9 ms | 89.0 ms | 112.3 ms |
| First scene, complete time | 115.4 ms | 117.9 ms | 98.9 ms | 114.4 ms |
| Later scene, 89 frames, CPU time | 167.1 ms | 150.6 ms | 129.5 ms | 151.7 ms |
| Later scene, complete time | 198.2 ms | 187.6 ms | 185.7 ms | 186.6 ms |

The next table gives the difference from the first run of `main` in the same round:

| CPU time of a frame | Median | All eight rounds |
|---|---|---|
| First scene, JIT on | -27.8 ms | -24.1, -28.3, -22.0, -21.1, -32.0, -28.8, -27.2, -36.0 |
| First scene, JIT off | -1.3 ms | -2.3, -8.2, 1.9, -0.2, -4.6, 0.7, -0.1, -5.7 |
| First scene, `main` again | -0.5 ms | 2.9, -2.5, -0.6, 4.4, -3.0, 3.4, -0.4, -8.4 |
| Later scene, JIT on | -25.9 ms | -26.2, -65.7, -49.8, -20.6, -21.2, -8.4, -54.3, -25.6 |
| Later scene, JIT off | -1.4 ms | -1.2, -37.4, -12.2, -1.6, 0.1, 6.2, -24.3, -0.1 |
| Later scene, `main` again | -5.9 ms | -12.3, -9.7, -24.4, -1.7, 1.6, -2.2, -20.8, -2.1 |

- **The JIT needs less CPU time than `main` in each round.** This is also true against the second run of `main`: the medians are -26.9 ms and -23.1 ms.
- **The gain is in the loop of the main CPU.** Its time changed by -29.2 ms and -25.4 ms (medians).
- **The complete time of a frame changes less.** In the first scene, the median is -19.0 ms. In the later scene, it is -4.4 ms against the first run of `main` and -1.3 ms against the second one. This is not more than the noise. The time that is not CPU time became longer, and it is probably the wait for the GPU. We did not measure this wait here.
- **The speed of our virtual machine changes with time.** Thus two runs of the same `main` differ by a maximum of 24.4 ms in one round of the later scene, and by 8.4 ms in the first scene.

**The longest frames:**

- **The change of the scene.** One frame needs approximately one second in all programs. Its median is 948 ms with the JIT, and 919 ms and 962 ms in the two runs of `main`.
- **The start.** After a load, the JIT has no machine code. The longest frame of the first scene then needs 202 ms CPU time (median), and 157 ms in the first run of `main`. In seven of the eight rounds, this is frame 6.

### The JIT with too few pages

The first version of the JIT was not faster in the later scene. The differences from `main` were -3.9, 20.6 and 30.2 ms in three rounds, so it was slower in two of them.

- **The cause.** The emulator kept the decoded code of 512 pages, and this scene uses 679 pages. A new page took the place of an old one, and the machine code of the old page was then lost. In 100 frames, 37,699 pages got a new place, and 12,059 blocks lost their machine code. The JIT translated the same code again and again.
- **The correction.** Each page of the main RAM can keep its [decoded code](design.md#decoded-code). In the same 100 frames, the 679 pages got a place one time, and no block lost its machine code.
- **Without the JIT**, this correction gives no measurable difference.
- **What we learned.** We first measured only the first scene, and its result was good. A measurement of a JIT needs scenes with different quantities of code.

**What stays slow.** The [ticks with two CPUs](#the-two-cpus-at-work) need approximately 31 ms in each frame, and they stay in the interpreter. The branches of the VFPU and the interrupt instructions `mtic` and `mfic` also end a block.

**Comparisons.** These runs had the same pictures and the same saved state at the end as `main`:

| Scene | Equal pictures |
|---|---|
| First scene of the mission | 46 of 46 |
| Later scene of the mission | 121 of 121 |
| Title | 201 of 201 |
| Menu of 6.61 | 268 of 268 |
| Menu of 1.50 | 1,064 of 1,064 |

## Library or own generator

We read the documentation on 2026-12-26. Later we tried only Cranelift, in the [JIT trial](#jit-trial). For the others, we have no measurement of our own.

| | Cranelift | dynasm-rs | iced-x86 | Own generator |
|---|---|---|---|---|
| Version | `cranelift-jit` [0.139.1](https://crates.io/api/v1/crates/cranelift-jit) | `dynasmrt` [5.1.0](https://crates.io/api/v1/crates/dynasmrt) | [1.22.0](https://crates.io/api/v1/crates/iced-x86), feature `code_asm` | |
| License | Apache-2.0 WITH LLVM-exception | MPL-2.0 | MIT | Ours |
| Direct dependencies | [13](https://crates.io/api/v1/crates/cranelift-jit/0.139.1/dependencies), one of them only for Windows | 4 | 0 | 0 |
| Size with dependencies | [197,000 lines](https://lib.rs/crates/cranelift-jit) | [44,000 lines](https://lib.rs/crates/dynasmrt) | [294,000 lines](https://lib.rs/crates/iced-x86), without dependencies | Only the instructions that we use |
| Processors | [x86-64, ARM64, s390x and riscv64](https://github.com/bytecodealliance/wasmtime/blob/2984ebe33cde25d67ea118063785fd101690c13b/cranelift/README.md#L54-L55) | [x86, x86-64, ARM64, riscv32 and riscv64](https://censoredusername.github.io/dynasm-rs/language/index.html) | [Only x86](https://docs.rs/iced-x86/latest/iced_x86/code_asm/) | Only those that we write |
| Our code for a second processor | The same translator (`inferred` from its independent code format) | A second translator (`inferred` from its separate instruction sets) | Not possible | A second translator and a second encoder |
| Selects the registers of the host (`inferred`) | Yes | No | No | No |
| Memory for machine code | In the library (`inferred` from its interface) | [In the library](https://docs.rs/dynasmrt/latest/dynasmrt/), never writable and executable together | We must write it | We must write it |
| Published speed of the translation | [Approximately 10 times faster than LLVM](https://cranelift.dev/) in WebAssembly tests, not ours | None found | None found for making code | None |
| Published speed of the code | [14 % slower than LLVM](https://cranelift.dev/) in the same tests | None found | None found | None |
| Stability | `cranelift-jit` calls itself ["extremely experimental"](https://docs.rs/crate/cranelift-jit/latest), and the interface is not stable | No warning found | No warning found | Ours |

- **`unsafe` code.** Each solution needs it for the call of the generated code. iced-x86 and an own generator also need it for the memory of the code. The rules for it in `crates/jit` are in [Rust](rust.md#unsafe-code).
- **Our work.** The rules of the [last section](#what-a-jit-can-give) are the same for all four: blocks, events, changed code and the tests against the interpreter. The difference is the encoder, the selection of registers and the second processor.
- **Rust.** Cranelift needs Rust 1.98, and our version is 1.101.

## Recommendation

1. **Make the graphics faster first.** The emulator has A now, but the mission is not faster with the software driver. The [kept buffers](#kept-buffers) make the mission approximately 8 times faster with the GPU in our virtual machine, but not with the software driver. Thus the graphics need more work.
2. **D is done**, also for the [calculations of the VFPU](#the-fast-path-of-the-main-cpu).
3. **The JIT for the main CPU is done**, with the FPU and the frequent instructions of the VFPU. See [the measurement](#the-jit).
4. **The JIT uses Cranelift** in `crates/jit`, and the interpreter stays the reference. It works only on x86-64. The same translator can later serve ARM64, and we write no encoder and no code memory. The price is a large dependency with an interface that is not stable.

These results can change the recommendation:

- **A measurement on a GPU without a virtual machine.** If the waits are short there, the main CPU is the limit earlier, and more work on the CPU comes before more work on the graphics.
- **Only x86-64.** If ARM64 is not a target, the largest advantage of Cranelift is gone.
