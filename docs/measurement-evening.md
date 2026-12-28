# The evening of the measurement

This page has one sequence for all programs that measure the console of the owner. At the end, you have up to nine files with results. We use them to replace a `guess` or a value from a different project with our own measurement.

**Only the owner of the console starts these programs.** No step changes the flash memory, the firmware or the settings of the console. The programs change only things that a restart sets again.

## Before you start

- A PSP with PSPLINK, its USB cable and its charger. Connect the charger.
- This repository on the computer that has the USB cable, and pspdev in `~/pspdev`. [Setup](setup.md) tells how to get the two.
- One terminal in the folder of this repository. Use the same terminal for all blocks.
- One hour. Each run ends in less than two minutes, or its block tells that it failed. We expect some seconds for most of them, but this is a `guess`.

## The runs

The first start changes the least, and the run with the largest risk is the last one. If there is little time, stop after step 5.

| Step | Run | Question | Bytes of the file | If you leave it out |
|---|---|---|---|---|
| 3 | `short` of the times | [How long does a list take?](hardware/graphics-engine.md#open-questions) This is the first estimate | 5,820 | Do not leave it out |
| 4 | `short` of the division | Is the rule for the [division by W](hardware/graphics-engine.md#division-by-w) correct on our console? | 505,316 | Do not leave it out. It must operate before `full` |
| 5 | `depths` | [Where does the GE store the depths?](hardware/graphics-memory.md#open-questions) | 434,960 | Our change of the [sequence of the depths](depth-sequence.md) must wait |
| 6 | `full` of the division | What are all numbers of the table for 1 / W? | 6,111,716 | Our renderer keeps the table of a different project |
| 7 | `vertices`, `pixels`, `textures` | What does each part of a list cost? | 13,940, 6,052 and 10,924 | We have only the first estimate |
| 8 | `clock` | Does the GE become faster with the bus clock? | 12,316 | We use the result only for the usual clock |
| 9 | The cases | What do the unusual instructions of the [CPU](hardware/cpu.md), the [FPU](hardware/fpu.md#open-questions) and the [VFPU](hardware/vfpu.md#open-questions) do? | 1,943,412 | These questions stay open |

The READMEs tell what each program does, and what it changes: [GE time recorder](../tools/ge_time_record/README.md), [GE division recorder](../tools/ge_division_record/README.md) and [case recorder](../tools/case_record/README.md).

## The steps

Paste each block with no change, and then push Enter. Wait until the block ends before you paste the next one.

### 1. Build the programs

You can do this step before the evening. The console is not necessary.

```bash
export PSPDEV=~/pspdev PATH="$PATH:$HOME/pspdev/bin" &&
make -C tools/ge_time_record clean all &&
make -C tools/ge_division_record clean all &&
make -C tools/case_record clean all &&
mkdir -p firmware/measurement/times firmware/measurement/division firmware/measurement/cases &&
cp tools/ge_time_record/ge_time_record.prx firmware/measurement/times/ &&
cp tools/ge_division_record/ge_division_record.prx firmware/measurement/division/ &&
cp tools/case_record/case_record.prx firmware/measurement/cases/ &&
ls firmware/measurement/*/*.prx
```

The last three lines are the names of the three programs.

### 2. Connect the console

Start PSPLINK on the console, and connect the USB cable. Then paste this block. It starts no program on the console. It asks PSPLINK only for the state of the connection:

```bash
(cd firmware/measurement && exec ~/pspdev/bin/usbhostfs_pc < /dev/null) > firmware/measurement/usb.log 2>&1 &
sleep 5
cat firmware/measurement/usb.log
timeout 20 ~/pspdev/bin/pspsh -e "usbstat" < /dev/null
```

The text must have the line `Connected to device`, and then an answer about USB. Do not continue without them. See [If it fails](#if-it-fails).

The connection continues to operate for all other steps. Do not remove the cable.

### 3. Measure the first times

```bash
rm -f firmware/measurement/times/short.bin
timeout 20 ~/pspdev/bin/pspsh -e "host0:/times/ge_time_record.prx short" < /dev/null
timeout 120 sh -c 'until python3 -I tools/ge_time_record/times.py firmware/measurement/times/short.bin > firmware/measurement/times/short.txt 2>&1; do sleep 2; done'
cat firmware/measurement/times/short.txt
```

The console shows `Complete.` for 3 seconds, and the last line on the computer is `complete`. This is the same for the steps 4 to 8.

### 4. Measure the division

```bash
rm -f firmware/measurement/division/short.bin
timeout 20 ~/pspdev/bin/pspsh -e "host0:/division/ge_division_record.prx short" < /dev/null
timeout 120 sh -c 'until python3 -I tools/ge_division_record/measurement.py firmware/measurement/division/short.bin > firmware/measurement/division/short.txt 2>&1; do sleep 2; done'
cat firmware/measurement/division/short.txt
```

The line `ORDER` must have the text `usual sequence`. If it has `DIFFERENT SEQUENCE`, do step 5 and leave out step 6.

### 5. Measure the sequence of the depths

**This run changes one setting of the graphics memory for less than 25 seconds.** The program restores it before it sends the file. If the console shows `RESTART THE CONSOLE`, hold the power switch up until it goes off. Then start PSPLINK again and continue with step 6.

```bash
rm -f firmware/measurement/division/depths.bin
timeout 20 ~/pspdev/bin/pspsh -e "host0:/division/ge_division_record.prx depths" < /dev/null
timeout 120 sh -c 'until python3 -I tools/ge_division_record/depths.py firmware/measurement/division/depths.bin > firmware/measurement/division/depths.txt 2>&1; do sleep 2; done'
cat firmware/measurement/division/depths.txt
```

`DIFFERENT` in a line is a result, and not an error.

### 6. Measure the full division

```bash
rm -f firmware/measurement/division/full.bin
timeout 20 ~/pspdev/bin/pspsh -e "host0:/division/ge_division_record.prx full" < /dev/null
timeout 120 sh -c 'until python3 -I tools/ge_division_record/measurement.py firmware/measurement/division/full.bin > firmware/measurement/division/full.txt 2>&1; do sleep 2; done'
cat firmware/measurement/division/full.txt
```

### 7. Measure the other times

These are three runs. If one fails, continue with the next one.

```bash
rm -f firmware/measurement/times/vertices.bin
timeout 20 ~/pspdev/bin/pspsh -e "host0:/times/ge_time_record.prx vertices" < /dev/null
timeout 120 sh -c 'until python3 -I tools/ge_time_record/times.py firmware/measurement/times/vertices.bin > firmware/measurement/times/vertices.txt 2>&1; do sleep 2; done'
cat firmware/measurement/times/vertices.txt
```

```bash
rm -f firmware/measurement/times/pixels.bin
timeout 20 ~/pspdev/bin/pspsh -e "host0:/times/ge_time_record.prx pixels" < /dev/null
timeout 120 sh -c 'until python3 -I tools/ge_time_record/times.py firmware/measurement/times/pixels.bin > firmware/measurement/times/pixels.txt 2>&1; do sleep 2; done'
cat firmware/measurement/times/pixels.txt
```

The picture of the console goes off two times for a short time during `pixels`.

```bash
rm -f firmware/measurement/times/textures.bin
timeout 20 ~/pspdev/bin/pspsh -e "host0:/times/ge_time_record.prx textures" < /dev/null
timeout 120 sh -c 'until python3 -I tools/ge_time_record/times.py firmware/measurement/times/textures.bin > firmware/measurement/times/textures.txt 2>&1; do sleep 2; done'
cat firmware/measurement/times/textures.txt
```

### 8. Measure the times with other clocks

**This run changes the clock of the console for less than 25 seconds.** At the end, the console shows `Clock now:` with the old clock. Read [Clock](../tools/ge_time_record/README.md#clock) first.

```bash
rm -f firmware/measurement/times/clock.bin
timeout 20 ~/pspdev/bin/pspsh -e "host0:/times/ge_time_record.prx clock" < /dev/null
timeout 120 sh -c 'until python3 -I tools/ge_time_record/times.py firmware/measurement/times/clock.bin > firmware/measurement/times/clock.txt 2>&1; do sleep 2; done'
cat firmware/measurement/times/clock.txt
```

### 9. Record the cases

**Read [Cases with a risk](../tools/case_record/README.md#cases-with-a-risk) first, and then decide about this step.** The program does not have the cases in that table. But a different case can also stop the console, and you must then switch it off. Thus this is the last step.

```bash
rm -f firmware/measurement/cases/cases.bin
timeout 20 ~/pspdev/bin/pspsh -e "host0:/cases/case_record.prx" < /dev/null
timeout 120 sh -c 'until python3 -I tools/case_record/cases.py firmware/measurement/cases/cases.bin > firmware/measurement/cases/cases.txt 2>&1; do sleep 2; done'
cat firmware/measurement/cases/cases.txt
```

The console shows the name of each group, and then `Complete.` This text stays on the screen.

If the console stops, the block waits for two minutes and then shows the groups before the stop. Write down the name of the group on the screen. Keep the file, because its groups are good.

### 10. End the connection

```bash
pkill -x usbhostfs_pc
ls -l firmware/measurement/*/*.bin
```

Compare the sizes with [the table](#the-runs). A smaller file is not complete, but we can use its first part. Then restart the console. This removes the programs from its memory.

Write down the model of the console, because the files do not have it. Keep the folder `firmware/measurement/`, and send us its `.txt` files first. Git ignores this folder. Do not put its files in git.

## If it fails

| Text or problem | What to do |
|---|---|
| `make: ... psp-gcc: No such file or directory` | pspdev is not in `~/pspdev`. See [Setup](setup.md) |
| Step 2 shows `waiting for device...`, but not `Connected to device` | Examine the cable, and that PSPLINK is on the screen. Do the first line of step 10, and then step 2 again |
| `No such file or directory` after a run, and no text on the console | PSPLINK did not start the program. Do the first line of step 10, start PSPLINK again, and do step 2 and the same run again |
| `NOT COMPLETE` on the computer | The file has only the first part. Do the run one more time. If the result is the same, keep the file and continue |
| `ERROR` on the console | Write down the text, and continue with the next step. The README of the program explains it |
| The console does not react | Hold the power switch up until it goes off. Start PSPLINK again, and do the first line of step 10 and then step 2. Leave out the run that stopped |

A second start of a run replaces its file. Copy a file first if you want to keep it.

## What we tried

- On 2026-12-28, `short`, `full` and `depths` of the division and `short` of the times got to their end in our emulator with firmware 1.50. The other parts of the times did this on 2026-12-27. The READMEs have the details.
- The case recorder stopped in our emulator at its group `open-function`, because our CPU does not have this instruction with a prefix.
- On 2026-12-28, we pasted all blocks into an interactive bash on Debian 13, one after the other, in a new clone. `usbhostfs_pc` and `pspsh` were two small stand-ins that gave prepared files. The stand-in for `pspsh` also took each line that it could get from the terminal, and it got none. All blocks ended, and the readers accepted all nine files.
- We also pasted a complete block with the real `usbhostfs_pc` and `pspsh`, and no console. `usbhostfs_pc` continued to run in the background. `pspsh` ended at its time limit, and the subsequent lines of the block ran.
- We did not try a step with a console. PSPLINK, the USB connection, firmware 6.60 and all times are not tested.
- That all runs fit into the memory of the console without a restart is `inferred` from the sizes of the programs: approximately 10 MB for nine starts, and a usual program can use 24 MB.
