# Design

This page gives the parts of the emulator and the interfaces between them.

## Parts

| Part | Job |
|---|---|
| `crates/psp-core` | The hardware. It has no window, no files and no threads |
| `crates/console-files` | The files of a console, for the emulator and the desktop app. It has no window and no SDL |
| `crates/psp` | The program. It shows the screen in an SDL3 window or writes it to an image. With `--boot`, it starts the machine |
| `crates/jit` | [Machine code](jit.md) for the frequent code of the main CPU |
| `crates/gpu` | The GPU calls that the safe interface of `sdl3` does not have. `crates/psp` uses it for the renderer |

This diagram shows how the parts work together. The sections below and the page [Graphics engine](hardware/graphics-engine.md#renderer) give the details.

```mermaid
flowchart TD
    subgraph program["crates/psp"]
        window["Window, input and sound"]
        files["Files of the user"]
        renderer["Renderer"]
        video["Video library"]
    end
    subgraph core["crates/psp-core"]
        machine["Machine"] --> cpu["Main CPU"]
        machine --> me["Media Engine"]
        machine --> bus["Bus"]
        bus --> memory["Memory"]
        bus --> devices["Devices"]
    end
    window -- "buttons" --> machine
    machine -- "pictures and sound" --> window
    files --> machine
    devices -- "draws" --> renderer
    me -- "videos" --> video
    renderer --> gpu["crates/gpu"]
```

## Interfaces

- **Machine.** `Machine` contains the CPU, the bus and all devices. One `step` runs the instructions of one [tick](#ticks), moves the time forward by it, and gives the interrupt signal to the CPU.
- **Addresses.** `PhysAddr` and `VirtAddr` are different types. Only the CPU changes one into the other.
- **Memory.** `Memory` holds all RAM and the boot ROM. A device receives it as a parameter when it needs to copy data.
- **Devices.** Each register block implements `Device`. A device uses 32-bit registers with an offset from its base address.
- **Interrupts.** A device shows its active interrupt lines as bits. The bus joins them. After each step, the machine gives them to the interrupt controller, and the CPU gets one signal. A line stays active until the program clears its cause in the device.
- **Time.** The machine tells the bus how many [ticks](#ticks) are complete. The bus gives them to the devices at an [event](#events) or before an access.
- **Handles.** If the machine must talk to a device, for example to give it buttons, it keeps an `Rc<RefCell<...>>`. The bus gets a clone.
- **Two address ranges.** A device with registers and buffers in different locations uses one shared state and two small types that implement `Device`. Only one of them forwards time and interrupts.
- **CPU reset.** The system registers record the request. After each instruction, `Machine::step` takes the request through its handle, hides the boot ROM and restarts the CPU.
- **Bus.** `Bus` sends each access to `Memory` or to a device.
- **Width of an access.** `read` and `write` of a `Device` are for 32 bits. An access of 8 or 16 bits goes to `read_narrow` or `write_narrow` with its width, because hardware can do different work for each width. The bus does not divide or join accesses. A device without these functions gives a `Fault`.
- **Faults.** An access that we do not emulate returns a `Fault` with the address. The machine stops and shows it. A device never invents a value.
- **Warnings.** If a device continues but does not do all the work of the hardware, it adds a warning to its `Warnings`. The bus joins the warnings of all devices, and the program shows them at the end of the run. Use a warning only for an operation that a page in `docs/hardware/` describes with its label. All other unknown operations are a `Fault`.
- **Video.** The [video unit](hardware/video-decoder.md#what-we-emulate) needs a [decoder of the host](hardware/video-decoder.md#decoder-of-the-host), and `psp` gives it a [library](#video-library). With `--video-never-ready`, the unit is never ready, and the firmware makes its own error for each picture. See [the option](hardware/media-engine.md#option-for-the-video-unit).
- **NAND changes.** The owner decided that the emulator never changes the image. With `--nand-changes`, a separate file keeps the changed pages. `psp-core` gives and accepts the pages through `Machine::nand`, and `psp` has the [file](formats/nand-changes.md).
- **Memory Stick.** The owner decided to use one image file, and a tool that makes it from a folder. The emulator never changes the image. With `--memory-stick-changes`, a separate [file](formats/stick-image.md#changes) keeps the changed sectors.
- **Clock of the console.** The owner decided that the clock continues from the last run, and that equal runs stay equal. With `--syscon-state`, a [file](formats/syscon-state.md) keeps the clock and the memory of syscon. `Machine::syscon_state` gives them, and first gives all cycles to the devices. Only the option `--add-closed-time` lets the time of the host change a run.
- **Screen.** `screen::to_rgb` changes a framebuffer into RGB pixels. The image file and the [window](#window) use the same function.
- **Frames.** `boot::run` calls a function after each 3,703,700 steps, which is one picture of the LCD at 222 MHz. The window shows the scanout there, and waits if the host is faster than 59.94 pictures each second. After a slow frame, the next frames are shorter, until a maximum of 50 ms of the lost time is back. Thus one slow frame does not make the queue of the sound shorter for always. The machine does not know the window, so the result is the same without it. The buttons change only between two frames. The same buttons in the same frames thus give the same result, with or without a window. The frame does not start at the vertical blank.
- **Sound.** With `--window`, `Host` gives the [sound](hardware/audio.md#sound-for-the-host) of each frame to `Speaker`, which puts it into an audio stream of SDL. SDL plays it in its own thread. The program never waits for it, so the sound does not change the run.
  - `Volume` uses the volume and the mute of the console. After the start of 1.50, the speakers are at -11 dB, thus 0.28 of the full level.
  - The device opens at the first sound, and again if the rate changes. If this is not possible, there is one warning, and the run continues without sound.
  - An empty buffer first gets 50 ms of silence, so a slow frame does not make a gap. A buffer with less than 1 ms is also empty: when SDL converts the rate, its last 7 words can stay there (`inferred` from runs with a window, with SDL 3.2.10). If the buffer has more than 1/7 second, the new sound of this frame is lost, so the sound does not become late. The program tells the number of lost samples at the end of the run.
  - If the host is slower than the console, the sound has gaps.
- **End of a run.** SDL catches SIGINT and SIGTERM, and changes them into the event that also closes a window. `Host` reads the events after each frame, also without a window. The run then ends as after the last step, with the same files and the same exit code.

## Ticks

A tick is the fixed unit of the time: 1/222 of a microsecond. All devices get their time in ticks, and it never changes. `TICKS_PER_MICROSECOND` in `crates/psp-core/src/rate.rs` has the number.

- **Steps.** One step of the machine is one tick. The numbers of steps on the command line, the frames and the button presses are thus times.
- **Instructions.** `CpuClock` in `cpu_clock.rs` tells how many instructions a CPU runs in each tick. At 222 MHz, this is always one. At 333 MHz, it is one and two in turn. At 1/256 of 333 MHz, most ticks have none.
- **The speed.** It is a fraction: the frequency of the PLL as a part of 222 MHz, multiplied by the [CPU ratio](hardware/clock-ratio.md). The machine calculates it after each access to a device. A new speed starts with the next tick, which is a `guess`.
- **The remainder.** The clock keeps the completed part of the next instruction as an integer. Thus no time is lost while the speed stays the same, for any number of ticks. At a change, the clock rounds the remainder down to the unit of the new speed, and it does not reduce the fraction. The time of the devices is always exact.
- **More than one instruction.** After an instruction that uses a device, the machine first does the work of this access. Then the next instruction of the same tick runs. The Media Engine and the time come after the last instruction.
- **Unknown speeds.** The CPU keeps its old speed, and the register gives a warning.
- **Saved states.** The section `CPU clock` has the speed and the remainder. A state from before this section gets the speed from its registers and a remainder of 0.
- **The Media Engine** has its own `CpuClock`, with its own [ratio](hardware/media-engine.md#clock) and the same PLL. `media_engine/speed.rs` connects them.
- **It is not exact.** On a console, many instructions need more than one cycle, and the caches change this number. One instruction for each cycle is a `guess`. The [clock ratio](hardware/clock-ratio.md#open-questions) page has the test.
- **Test.** `crates/psp-core/tests/cpu_clock.rs` compares large jumps with single ticks. `crates/psp-core/tests/idle/speed.rs` compares `Machine::run` and `Machine::skip_idle` with single steps at different speeds.

**Other possibility.** One step can be one cycle of the CPU. Then the devices get a part of a cycle in each step, and this part changes thousands of times in 6.61. The numbers of steps are then not times.

## Events

A device needs its cycles only when a program looks at it, or when time changes its interrupt lines. The bus keeps the cycles until then, and it keeps the lines of all devices.

- **The next event.** `Device::cycles_to_event` gives the ticks until time can change the lines. The bus uses the smallest number of all devices. A number that is too small costs only time. A number that is too large makes an interrupt late.
- **No event.** The default is `None`. It is correct for a device whose lines change only during an access.
- **Accesses.** Before each access to a device, all devices get their cycles, so a clock shows the exact value. After the access, the bus reads all lines and events again. An access to one device can thus change the line of a different device. Accesses to memory do not do this work.
- **Handles.** The machine can hold a handle to a device. If a function that it calls through this handle can change the interrupt lines, the machine must then call `Bus::find_next_event`.
- **Work between devices.** `Bus::take_change` tells if an access or an event occurred. Only then, the machine asks the [audio](hardware/audio.md) and the [Memory Stick controller](hardware/memory-stick.md#dma) for their requests, and moves one word from the [DMA controller](hardware/dma-controller.md). Thus the audio also has an event when its full queue gets space. The next word moves in the next step.
- **Steps with no change.** After a step with no access and no event, the lines, the signal to the CPU and the requests between the CPUs stay the same. Thus `Machine::step` examines them only after a change, and one time in the step after it. The Media Engine can send a request with no access to the shared bus. The machine thus looks for requests while the Media Engine works. A Media Engine that waits only counts until the main CPU uses a device.
- **Check.** A debug build gives each cycle to the devices immediately, and compares the lines with the kept ones after each step. If they are different, it stops with the name of the device. Thus the tests find a device that forgets its event. `Bus::check_events` sets this on or off.
- **Test.** `crates/psp-core/tests/events.rs` compares the two methods in each cycle, for each device that has events.

### Wait of the CPU for a device

**This is a plan for later. The code does not exist.** Some hardware holds the CPU during an access until the data is ready. We have evidence for only one access: the [spare read of the NAND](hardware/nand.md#time-in-the-drivers). It is absent, which makes the start of 1.50 approximately 40 ms too short. It corrects no known error.

- **Interface.** `Device` gets a function that returns the cycles that the CPU must wait. The default is 0. The bus asks only the device of the access, and only after an access.
- **Machine.** While the main CPU waits, a step runs no instruction of it. Its Count register, the Media Engine and all devices continue. One step stays one cycle. The CPU takes an interrupt only after the wait, which is a `guess`.
- **Idle steps.** The wait is one more limit for a jump.
- **Media Engine.** If the Media Engine gets a wait, it is a fault until there is evidence for such an access.
- **Saved states.** The remaining cycles are a new field, so their section gets a new version.
- **Speed.** An access is rare: one in 188 steps in the first 330 frames of 1.50. A test in each step is the important cost. Measure the speed first, with and without the change.

## Idle steps

`halt` stops a CPU until an interrupt. While both CPUs are halted, a step only counts. `Machine::skip_idle` in `crates/psp-core/src/machine/idle.rs` does many of these steps at one time. In the opening of 1.50, 83 % of the steps are idle.

- **The limit.** The jump ends one step before the next event. Then `Machine::step` does the event as usual, so there is no second copy of this work.
- **What ends a jump.** These are the next event of the bus, the timers of the two CPUs, and the limit of the caller. `boot::run` gives the end of the frame as the limit, because the buttons change there.
- **When there is no jump.** A CPU is not halted. An interrupt that is not masked waits. The interrupt lines at a controller are not the present ones. The bus has a change, so the audio can get a word. A CPU called the other one, or asked for a reset.
- **Only the Media Engine is halted.** This is the usual case while the main CPU works. The Media Engine then counts its step, and does not calculate its interrupt lines again. The conditions are the same as for a jump.
- **Only `halt`.** A program that waits in a loop does each step.
- **Counters.** The count register of a CPU counts its instructions, and not the [ticks](#ticks).
- **Reference.** `Machine::check_events` turns the jumps off. A debug build starts in this way.
- **Test.** `crates/psp-core/tests/idle/` compares the two methods after each jump and each step.

## Quiet steps

While the main CPU works, the other parts usually only count. `Machine::run` in `crates/psp-core/src/machine/run.rs` does these steps in a short loop, which has only the instruction and the time of the bus. `boot::run` uses it. The loop itself is in `quiet_ticks.rs`.

- **The Media Engine alone.** The same loop runs the Media Engine while the main CPU is halted. `media_engine/quiet.rs` starts it. It also ends before the timer of the main CPU, so the main CPU never wakes up in it. The private devices of the Media Engine get no time, so they have no events. If the two CPUs work, they go [in step](#two-cpus-in-step).
- **The limit.** For the main CPU, the loop ends one step before the next event of the bus, before the next work of the Media Engine, and at the limit of the caller. The main CPU looks at its own timer and at its signal in each step, as usual.
- **The clock of the CPU.** The loop is generic over `Pace`. At 222 MHz it uses `UsualClock`, so the compiler removes all calculations of the [clock](#ticks). For each other speed it uses `CpuClock`.
- **An access to a device.** It can give work to each part. Thus the step with the access is the last one of the loop, and it ends with the same code as `Machine::step`.
- **The other CPU.** It gets its steps after the loop. The last instruction can stop its clock, so the count uses the state before the loop.
- **Speed.** 199 frames of the start animation of 2.50 need 4.81 s of CPU time with it, and 5.24 s without it. These are the means of 6 runs in the profile `fast`, and they contain the renderer. The timer of the CPU writes its signal only when it ends. A write in each step stops the short loop for some cycles, because the next step reads the signal together with the byte beside it (`guess`: we did not measure the cause).
- **Test.** `crates/psp-core/tests/idle/run.rs` compares `Machine::run` with single steps, for all programs of the idle steps. `busy_media_engine.rs` in the same folder does this for a halted main CPU, and it also compares the saved states.

## Two CPUs in step

While the two CPUs work, each tick has instructions of both. `run_two_cpus` in `machine/two_cpus.rs` does these ticks in a short loop. It examines the state of the Media Engine and the interrupt lines only before the loop.

- **The sequence.** It is the same as in `Machine::step`: the main CPU, then the Media Engine, then the time of the bus. No CPU runs ahead of the other one, so a store shows in the next instruction of the other CPU.
- **The limit.** The loop ends one tick before the next event of the bus, and at the limit of the caller. Each CPU looks at its own timer.
- **An access to a device.** It is always in the last tick of the loop. The usual code ends this tick, also the second instruction of the main CPU and the work of the private devices.
- **The usual ticks.** `MediaEngine::run_open` does the ticks in which the two CPUs need only the fast part of the [decoded code](#decoded-code). `OpenCpu` in `cpu/open.rs` keeps the limit, the mode and the page of each CPU during all these ticks. Thus the loop does not find them again in each tick.
- **Why these values stay correct.** Only `Cpu::step`, a device and an event can change an interrupt, the mode, a clock or a halt. None of them occurs while a CPU is open. The limit is the number of instructions before the timer signal.
- **The end of the usual ticks.** If one CPU needs `Cpu::step`, the loop closes the two CPUs. It then gives the instructions to the count registers and the ticks to the bus. `finish_short_tick` does the rest of this tick, and the CPUs open again after it. `finish_instructions` in `quiet_ticks.rs` does the instructions that the tick still has.
- **The page of the other CPU.** A page of code never loses its place during the loop. Thus a new page of one CPU has no effect on the page that the other CPU keeps.
- **Why the result is the same.** Without an access and without an event, no interrupt line and no clock can change.
- **Speed.** The CPU part of the mission needs 14 % less time. [The two CPUs at work](speed.md#the-two-cpus-at-work) has the measurements.
- **Inline functions.** `OpenCpu::run_tick` and the functions of the fast part that it calls have `#[inline(always)]`. Without it, the compiler makes a call for each instruction, and the loop has [no gain](speed.md#the-two-cpus-stay-open).
- **Test.** `crates/psp-core/tests/idle/two_cpus.rs` compares it with single steps at five pairs of speeds, and it also compares the saved states. `open_cpus.rs` in the same folder puts events, timers, interrupts and saves at each place of the loop.

## Decoded code

`Memory` keeps the instructions of the main RAM a second time, in a decoded form. The two CPUs use them in the [quiet steps](#quiet-steps), so they do not find the operation and the fields again in each step. This is a cache of the host. It is not the instruction cache of the PSP, which we do [not emulate](hardware/cpu.md#cache). A program cannot see it, because it always agrees with the memory.

- **The parts.** `decoded_code.rs` keeps the entries. `cpu/decode.rs` makes an entry from an instruction. `cpu/fast.rs` runs it.
- **What the fast part does.** It does the usual instructions that use only registers and memory: arithmetic, the operations with bits, loads, stores, branches and jumps. It also skips the slot of a likely branch. If this slot has a jump, `Cpu::step` does it, because the jump still has an effect. The fast part stops before each other instruction, before an access to a device, before an exception and before the timer signal. It then changed nothing for this instruction, and `Cpu::step` does it. Thus there is no second copy of the rare cases.
- **The FPU and the VFPU.** The fast part also does the calculations, moves, branches, loads and stores of the FPU, and those of the VFPU. `cpu/fast_coprocessor.rs` connects them, and the calculations use the present functions of the FPU and the VFPU. If the coprocessor is off or an exception is necessary, the fast part changes nothing and `Cpu::step` does the instruction. `Cpu::step` also does `ctc1`, `lvl.q`, `lvr.q`, `svl.q` and `svr.q`.
- **An unknown instruction of the VFPU.** A calculation takes the [prefixes](hardware/vfpu.md) before it knows if we emulate the instruction. Thus `Vfpu::try_execute` gives them back if the instruction is not known, and `Cpu::step` finds them again. A matrix instruction can write some rows before it finds an unknown prefix. `Cpu::step` then writes the same rows again and stops, so the state is the same.
- **Speed of the FPU and the VFPU.** These are times on 2026-12-27, before the calculations of the VFPU were in the fast part, without the work of the renderer, as the means of 2 or 3 runs. The mission is from a [real game](speed.md#conditions). An earlier trial on 2026-12-25 had no gain, but its scenes were different.

  | Scene | Without the FPU and the VFPU | Loads and stores | All |
  |---|---|---|---|
  | Mission, 60 frames | 10.45 s | 9.36 s | 8.67 s |
  | Start animation of 2.50, 199 frames | 2.83 s | 2.66 s | 2.73 s |
  | Title, 60 frames | 1.92 s | 1.89 s | 1.91 s |

- **Who removes entries.** Only `Memory` can write to its bytes, and it does this in two functions. `store` removes the entries of its words. `slice_mut` removes the entries of its range before it gives the bytes. All CPUs, DMA channels, devices, KIRK, the graphics engine and the renderer write through these two. A load of a state and the exchange of the main RAM remove all entries and all places. A new function that changes the bytes must also do this.
- **Addresses.** An entry belongs to a physical address. A write through one segment thus changes the code for all segments. The permission of user mode is examined in each step, as usual.
- **Other memories.** Code in the scratchpad, the graphics memory, the shared RAM and the boot ROM has no entries. The local RAM of the Media Engine also has none.
- **The Media Engine.** It uses the same entries, because it runs its code from the main RAM. In the title and the mission of a [real game](speed.md#conditions), this was all of its code. `FastMemory` gives the fast part the memory as each CPU sees it. The Media Engine has no VFPU, so the fast part leaves these instructions to `Cpu::step`.
- **One page at a time.** The fast part keeps the place of the [page that runs](#the-page-of-a-run).
- **Memory of the host.** Each instruction needs 8 bytes. All 8,192 pages of the main RAM can have a place, thus the maximum is 64 MiB. The machine only reserves these addresses at the start. The host gives the memory of a page at the first use of its code, so a small program needs little. Thus a step never moves the entries.
- **No page replaces a different one.** An earlier version kept only 512 pages. A real game uses more code than this in a part of its mission, and the emulator then decoded the same pages again and again.
- **Cost of a store.** Each store into the main RAM looks into the table of the pages. It writes 8 bytes more if its page has code.
- **Saved states.** The entries are not in them. A loaded machine decodes its code again.
- **Speed.** 199 frames of the start animation of 2.50 need 3.86 s of CPU time with it, and 4.72 s without it. These are the means of 6 runs in the profile `fast`, and they contain the renderer.
- **Reference.** `Machine::step` never uses the entries, and neither does a debug build with `Machine::check_events` on.
- **Test.** `crates/psp-core/tests/decoded_code/` runs each program with `Machine::run` and with single steps, and compares the two. It changes code in each way that is above.

### The page of a run

Most instructions come from the same page as the one before. Thus `CodePage` in `cpu/code_page.rs` keeps the address of this page and the number of its first entry. For the same page, the fast part does not translate the address and does not look into the table of the pages.

- **A different page.** `CodePage::find` examines the segment, the permission and the alignment, as before. It compares the complete address, so the same page through a different segment is also a different page.
- **Changed code.** A store only empties the entry of its word. The fast part finds an empty entry, and `find` decodes the word again.
- **The place stays.** A page keeps its place until a load of a state or an exchange of the main RAM. None of these occurs in a run of the fast part. Keep this rule.
- **Its life.** It exists only during one run of the fast part, or while a CPU is [open](#two-cpus-in-step). The next run, a DMA channel or a load of a state never finds an old one. It is not in a saved state.

## Saved states

A saved state has all state of the machine between two steps. A new process can continue from it, also after a change of one device. Thus a trial can start directly before a stop. The [format](formats/saved-state.md) is on its own page. The code is `crates/psp-core/src/saved_state/`.

`--save-state FILE STEP` and `--load-state FILE` are the options of the program. The [README](../README.md) shows how to use them.

- **One function for two directions.** Each part has a function that gives its fields to a `Section`. The section saves them or loads them. Thus the two directions always have the same sequence.
- **Connections.** `Machine::new` makes all parts and connects them, and the state only fills the values. A part with more than one handle has one owner, which is its slot on the bus. The other handles save nothing and name the owner with `StateFile::saved_by`. A save fails if the owner has no section.
- **No forgotten state.** The function takes all fields with `let Self { ... } = self` and without `..`. The compiler finds a new field, and `tools/check.sh` finds a field that the function does not use. A field that is not state has `: _` and a comment with the reason.
- **Versions.** Each part has its own section with a version. If the state of a part changes, its version must change. An absent, old or unknown section is an error that names the part. A part can read its old version with explicit code: `StateFile::has_version` tells which one the file has. There is never a silent default.
- **Incorrect files.** The loader makes a new machine or gives an error, and it never causes a panic. Each list has a limit, and each index and enum has a check.
- **Files of the user.** The state has only the SHA-1 of the boot ROM and of the NAND image. A different image is an error. A different boot ROM is an error only while the CPU can read it. After that, the program gives a warning, because we change our boot ROM sometimes.
- **Files for the next run.** The state has the changes to the NAND and the data of syscon. Thus the program refuses `--load-state` with a file of `--nand-changes` or `--syscon-state` that exists. The two options can make a new file for the data of the run.
- **Disc.** The state has the number of sectors and the SHA-1 of sector 16, which is the volume descriptor. A load needs the same disc. A state without a disc refuses `--disc`. If `--remove-disc` kept the disc outside at the save, the load needs the same option. The hash of a complete disc is slow, so a load cannot find a change in a different sector.
- **Memory Stick.** The state has the number of sectors and an identity that the storage gives. For an image file, this is the SHA-1 of sector 0 and of the changed sectors. Thus a load needs the same changes, and it can use the same file with changes. If the image itself changed after sector 0, a load cannot find this.
- **Two CPUs.** The names of the parts of the Media Engine start with `Media Engine`. The two buses have devices of the same type.
- **Video.** The state has the [bytes of the last pictures](hardware/video-decoder.md#saved-state-of-a-video), and not the state of the decoder.
- **What is not state.** The option `--video-never-ready`, the keys, the image of the NAND, the disc, the window and the objects of the GPU are not in the file. The seed of the KIRK hardware is the same in each run, but the state has the last random number. We do not emulate the caches.
- **Renderer.** `Device::write_back` puts the pixels of the GPU into the memory before a save. If the GPU still has pixels, the save fails. The next draw then reads them again. This can change the pictures of the run after the save, so a comparison needs a run with the same write.
- **Steps and frames.** All steps and frames count from the start of the machine. After a load in the middle of a frame, the first frame is shorter. Thus the frames end at the same steps, and `--press` and the names of the pictures stay correct.
- **Buttons and stick.** The state has them, but the program replaces them at the load with the input of the new run.
- **Position.** A save is only between two steps. A step that stops is not complete, so save before it.

**Speed.** A state of the memories has 37 MB, and its SHA-1 needs 0.16 s in a release build.

**Other possibilities.** `serde` is a dependency. A function for each direction is easy to write, but the two can become different.

## Files during the run

A run with `--window` can be the game of a user, and the computer can stop at each moment. Thus the program writes the files of [`--nand-changes`](formats/nand-changes.md), [`--syscon-state`](formats/syscon-state.md) and [`--memory-stick-changes`](formats/stick-image.md) also before the end of the run. The code is `crates/psp/src/live_file.rs` and `crates/psp/src/next_run.rs`.

- **When.** The NAND, syscon and the image of the stick each count their writes. At the end of each frame, the program compares the counts. It writes the file of a device after 120 frames with no new write, which are 2 seconds of the console.
- **A long copy.** If the firmware writes with no pause, the program writes the file 1800 frames after the first write, which are 30 seconds. The file system in this file can be in the middle of a change. The next file corrects this.
- **The clock.** The clock of syscon always runs, and this is not a write. Thus the clock in the file is from the last write to syscon. `--add-closed-time` adds the missing time, because the file has the time of the host.
- **After a load on the menu bar**, the program writes all files again.
- **A stop during the write.** The program writes a new file and then replaces the old one. Thus there is always one complete file.
- **Errors.** The run continues, and the old file stays. The bar and the terminal show the error. The program tries again after 120 frames, and shows only a different error or an error after a correct write.
- **The machine does not see this.** The counts are not in a saved state, and the frames are frames of the console. Without `--window`, the program writes the files only at the end.

**The run waits for the write.** These are the times for the changes of a stick, from a build with the profile `fast` on a busy computer:

| Changes | Complete write | Only a copy in the memory |
|---|---|---|
| 0.6 MB, a game with its saved data | 7 to 13 ms | 0.06 ms |
| 1 MB | 12 to 18 ms | 0.3 ms |
| 10 MB | 88 to 135 ms | 1.8 ms |
| 100 MB | 810 to 822 ms | 17 ms |

**Other possibility.** A second thread can write the files. The run then waits only for the copy. The machine does not see this thread, and the end of the program waits for it. This is a new type of part in the program, and a stick with 100 MB of changes is rare. It is the possible next step if a user has such a stick.

## Sectors that the guest read

The option `--show-reads` shows at the end which sectors of the disc and of the Memory Stick the guest read. For example, the [feature suite](feature-suite.md#refusal) uses it to see if a firmware read a complete program.

- The image of each medium has one bit for each sector. The text shows the ranges in their sequence, and not in the sequence of the reads.
- A read that failed does not count. The reads of the emulator itself do not count, for example for the hash of the changes.
- A saved state does not have the bits. After a load, the text shows only the reads after the load.
- `Load` on the menu bar keeps the bits of the same run.

## Sleep

This section is about the sleep. The [power-off](#power-off) uses the same code.

The firmware saves its data to the main RAM and sends command [`0x36`](hardware/syscon.md#sleep) to syscon. Syscon then switches the power of the other parts off. A new press of the power switch ends the sleep, and the CPU starts at the boot ROM. The code is `crates/psp-core/src/machine/power.rs`.

- **What keeps its data.** The main RAM, syscon, the pages of the NAND, the disc and the sectors of the Memory Stick.
- **What loses its data.** All other parts: the two CPUs, the other memories and all devices. The machine makes them again with `Machine::with_parts`, which also makes the first machine. Their data is then as at a cold start. For the contents of the memories, this is a `guess`.
- **No forgotten part.** A new part loses its data without extra code. `Kept` in `machine/parts.rs` has the parts that the machine does not make again, because they contain the image of the user, the keys or the GPU. Each of them has a function that removes its data, usually `lose_power`. The compiler finds a new field of `Kept` in it.
- **When.** The power goes off after the instruction that sends the command. The program does not get the answer. This is a `guess` that no program needs it.
- **Steps and frames.** The step count and the clock of syscon continue during the sleep, but no CPU does an instruction. Thus frame numbers, `--press`, `--pictures` and `--save-state` keep their meaning. There is no picture, because the scanout is off. `Machine::skip_idle` does the steps of a sleep in large jumps.
- **Saved states.** A state from the sleep loads as each other state. The new run can end the sleep with `--press power`. A state from after a sleep can have a different boot ROM than the new run. If the machine then sleeps again, it starts with the boot ROM of the new run.
- **Report.** The debug text stays. The warnings of a replaced part stay with the text `before a loss of the power`.
- **Test.** `crates/psp-core/tests/sleep/` compares each section of the saved state after a sleep with the one of a new machine. Only the main RAM and syscon can be different there. Other tests examine the data that must stay.

**Other possibility.** Each `Device` can have a function that removes its data. This is more code, and a new field can be forgotten.

## Power-off

After a long press of the power switch, the firmware sends command [`0x35`](hardware/syscon.md#power-off) to syscon. The machine then does the same as for a [sleep](#sleep), with these differences:

- **The main RAM loses its data too.** The next start is a cold start.
- **Syscon keeps only `KeptState`.** This is also the data of the [syscon state file](formats/syscon-state.md). `Port::lose_power` removes everything and then restores a `KeptState`, so a start in the same run is equal to a start in the next run. A test compares the two.
- **The run continues.** `Machine::power()` tells if the console is on, asleep or off. The program prints `the console is off` one time for each power-off. A new press of the power switch starts the console again.

**Other possibility.** The run can end at the power-off. Then the window closes, and a press cannot start the console.

## Reset by syscon

Command [`0x32`](hardware/syscon.md#reset-of-the-main-chip) with bit 0 resets the main chip. The machine uses the code of the [sleep](#sleep), with these differences:

- **The parts outside the main chip keep their power.** These are syscon, the Memory Stick and the UMD drive. `Kept::reset_main_chip` in `machine/parts.rs` changes only the main chip. `Kept::lose_power` does this and then removes the data of the other parts.
- **The main RAM stays, and the CPU starts immediately.** No press of a switch is necessary.
- **The changes of the NAND and of the stick stay.** The program saves them to their files as in each other frame.
- **Report.** The run continues, and the reset gives a warning. The warnings of the replaced parts have the text `before a loss of the power`, also after a reset.

## Second CPU

The module is `crates/psp-core/src/media_engine/`. [media-engine.md](hardware/media-engine.md) has the facts.

- **One type for the two CPUs.** `Cpu::new` gets a `Processor`. It selects the value of coprocessor register 22, and it tells if there is a VFPU.
- **A trait for the memory.** `Cpu::step` takes a generic `impl Access`, with the functions that read and write. The compiler makes one version for each CPU, so the main CPU does not become slower.
- **`MediaEngine`.** This struct has a `Cpu` and a private `Bus` with the local RAM and the private devices. For each step, it makes a `View` from the private `Bus` and the shared one. The view examines the private `Bus` first, and sends all other accesses to the shared one.
- **Steps.** `Machine::step` runs the instructions of the main CPU for one [tick](#ticks), then the ones of the Media Engine, and then moves the time. The sequence is fixed, so each run gives the same result. The Media Engine does no step if it is in reset or has no clock.
- **Reset.** `SystemRegisters` tells if the Media Engine runs: reset bit 2 is 0 and clock bit 0 is 1. A reset makes a new `Cpu`, which starts at `0x1FC00000`. The local RAM and the private registers keep their contents, which is a `guess`.
- **Interrupts.** A write of 1 to `0x1C100044` of `Bus` sets line 31 of the Media Engine. The same write in the view sets line 31 of the main CPU. The semaphore also needs to know which CPU writes.
- **Faults.** A fault of the Media Engine stops the machine, and the message names the CPU.

The [VME](hardware/vme.md) decodes the sound. The video unit gives the pictures to a [decoder of the host](hardware/video-decoder.md#decoder-of-the-host). Command `0x1D` of the DMA at the start of the 1.50 program does no run and gives a warning. A use that we do not know stops the machine.

**Speed.** While the Media Engine has no clock or is in reset, it has no cost that we can measure: 5.40 to 5.58 s with it, and 5.55 to 5.70 s without it, for the first 74,414,993 steps of 1.50. We did not measure a decoder.

**Other possibility.** `Bus` can keep a flag that tells which CPU uses it. This needs less code, but each access of the main CPU must examine the flag, and a wrong flag is difficult to find.

## Video library

`psp` decodes the pictures of a video with the library [`rust_h264`](https://crates.io/crates/rust_h264), version 0.6.1. The owner selected it on 2026-12-25. The file `video_library.rs` connects it to the [video unit](hardware/video-decoder.md#decoder-of-the-host).

- **Reason.** H.264 is a large standard, and the video unit of the console makes complete pictures from it. A library that exists has more tests than a new decoder of our own.
- **One picture at a time.** The library gives a picture when the next one starts. Thus we call its function `flush` after each picture. The older pictures stay in the library.
- **Panics.** The library has approximately 40 places that can panic. `catch_unwind` keeps the emulator safe. After a panic, we make a new decoder, and the unit gives it the older pictures again.
- **Other possibilities.** FFmpeg has more users and tests, but it needs a C library on each computer, `unsafe` code and the rules of the LGPL.

**Trials.** We decoded a video with 643 pictures of 480 x 272 pixels. All bytes were equal to those of FFmpeg 7.1. One picture needed 1.2 ms (median) and 8.3 ms at most. In 27,000 trials with damaged data, there was no panic.

**Weak points.**

- The library often gives no error for damaged data. In a trial, one changed bit gave a different picture without an error in 68 % of the cases. The library has no other sign for this. The video unit of a console can behave differently. `guess`
- If a stream ends too early, the rest of the picture can be incorrect without an error.
- A picture that repeats an absent older one is black, without an error. Thus the unit refuses each picture before the first key picture.
- If a stream hides a part of its pictures, the library gives a smaller picture. The size is then different, and the machine stops.

**Tests.** They make a small stream from pixels without compression. FFmpeg gives the same two pictures for it.

## Renderer

The renderer is in `crates/psp/src/renderer`. It implements the trait [`Renderer`](hardware/graphics-engine.md#renderer). It is not complete. The program gives it to the machine at the start. If the host has no GPU that SDL can use, the program shows a warning, and the first draw stops the machine.

It draws all primitives and curved surfaces, in through mode and with the transformation. The transformation has light, fog and bones. Smooth lines, culling, the scissor area, the write mask, the pixel tests, blending, dithering, the logic operations and clear mode operate. All other states are a fault. Examples are the culling of a curved surface and the smooth edges of a triangle.

- `target.rs` reads a color buffer from the memory into an image, and writes it back. The image has 8 bits for each color. A pixel that no draw changed gets its exact bits back. A drawn pixel loses the low bits that its format does not have.
- The image has the width of the stride, because a line of the buffer has this length in the memory. Its height comes from the drawing area. The renderer reads and writes the last line only to the end of this area, because the buffer can end there.
- `depth_target.rs` does the same for the depth buffer. Its image has 16 bits, so each depth keeps its value. It has the size of the color image, and only the draws that use the depth read it.
- `kept_targets.rs` keeps the last color buffers and depth buffers on the GPU. See [Kept targets](#kept-targets).
- `texture` reads all texture formats from the memory and changes them into 8 bits for each color. It does not use the GPU, so its tests are fast.
- `sampling.rs` gives a texture and its settings to the shader `texture.glsl`. The shader reads single texels and calculates with integers. Thus each GPU gives the same result, and the filter of the host has no effect. `reciprocals.rs` gives it the table of 1 / Q from `reciprocal.glsl` in a uniform buffer. On a software GPU, a draw with a texture needs approximately 25 % less CPU time than with a constant table in the shader.
- One image has all levels of a texture, one below the other. The levels of a PSP texture can have sizes that the levels of a host image cannot have.
- `switches.rs` reads the state and finds the parts that the renderer does not know.
- `shapes.rs` changes each primitive into triangles. It also gives them the color for flat shading, because GPUs use different vertices for it.
- `lines.rs` changes a point into a square, and a line into two triangles that are a little larger than it. The shader `lines.glsl` then finds the exact pixels with integers. For a triangle, `spans.glsl` finds the pixel that gives the [level of a texture](hardware/graphics-engine.md#texture-levels). The lines of the host are not the same on all GPUs.
- `bands.rs` operates when the drawing area is wider than the [stride](hardware/graphics-engine.md#buffers). It divides the area into bands that are as wide as the stride. The renderer draws each shape one time for each band, and the last band comes first. The viewport moves the band to its place in the image, and `place.glsl` gives the place on the screen.
- `shape.vert` reads the three corners of its triangle from the buffer. `plane.glsl` calculates the start and the changes of the [colors](hardware/graphics-engine.md#smooth-colors), of the [texture coordinates](hardware/graphics-engine.md#texture-coordinates-of-a-pixel) and of the [depth](hardware/graphics-engine.md#depth-of-a-pixel) with integers. `pixel.frag` adds the changes, and it writes the depth. Thus each GPU gives the same pixels. All three vertices do the same calculation, because a vertex shader cannot give its result to a different vertex.
- `pipeline.rs` keeps one GPU pipeline for each set of write masks, culling, depth rules and addition of colors. See [Shared pipelines](#shared-pipelines).
- The viewport always has 1024 x 1024 pixels. Thus the positions of the PSP have no rounding errors, and the scissor area limits the pixels.

### Front and back

The renderer has two parts, so that they can operate in different threads.

| Part | Work |
|---|---|
| `front.rs` | Knows the state and the memory of the PSP. It examines each draw, finds all faults and reads the textures and the buffers. It does not use the GPU |
| `back.rs` | Has all objects of the GPU. It does the orders and does not know the PSP |
| `order.rs` | The orders from the front to the back |

- **An order has no reference to the memory of the PSP.** It has a copy of all bytes that it needs, so the back can do it later. The guest can change the memory immediately after the draw.
- **Only the front has the rules for the [kept targets](#kept-targets).** It gives a number to each image, and `target_list.rs` tells which images it must add, take or select. Thus the two parts cannot disagree.
- **The front waits for only one order:** `take_target`, which gives the pixels for the memory. All other orders have no answer.
- **A fault of the PSP program comes from the front**, at the same draw as before. Only an error of the GPU comes from the back.

`GpuRenderer` has the two parts in one thread. It does each order immediately.

### Renderer in two threads

`RemoteRenderer` has the front, and `RemoteBack` has the back. `remote.rs` puts the orders into messages for the other thread.

- **The guest cannot see the threads.** The memory of the PSP changes only in the thread of the emulator, and only after an answer. The tests compare the bytes of the memory with those of `GpuRenderer`, with different delays in the two threads.
- **A message has 32 orders or a little more than 4 MB**, because each message can wake the other thread. We selected the numbers ourselves. A read of pixels and a new picture send the waiting orders immediately.
- **An error of the GPU** goes to the terminal. The back then does no more work, and the front stops the machine at its next message or answer. This can be some draws later than with one thread. The step of the stop depends on the time of the host, so it can be different in each run. The files that the program then keeps can also be different.
- **The end of one thread** closes the queue, so the other thread gets an error and does not wait without an end.

### Threads of the program

The console runs in its own thread. The main thread is a service for it, because SDL needs the main thread for the window and the events.

| Thread | Work |
|---|---|
| Emulator | Makes the machine and runs it. It has the front of the renderer, the files of the user, the saves and the speed limit |
| Main thread (`service/main_thread.rs`) | Has SDL, the device of the GPU, the backs of the renderers, the window, the menu bar, the sound and the controllers |

`service/link.rs` is the connection. One [queue](#queue-of-the-renderer) has all messages, so a picture always comes after the draws before it. The memory of the PSP and the machine never go to the main thread.

- **Input.** The main thread reads the events each 8 ms, also between two messages, and after each picture. The emulator takes the input at the end of its frame. A short press in a slow frame is not lost.
- **Menu bar.** The main thread shows the last picture again if the menu changes. Thus the bar reacts also if the emulator is slow. A long call of the GPU still stops it.
- **Speed limit.** The emulator waits after it sent its frame, so the GPU can draw at the same time. A maximum of one frame is not shown yet.
- **End.** If the user closes the window, it goes away immediately. The emulator completes its frame and writes the files. SIGINT and SIGTERM do the same without a window.
- **Load of a state.** The new machine gets its own renderer with a number. The old one ends after that.
- **[Reset by syscon](#reset-by-syscon) and [sleep](#sleep).** The renderer and its connection stay. The machine first reads all pixels back, and this also empties the queue. The test `reset.rs` compares the pictures and the state with `--one-thread`.
- **An error of the window** ends the run after the present frame. If it comes after the last frame, the program gives it at its end.
- **One thread.** The option `--one-thread` does all work in the main thread. The result must be the same. Use it to find out if an error comes from the threads. `--measure-windows` always uses one thread.

### A GPU that does not answer

SDL changes SIGINT and SIGTERM into an event, and only the main thread can read it. If this thread waits for the GPU, no part of the program sees the signal. This was the same before the console had its own thread.

- **Warning.** If the emulator waits and the main thread completes nothing in 20 seconds, the emulator shows one warning for this wait. Then it continues to wait. `long_wait.rs` does this.
- **Completed work.** Each received message and each completed order of the renderer is progress, so a slow GPU with much work gives no warning. In a start of 1.50 with the software driver and without its cache for shaders, one wait needed 7.3 seconds. With three other starts at the same time, it needed up to 9.6 seconds.
- **The time.** The longest order in these waits needed between 5.3 and 7.0 seconds. Almost all of it was one wait for the first compute programs, and the program sees no progress in such a wait. The cause is the compilation of the shaders: with an empty cache this wait needed 5.6 seconds, and with a filled cache less than 0.2 seconds. Thus the time is almost three times longer. If one order needs more than 20 seconds, the warning can still be false.
- **No automatic end.** A debugger or a slow start of a GPU driver can give the same delay, and the program must not end in the middle of a game.
- **`Ctrl+\`** sends SIGQUIT, which SDL does not catch. It ends the program immediately and without a save.
- **Usual end.** The changes of the NAND and of the Memory Stick and the state of syscon do not need the GPU. The program writes them first, before the last picture, which can need it. There is no state for the menu at the end, because only the item "Save" writes it.
- **Limit of the usual end.** The emulator must complete its last frame before it writes these files. If the main thread does not answer in this frame, the program does not write them.

### Queue of the renderer

`bounded_queue.rs` is the queue between the two threads. It has a limit for the number of items and one for their bytes, so the memory does not grow if the GPU is slow. The sender then waits for space.

- An item that is larger than the limit for the bytes waits until the queue is empty. Thus each item can go through the queue.
- A thread that waits uses no CPU time. The receiver gives a maximum time, so that it can also do other work.

### Shared pipelines

The software driver needs approximately 87 ms to make one pipeline, and a draw with its wait needs approximately 5 ms. Thus renderers of the same device can share their pipelines, as they share the compute programs. The emulator has one renderer, so this is only of use to the tests.

- **Contents.** A pipeline contains the two shaders and the settings of its `Key`, and no data of a draw. If a setting is absent from the key, a later draw gets the wrong pipeline.
- **Owners.** Each clone of `Pipelines` is an owner of the same `Rc<RefCell<...>>`. The last owner releases the pipelines. SDL keeps a pipeline until the GPU does not use it.
- **The device.** The renderer has the device as its last field, so the device is there when the renderer releases its parts. A pipeline does not keep the device. If an owner continues after the end of the device, as the shared programs of a test do, the release does nothing. `sdl3` examines this.

### Threads and the GPU device

**Each thread that uses the GPU, except the main thread, must end before the program releases the last device.** The emulator uses the GPU only in its main thread, so it obeys this rule.

- **The cause is in a driver** (`inferred`, from our trials). `libvulkan_virtio.so` of Mesa 25.0.7 leaves a cleanup function for each thread that used it. SDL unloads the driver with the last device. If such a thread ends later, the C library calls a function that is no longer in the memory, and the program ends with SIGSEGV.
- **Our code is not the cause.** A small C program with only SDL has the same fault in a second thread. It does not have the fault in the main thread, or if the driver stays loaded.
- **Only a test program on the real GPU has this fault now**, after all its work. Rust runs each test in its own thread. The usual tests use llvmpipe, which does not have the fault.
- We did not examine other drivers.

### Decoded textures

`decoded_textures.rs` keeps the decoded textures for the next draws, as images on the GPU. It is a cache of the host, and it has no effect on the pixels. It is not the [texture cache](hardware/graphics-engine.md#texture-cache) of the GE, which we do not emulate.

- A draw uses a kept texture only if all bytes of its levels are the same. The palette and all settings that change the decoded colors must also be the same. The comparison does not use an address, a flush or a hash. Thus a draw cannot get old colors.
- The limit is 64 MiB for the bytes, the palettes and the images. A removed image stays on the GPU until its waiting draws are complete. The texture with the oldest use goes away first.
- One level has a maximum of 512 x 512 texels, which is 1 MiB after the decoding. Its bytes can need 4 MiB, because the stride can be larger than the width. The 8 levels of the largest texture thus need less than 41 MiB, so the limit permits each texture. We selected 64 MiB without a measurement of games with many textures.
- We measured a page of a game with 221 textured draws and 11 different textures. On a software GPU, a frame needed 233 ms of CPU time without the cache, and 130 ms with it. The comparison needs approximately 0.5 ms of this.
- The cache is not state of the machine, so a saved state does not contain it.
- `GpuRenderer::decoded_textures` counts the textures that the renderer decoded.

### Draws of a pixel

The option `--watch-pixel X Y FRAME` shows each draw that changes one pixel in one frame. It is for a wrong pixel. Use it with `--load-state`, so that the run is short.

- `draw_watch.rs` has a renderer that gives all work to the usual renderer. The program makes it only with this option. Thus a run without the option has no more work.
- In `FRAME`, it writes the pixels back before and after each draw, and `pixel_watch.rs` compares the bytes of the pixel. In the other frames, it only gives the work to the usual renderer.
- X and Y are the position in the color buffer of each draw. A frame usually has draws to more than one buffer, so the text has the address of the buffer.
- Usually, a program draws a picture one frame or more before the screen shows it. Thus try the frames before the frame of the wrong picture.
- The text comes at the end of the run, also if the machine stopped. There is also a text if no draw changed the pixel, if there was no draw, or if the frame did not run.
- After a load on the menu bar, a second run of `FRAME` replaces the result.

**Limits.** A write after each draw changes the groups of [waiting draws](#waiting-draws), so a fault of the groups does not occur in `FRAME`. Compare the picture of the run with a picture without the option. If only the picture without the option is wrong, the fault is in the groups. The option does not show a change by a copy or by the CPU.

### Pictures of draws

The option `--draw-pictures FOLDER FRAME` writes the color buffer to a PPM file after each draw of one frame. It is for a fault with no known pixel. The code is `draw_pictures.rs`, and the limits of [Draws of a pixel](#draws-of-a-pixel) are also for this option.

- The name of the file has the number of the draw, which is the same as for `--watch-pixel`. You can use the two options together.
- A draw that did not change the buffer has no file. A change of only the alpha gives a file with the same colors.
- The picture is as wide as the stride, and it has 272 lines or more. For a small buffer, it also shows the memory after the buffer.
- The program writes a maximum of 500 files, which is approximately 200 MB. It does not replace a file. After an error, it writes no more files, and the run continues.
- The pictures show the firmware or the game, so do not commit them.

### Transformation

Compute shaders on the GPU calculate the positions. The GE removes a full triangle if one corner is outside the screen, and a usual vertex shader sees only one corner.

1. `bones.comp` moves the vertices and the control points with their bones. It only runs if a draw has weights.
2. `surface.comp` calculates the vertices of a curved surface and their normals from its control points. `curve.rs` gives it the locations along U and V. The shader mixes the points with integers, as the GE does.
3. `transform.comp` calculates the clip coordinates, the colors, the fog and the texture coordinates of each vertex. `light.glsl` has the light, and `light.rs` gives it the lights that are on. An environment texture uses the normal and the directions to two lights.
4. `clip.comp` clips each shape and calculates the screen coordinates. It writes two triangles for each one, also for a point, a line or a rectangle. With fog, a rectangle is two shapes. A triangle that does not exist has no area. After the last vertex, the same buffer has X and Y of each corner again, for the [read of the positions](#positions-from-the-gpu).

**One call for all draws.** Each call of a compute shader has a cost, also for few vertices. Thus steps 3 and 4 have one call each for all [waiting draws](#waiting-draws). A buffer has the settings of each draw, so a draw does not see the settings of a later one. For the vertices, a second buffer has the draw and the first vertex of each group of 64. A group has only one draw. For the shapes, each entry of the list has its draw. A shader thus uses 4 storage buffers or less, and each Vulkan driver permits [this number](https://docs.vulkan.org/spec/latest/chapters/limits.html) (`documented`). Steps 1 and 2 are not frequent, and they have one call for each draw that needs them.

The CPU makes only the list of the corners of each triangle. The vertex shader `shape.vert` and `pixel.frag` then draw the result. W is 1 there, so all values change in a linear way on the screen. The shaders divide the texture coordinates by W, and `pixel.frag` divides S and T by Q.

Curved surfaces in through mode also use steps 2 to 4. Then `transform.comp` changes no values, and `clip.comp` only rounds the positions. The CPU makes the triangles of all other draws in through mode.

The results have the same buffer as those triangles, so the draws can share render passes. The shaders use the keyword `precise`. Thus the tests can compare all pixels with the [reference](testing.md#calculations-on-the-gpu) without a tolerance.

### Waiting draws

A render pass and a small upload have a high cost, so the renderer collects the draws. It reads the vertices, the texture and the state of a draw immediately. `passes.rs` then draws all waiting draws with one vertex buffer. It uses one command buffer, or two if it must [read positions](#positions-from-the-gpu).

The waiting draws go to the GPU in these conditions:

- A different part needs the pixels in the memory. See [Closed graphics memory](#closed-graphics-memory).
- A draw needs a buffer that the GPU does not have.
- 16,384 draws wait.
- With one more draw, the different textures of the waiting draws have more than 64 MiB on the GPU. A texture that many draws use counts one time. One texture can be larger than the limit.
- With one more draw, a buffer for the points, the vertices or the results has more than 128 MiB. Each Vulkan driver permits a storage buffer of [this size](https://docs.vulkan.org/spec/latest/chapters/limits.html) (`documented`). A draw that is larger is a fault.

These limits also keep a call below the maximum of 65,535 groups (`documented`, same page). A vertex has 64 bytes, so 128 MiB have 32,768 full groups. The 16,384 draws add a maximum of one group each, so a call has 49,152 groups or less.

We selected 64 MiB ourselves. The largest measured values are 3,488 waiting draws and 6.0 MB of textures, in a mission of a real game. See [Speed](speed.md#more-waiting-draws).

Draws after each other share a render pass. `GpuRenderer::render_passes` counts the passes, and the next section tells when a new one starts.

### Kept buffers

The renderer keeps its buffers and uses them again. A new buffer had the largest cost for each frame with a GPU in a virtual machine. See the [measured gain](speed.md#kept-buffers).

- **Each purpose has its own buffer**, because one group of draws uses many of them together. `geometry/buffers.rs` has those of the compute shaders.
- **All textures share one upload buffer.** Each decoded texture still has a new image, because the draws use it for a longer time.
- **A buffer has a power of two as its size**, and a minimum of 4 KiB. The renderer replaces it only if the data is larger.
- **A buffer with more than 16 MiB does not stay.** It is only for one use. We selected this limit ourselves. The largest measured buffer has 8 MiB, and all kept buffers together have 32 MiB. These values are from the mission, without the memory that SDL makes for `cycle`.
- **The GPU can still need the old data.** SDL has the parameter `cycle` for this (`documented`, [SDL_gpu](https://wiki.libsdl.org/SDL3/CategoryGPU)). SDL then uses different memory, and it makes new memory only if none is free. Thus the renderer has no code of its own for this.
- **The buffers for downloads do not need `cycle`**, because each download waits for the GPU.
- **The outputs of the compute shaders also do not need it.** The renderer submits each command buffer before it records the next one, and the GPU does them in this sequence.

`GpuRenderer::new_buffers` counts the buffers that the renderer makes. It does not count the memory that SDL makes for `cycle`.

### Kept targets

A target is a color buffer or a depth buffer that the renderer has on the GPU. `target_list.rs` has the rules and `kept_targets.rs` has the images. The renderer keeps 8 of each kind. We selected this number ourselves. Many programs draw into two color buffers and use one depth buffer for both, so a change of the color buffer needs no write-back.

- **Two targets have no common byte.** If a draw needs a buffer that has a common byte with a different target, that target first goes to the memory. This is also the rule for the same address with a different format, a different stride or more lines.
- **The colors and the depths of one draw are the exception.** They go to the memory together, the colors first and the depths last. If a later draw uses only one of them, the two go to the memory before it.
- **The two images of a draw have the same size.** A depth buffer with a different size goes to the memory, and the renderer reads it again.
- **A write-back removes the target from the GPU**, also for a read. The next draw reads the buffer again, because the CPU could have changed it.
- **At the limit, the target with the oldest use goes to the memory.**
- **The rules do not use the GPU.** `target_list.rs` gives each image a number, and tells the steps before a draw: write an image to the memory, read a new one, and select the images. Thus the tests of the rules need no GPU.
- **The waiting draws use the last targets.** The GPU gets them before a change of the targets, or if a write-back needs their pixels. A write-back of a different target does not change them.

A target has complete lines from its first to its last pixel. The bytes between two lines of a depth buffer are in its area, but the target does not have them. A write there opens the area first, so the next draw reads the new bytes.

`GpuRenderer::target_uploads` and `target_write_backs` count the targets that go to the GPU and to the memory. `Memory::openings` counts the areas that an access opened.

### Closed graphics memory

A write-back needs a wait for the GPU, but often nothing reads the pixels. Thus a part with newer data can close the graphics memory. `closed_memory.rs` then keeps the old bytes and the areas that the part has. The memory has no bytes for these addresses.

- Each area is the addresses from the first byte to the last one of a buffer. Two areas never have a common byte: if two buffers have one, the areas become one area.
- An access to an area opens this area only. The part writes its data back, and then the access occurs. Also after a read, the area is with the memory.
- An access to more than one area gets the bytes of all of them.
- An access beside the areas gets the old bytes, or changes them, without a write-back.
- The part gets a memory with only the area. Thus an error in it is a fault, and it does not change other bytes.
- This is the same for the CPU, for each device and for the picture. An access goes through `Memory`, so a device cannot get old bytes, and it needs no code for this.
- The usual path of the CPU does not find the region, so it has no new test. Only the slow path examines the closed memory. While one area stays closed, all accesses to the graphics memory use the slow path.
- An access through a [different range](hardware/graphics-memory.md#second-range) of the graphics memory uses the slow path too. It changes the address to that of the first range, and then opens the area there.
- "Closed" is not state of the console. A save opens the full memory first.
- The part has newer data only for the graphics memory, because the GE [draws only there](hardware/graphics-engine.md#buffers).
- **A write-back that fails** has lost the pixels, and the memory has the old ones. `pixels.rs` keeps this error and gives it to each later write-back and draw. Thus no later save can succeed with old pixels. Only a load of a state helps, because it makes a new renderer.

These accesses open an area:

| Access | Areas |
|---|---|
| CPU, Media Engine, DMA, other devices and the picture | Those with a common byte |
| Copy of the GE | Those of the source and of the destination |
| Texture, palette, vertices, indices and commands | Those with a common byte |
| Saved state, power off, fast stalls and the watch of the draws | All |
| Reset of the GE | None |

The graphics engine closes the memory after each run of its list, also at a stall. It opens the memory for itself before the next run, without a write-back. Thus the renderer continues with its images if nothing read the pixels. With [fast stalls](hardware/graphics-engine.md#fast-stalls), the engine does not close the memory. `pixels.rs` has the renderer and the areas that it changed.

These are the times of complete runs with the software driver and no window (`inferred`). Each number is the mean of three runs, with a load of 1.4 to 6.4.

| Run | Part | Write-back at each stall | Closed memory |
|---|---|---|---|
| Setup and menu of 1.50, 700 frames | Time of the run | 44.9 s | 12.9 s |
| Setup and menu of 1.50, 700 frames | Time of the CPU | 69.7 s | 28.5 s |
| Start of a mission of a game | Time of the run | 30.6 s | 25.4 s |
| Start of a mission of a game | Time of the CPU | 52.0 s | 54.6 s |

The time of the CPU includes the threads of the driver. It is longer in the mission, but the work is the same: the number of draws, write-backs and page faults does not change. The emulator and the driver now operate at the same time, and this is probably the reason (`inferred`). On one core of the host, the two programs need almost the same time of the CPU: 23.5 s and 23.8 s, without more threads for the driver.

**The window as a reader.** The renderer of SDL gets each picture from the memory, so each picture needs a write-back. In a game, 64 % of the write-backs of the colors had only the screen as a reader, and the CPU also read the other 36 % (`inferred`, from a count in one scene). A window of the GPU does not need the 64 %, because it uses the [screen image](#screen-image).

### Screen image

A picture for a window does not need the memory if the GPU has it. `Machine::show_picture` asks the renderer to show the present picture. The renderer then copies the color buffer into the screen image (`screen_image.rs`), which has 480 x 272 pixels. The answer `false` means that nothing changed, and the picture must come from `Machine::picture`. Only a [window of the GPU](#window) uses this.

`psp-core` does not know the screen image. It gives an address, a stride and a format to `Renderer::show`, and it gets an answer.

| Part | When it says `false` |
|---|---|
| `Machine` | The scanout is off |
| `Memory` | The graphics memory is not closed. It then has all pixels, or a list waits with [fast stalls](hardware/graphics-engine.md#fast-stalls) and the CPU could have changed them |
| `pixels.rs` | No area of the renderer has the complete picture. This is also the answer after an access of the CPU |
| `GpuRenderer` | No color buffer has the same address, stride and format, and all lines of the picture. A line of the picture has more pixels than the stride. A depth buffer has a common byte with the picture |

- **No write-back.** The buffer stays on the GPU, so the next draw needs no upload. The renderer does not wait for the GPU.
- **Waiting draws.** The GPU gets them only if they change this buffer. The sequence of the last uses does not change, because the waiting draws use the last targets.
- **Same colors.** The [pixel shader](#pixel-shader) rounds each color to the format of the buffer. Thus the copy has the red, green and blue that the memory gives. Its alpha is not that of the picture and has no meaning.
- **One image for a run.** `Gpu` in `graphics.rs` keeps it, so it stays after a load of a state. It is not state of the console.
- **Other readers.** `--picture`, `--pictures`, a saved state and the captures of the window read the memory as before.

### Shared passes

A copy of the [old colors](#old-colors) is not possible in a render pass. Thus `sharing.rs` finds the groups that can have one pass and one copy. A group starts a new pass in these conditions:

- It reads the old colors, and it has a pixel in common with a group before it in the pass. The group before it can also be one that reads no old colors.
- Only one of the two draws uses the depth buffer, because a pass always has the same images.

These rules are also for groups of one draw. A depth test, a stencil test or a write mask can keep a pixel, but the search does not examine this. Then there can be a pass that is not necessary, and the pixels are correct.

- The search uses the triangles and the tiles of `groups.rs`. It also uses the drawing area of each group, so two shapes in different scissor areas are apart.
- If the CPU does not know the triangles, the group has all pixels of its drawing area. This is also the rule for the parts of a wide area that move to a different line.
- On a page of a game with 224 draws in each frame, 118 passes replace 318. The time of the CPU includes the software driver. It was 131 ms for each frame, and it is now 92 ms. The search needs 0.03 ms of it.
- The copy is the smallest rectangle around all groups of the pass that read the old colors. It can also contain pixels that no shader reads. This has a low cost, because the passes are more expensive than the [copied pixels](#positions-from-the-gpu).

### Repeated settings

Adjacent draws in a pass frequently have the same pipeline and the same images. `pass_settings.rs` remembers the last ones, and the pass gets only those that are different. [The measurement](speed.md#repeated-settings) gives the gain.

- These settings end with the pass, so each pass starts without them.
- The other settings go to the GPU for each draw. Examples are the scissor and the numbers for the shaders.
- `GpuRenderer::pass_settings` counts the settings that the passes get, so a test can find one that is not necessary.

### Times of a frame

These are the mean times for one frame of the console at the start of a mission of a game (`inferred`). A frame has 857 draws and 29,000 vertices. The conditions of the run:

- The software driver of Mesa draws on the CPU of the host, with the release profile and no window. Other programs used the computer, with a load of 1.9 to 3.5.
- The program waited for the GPU after the compute shaders, so that it can measure the two parts. The usual run has no such wait.
- The mean is for 30 frames and two runs. A real GPU can have very different times.

| Part | Many calls | One call |
|---|---|---|
| Compute shaders | 106 ms | 15 ms |
| Render passes and copies | 158 ms | 159 ms |
| Commands for the GPU | 12 ms | 12 ms |
| Full frame | 362 ms | 272 ms |

**A possible later step: a new sequence of the draws.** The software driver needs approximately 84 µs for each render pass, and this frame has approximately 1,300 passes. Two draws without a common pixel can change their sequence, so draws from different places in the list can share a pass. An experiment put each draw into the first layer after all draws that it touches. One frame then needs 359 passes. The gain can be 60 to 80 ms for each frame, minus the time of the search (`guess`).

The simple search compares each draw with all draws before it, and it needs 145 ms. The search must need less than 10 ms. An idea is a number for each tile: the last layer that changed the tile. A draw then examines only its own tiles, and not the other draws. First, measure the cost of a render pass on a real GPU, because it can be very different there.

### Pixel shader

`pixel.frag` calculates each pixel with integers, and it includes one file each for the texture, the pixel tests and the blending. After the texture, it adds the second color of the light and the fog. As its last step, it drops the low bits that the [format](hardware/graphics-engine.md#blending) does not have, and repeats the high bits. Thus the image always has the colors that the memory would have.

### Old colors

Blending, the logic operations, the stencil test and a write mask for single bits need the present pixel. A shader cannot read the image that it draws on, so it reads a copy.

- Shapes that cover the same pixels must see each other. `groups.rs` divides a draw into groups of triangles that do not overlap, and each group needs the colors from after the group before it.
- `tiles.rs` divides the screen into tiles of 32 x 32 pixels. Thus `groups.rs` compares a triangle only with those near it. For a net of 4,958 triangles, this needs 0.4 ms. A comparison of all pairs needs 16 ms. A draw with 16 triangles or fewer does not use the tiles, because a [direct comparison is faster](speed.md#a-faster-search-for-groups) there.
- A triangle with three equal corners has no pixels, so the searches leave it out. The clip shader writes [many of them](speed.md#triangles-without-pixels), because it always writes two triangles for a shape. A visible point, line or rectangle never becomes such a triangle, because the shader first gives it a width.
- Two triangles with only an edge in common can be in the same group, because the GPU draws a pixel on the edge one time.
- With the transformation, only the GPU knows the positions. Thus the CPU [reads them back](#positions-from-the-gpu) for the groups.
- One type of blending needs no copy: the GE adds the new color to the old color, and the factor of the old color is 255. With this factor, the [formula](hardware/graphics-engine.md#blending) gives exactly the old color. Thus the shader calculates only the new part, and the GPU adds it. An invented surface with 4,864 triangles then needs 5 ms.
- The buffer must have 32 bits for each pixel, because the GE drops the low bits of a shorter color after each shape. Logic operations, the stencil test and a write mask for single bits also need the copy. Dithering also needs it, because its value can be negative.
- A draw that does not need the present pixels makes no copy and has one group.
- An opaque shape makes no copy, because it covers the old colors. `opaque.rs` finds these draws. [Opaque shapes](#opaque-shapes) has the rule.
- The renderer copies only the rectangle around the pixels that the groups of a [pass](#shared-passes) can change. `GpuRenderer::copied_pixels` counts them, so a test can find a copy that is not necessary.

#### Opaque shapes

The usual blending multiplies the new color by its alpha, and the old color by the inverse of this alpha. With an alpha of 255, the [formula](hardware/graphics-engine.md#blending) gives exactly the new color for each old color. A test compares all 65,536 pairs of a new and an old color. The GE adds the dither and drops the low bits after this, so they have no effect on the rule.

Such a draw makes no copy, and the CPU does not read its positions. It can also share a pass with the draws before it, because the GPU draws the triangles of a pass in their sequence. A draw that reads the old colors still starts a new pass if it touches an opaque shape. If the CPU does not know the positions of the opaque shape, it uses the full drawing area.

A draw is opaque if all these conditions are true:

- It has the usual blending, and no stencil test, no logic operation and no write mask for single bits.
- Each vertex has an alpha of 255. With light, the alpha is a product of the ambient light and the material, so the two must be 255. A vertex without a color has the alpha of the material.
- Each texel of each used level has an alpha of 255, or the texture does not change the alpha. The back examines the texels when it decodes a texture, because the front does not know them. Different bytes or a different palette give a new texture, so the result is never old.
- It is not a surface, because we did not examine the colors between its points. It has no smooth lines, because the GE calculates their alpha.

A mix of texels with an alpha of 255 is also 255, and the filter reads no texel outside its level. The alpha of the color buffer does not change, because only the stencil test changes it.

#### Positions from the GPU

`read_back.rs` waits for the GPU, and reads the triangles of all waiting draws that have a transformation and need the old colors. Thus there is a maximum of one wait for each group of [waiting draws](#waiting-draws).

- **Adjacent draws share one copy command.** Each command has a cost, also for few triangles, and this cost was the [largest part of the wait](speed.md#one-copy-for-adjacent-draws). A draw between them that does not need its positions starts a new copy. `GpuRenderer::position_copies` counts the commands.
- **The CPU reads only X and Y.** `clip.comp` writes them a second time, after the last vertex. Thus the CPU reads 24 bytes for each triangle, and not the 228 bytes of its three vertices. This made a frame of the mission [4.6 ms faster](speed.md#only-x-and-y-of-each-corner). The positions are in the buffer of the vertices, because the shader already uses the 4 storage buffers that each driver permits. `GpuRenderer::position_bytes` counts the bytes.
- If less than 8 shapes need a copy, the CPU does not wait. Then each shape is a group, and the renderer copies the full drawing area for it. The constant `FEWEST_TO_READ` has this limit.
- With the software driver, the wait is faster for 4 shapes or more. We did not measure a real GPU, and a wait can be more expensive there.
- The limit has no effect on the pixels. The tests compare the two methods for all shapes and all types of draws that need a copy.

These are the times for one draw of 480 x 272 pixels with alpha blending in RGBA8888. The triangles are invented. Other programs used the computer, so an error of 50 % is possible.

| Scene | Triangles | Passes before | Before | Passes now | Now |
|---|---|---|---|---|---|
| Net without overlap | 986 | 986 | 199 ms | 1 | 5 ms |
| Net without overlap | 4,940 | 4,940 | 547 ms | 1 | 44 ms |
| 8 nets, one on the other | 960 | 960 | 103 ms | 8 | 23 ms |
| 8 nets, one on the other | 4,992 | 4,992 | 637 ms | 8 | 40 ms |
| Small, random places | 1,000 | 1,000 | 419 ms | 32 | 16 ms |
| Small, random places | 5,000 | 5,000 | 943 ms | 161 | 76 ms |

The passes have the largest cost, not the copied pixels. Before, a drawing area of 16 x 16 pixels needed almost the same time as the full screen.

There are two other solutions. Both are large changes, so the owner decides about them:

- **Layers on the GPU.** In each pass, the shader draws the next triangle of each pixel. A second depth buffer keeps its number. The CPU does not wait. But the renderer must know the number of layers, and the shader must do the depth test.
- **A rasterizer in a compute shader.** It does all triangles of a pixel in sequence and needs no copies. It can also have the exact numbers of the GE. The GPU of the host does not always find the [same pixels](hardware/graphics-engine.md#pixels-on-a-side) as the GE. But there are then two renderers that must give the same pixels.

The blending of the host GPU is not a solution for alpha blending, because it rounds in a different way.

### Stencil test

The stencil value is the alpha of the color buffer, so the shader does this test. The GPU does the depth test. The two tests need one result, so `steps.rs` makes a maximum of three draws for each group:

1. The pixels that fail the stencil test.
2. The pixels that fail only the depth test. This draw has the opposite comparison.
3. The pixels that pass. Only this draw changes the color and the depth.

The renderer does not make a draw that has no effect. The usual operation after a failure is keep, so there is usually one draw.

We could also keep the depth in a color image and let the shader do the depth test. Then each draw with a depth test needs copies and groups. The depth test of the GPU needs no copy, also when shapes overlap, and the tests show that it is exact for all 16 bits.

### Blending

The shader blends with integers and then does the logic operation. The blending of the host rounds in a different way, and it does not know the 16-bit formats. If the factors or the operation drop the old color, there is no copy.

## Window

The GPU draws the window, with the same device as the [renderer](#renderer). With the option `--sdl-window`, the renderer of SDL draws it. The option `--gpu-window` has no effect now. It stays because old commands can have it.

**The GPU is the default by a decision of 2026-12-28, and not by a measurement of a real display.** That it is better there is `inferred`:

- **For the GPU:** in Xephyr, the [median time of a frame](speed.md#the-picture-without-the-memory) was 7 ms and not 10 ms. The picture also stays on the GPU.
- **Against it:** in the same runs, more than one third of its frames were late. The renderer of SDL had almost no late frame. The cause is a [copy that the driver makes for Xephyr](speed.md#the-late-frames-in-xephyr), and not our code.
- **The test that can change the decision** is [`--measure-windows`](speed.md#your-display) on a real display.

| Part | Work |
|---|---|
| `window.rs` | The events, the menu and the speed |
| `window/gpu_screen.rs` and `contents.rs` | The default. The bar and the picture are two images of the GPU |
| `window/sdl_screen.rs` | The type for `--sdl-window`. It also draws the test picture, `--capture` and `--capture-window` |
| `layout.rs` | The place of the bar and the picture, also for the mouse |
| `ClaimedWindow` in `crates/gpu` | The images of the window |

- **Picture.** `Window::show_machine` selects the way for each frame. A window of the GPU first asks for the [screen image](#screen-image), and then this picture does not use the memory of the console. If the answer is `false`, the picture comes from the memory. The renderer of SDL always uses the memory.
- **End of the run.** The window that stays open after the run shows the last picture from the memory.
- **Bar.** SDL draws the [menu bar](menu-bar.md) into a surface in the memory. The GPU gets it only if its pixels changed.
- **Same pixels.** The two types give equal pixels in a window with its usual size, and in one with scale 1. `tests/contents.rs` compares them. With a scale that is not a whole number, a line can be different.
- **No wait for the display.** [`pace.rs`](#interfaces) gives the speed, so the window of the GPU uses the mode "mailbox", or "immediate" if the first one is absent. If the host has only the mode that waits, the program uses the renderer of SDL. A display that is slower than 59.94 Hz then does not make the run slow or put gaps into the sound.
- **No image is free.** If the window is minimized or the GPU is late, the program does not show this picture. The run continues.
- **Size.** Each image of the window has its present size, so a change of the size needs no event.

**Sequence at the end.** The device has the window from the start to the end of a `ClaimedWindow`. At its end, also after an error, it does these steps:

1. SDL waits for the GPU.
2. The device releases the window.
3. The window and this reference to the device go away. The value has the two, so neither can go away before step 2.

`Load` does not change the window, because all machines of a run use [the same device](menu-bar.md#save-and-load).

**Errors.** If the GPU cannot show a picture during the run, for example because the host lost the device, the run ends with one message and the window closes. The program does not try again and does not change to the renderer of SDL. It writes the files for the next run as usual.

**Renderer of SDL.** It also starts without `--sdl-window` if there is no device, if the device cannot use the window, or if the only mode waits for the display. The program then shows one warning. The renderer keeps one texture for all pictures (`picture_texture.rs`), and makes a new one only if SDL lost it.

**The renderer of SDL without the memory (not made).** SDL 3.4 has [`SDL_CreateGPURenderer`](https://wiki.libsdl.org/SDL3/SDL_CreateGPURenderer), which makes a renderer with an existing GPU device. Its textures can use an [existing GPU texture](https://wiki.libsdl.org/SDL3/SDL_CreateTextureWithProperties), such as the screen image (`documented`). But this renderer also uses the GPU for the window, so it is possibly not faster than our window of the GPU (`guess`). It also needs SDL 3.4 and new `unsafe` code. The usual renderer of SDL has its own device, and it cannot use our images.

## Decisions

- The window uses the Rust `sdl3` package. There is no other UI toolkit, because a menu bar in the window is sufficient.
- The GPU of the host draws the graphics of the PSP. The owner selected this on 2026-12-24. There is no software renderer, so a picture can be a little different on each host.
- `psp-core` processes the display lists and keeps the state of the graphics engine. It does not use the GPU. The renderer is in `crates/psp`, and `psp-core` gives it the drawing work through an interface.
- `crates/gpu` is a small separate crate with the few necessary `unsafe` calls. The owner selected this on 2026-12-24. The safe interface of `sdl3` 0.24 cannot read pixels back from the GPU. We keep SDL3 and add no dependency.
- The shaders on the GPU calculate the transformation and the light. The owner decided on 2026-12-24 that GPU acceleration has priority. We accept that only tests with a GPU can examine these calculations, so they have a [stricter rule](testing.md#calculations-on-the-gpu). `psp-core` decodes the vertices and gives them to the renderer in model coordinates, together with the matrices, the lights and the material.
- `glslc` compiles the shaders. The owner permitted this developer tool on 2026-12-24. We commit the GLSL source and the SPIR-V result, so a user does not need `glslc`. `tools/shaders.sh` compiles them and finds old results.
- The [menu bar](menu-bar.md) uses the debug font of SDL, so it needs no font file and no dependency.
- The main CPU uses [machine code](jit.md) for its frequent code. The owner permitted Cranelift on 2026-12-29, and `unsafe` code in `crates/jit` on 2026-12-30. The interpreter stays the reference and does all other work.
- All devices run in one thread and in a fixed sequence, so each run gives the same result. The pixels that the GPU draws, and a program that reads them, are the exceptions.
- `psp-core` has no dependencies. Ask the owner before you add one.
- A library decodes the videos. The owner selected this on 2026-12-25. See [Video library](#video-library).
- The main CPU comes first. The second CPU (Media Engine) comes when a firmware needs it.
