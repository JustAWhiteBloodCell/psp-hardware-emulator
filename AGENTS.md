# AGENTS.md

These rules are for each person and each agent that works in this repo. This file is the only source for steering. If a tool must have its own file, make that file refer to this one.

## Goal

Make an accurate hardware emulator of the Sony PSP. It must start existing firmware with no changes to that firmware. The first target is the PSP-1001 with firmware 1.50. The other versions are 1.00, 2.71, 3.52, 5.50 and 6.61. See [docs/targets.md](docs/targets.md).

The emulator must run official firmware and custom firmware. The first custom firmware is PRO on 6.61, and then ARK-4.

**Phase: first screen.** The owner permitted Rust on 2026-12-24. Make the emulator start firmware 1.50 until it shows a picture. See [docs/design.md](docs/design.md). Change this line when the phase changes.

## The five habits

1. **Worktrees.** Each task has its own worktree. Do not work in the main folder. Rebase, and do not make merge commits. See [docs/worktrees.md](docs/worktrees.md).
2. **Tests first.** Write the test and see it fail. Then write the code. Each bug gets a regression test. See [docs/testing.md](docs/testing.md).
3. **ASD-STE100 only.** Write everything in Simplified Technical English. This includes chat replies, documents, comments, commits, reviews and UI text. There are no exceptions for short or informal messages. See [docs/language.md](docs/language.md).
4. **Small, clear code.** Keep files, types and functions small. Let the code explain itself. See [docs/code.md](docs/code.md), and [docs/rust.md](docs/rust.md) for Rust.
5. **Documents with the code.** Put long explanations and hardware facts in `docs/`, and point to them from the code. We will publish a wiki from these files. See [docs/documents.md](docs/documents.md).

## Decisions

- The emulator uses Rust. SDL3, through the Rust `sdl3` package, does the window, the rendering and the controller input. A small menu bar in the SDL window is sufficient. The emulator does not use GPUI or iced. The GPU of the host draws the graphics of the PSP. Only two crates can have `unsafe` code: `crates/gpu`, for the few GPU calls that `sdl3` does not have, and `crates/jit`, to run the machine code that it makes. The owner permitted the second one on 2026-12-30.
- The desktop app in `launcher/` uses GPUI, `fatfs` and `serde_json`. The owner permitted them on 2026-12-26, and only for this app. It starts the emulator as a separate program.
- Emulate hardware, not firmware behavior. Do not patch firmware or replace its functions. Do not add special code for one version.
- The Python tools can use libcrypto from OpenSSL. They have no other dependencies.
- The license of the project is GPL 3.0 or later. Each new dependency must permit this. The rule about the code of [other projects](#other-projects) does not change.
- The owner supplies firmware as updater `EBOOT.PBP` files.
- Those files do not contain the boot ROM of the CPU, so the project makes its own version. A user can supply a real dump. Read [docs/hardware/boot.md](docs/hardware/boot.md) for the limits.
- You can emulate syscon, and other chips that have a CPU, at the protocol level. Write this on the page of that chip.

## Do not commit

- Sony code or data. Examples are updaters, NAND dumps, boot ROM dumps and decrypted modules.
  Screenshots of the menu and the setup of the firmware are the only exception. The owner permitted them for the wiki on 2026-12-26. See [Pictures](docs/documents.md#pictures).
- Games and files of custom firmware are also Sony code or data. Do not commit them.
- Cryptographic keys, in code, tests or documents. This includes KIRK keys. Users supply keys in `firmware/keys.txt`.
- Data that identifies one console. Examples are IDStorage, the MAC address and the fuse ID.

`tools/guard.sh` finds the usual errors. It does not find all of them.

## Hardware facts must have evidence

Give each register, timing or unusual behavior one of these labels. Put the fact and its label in `docs/hardware/`. The code points to that page.

| Label | Meaning |
|---|---|
| `verified` | We measured it on a real console. Give the model and the test. |
| `documented` | A source gives this fact. Add a link. |
| `inferred` | We concluded it from firmware or driver code. Name that code. |
| `guess` | There is no evidence. Write which test can give the answer. |

- Make unknown behavior visible. Log it or stop when the guest uses a register or instruction that we do not emulate. Do not return an invented value silently.
- When sources disagree, record the two values. A real console gives the correct answer.

## Other projects

- uOFW, PPSSPP and similar projects are references for facts. Do not copy or translate their code. First examine the license and ask the owner.
- Do not write "clean-room" if the author read a different implementation. Write "recreated".

## Work rules

- Run `tools/check.sh` before you say that a change is complete. Report the real output.
- Put one subject in each change. Do not mix refactoring with a change of behavior.
- Write what you did not test. "I did not run the firmware suite" is a good sentence.
- Ask the owner before you add a dependency, install software, commit, push or do more than the task.
- Do not weaken, skip or delete a test to make a change pass.

## Map

| Path | Contents |
|---|---|
| `docs/README.md` | The index of all pages |
| `docs/setup.md` | All steps from an empty clone to the menu |
| `docs/worktrees.md` | How we divide and merge work |
| `docs/testing.md` | Test-driven development, test tiers and the firmware suite |
| `docs/language.md` | The rules for ASD-STE100 |
| `docs/code.md` | How we write code |
| `docs/rust.md` | The rules for Rust, and which tool enforces each one |
| `docs/documents.md` | How we write pages for the wiki |
| `docs/review.md` | How we review changes |
| `docs/feature-suite.md` | The design of the programs that examine each feature |
| `docs/targets.md` | The firmware versions that we test |
| `docs/hardware/` | Hardware facts with evidence labels |
| `docs/formats/` | File formats |
| `docs/design.md` | The parts of the emulator and their interfaces |
| `docs/menu-bar.md` | The menu bar in the window |
| `crates/` | The emulator |
| `launcher/` | The desktop app, with its own workspace. See `docs/launcher.md` |
| `guest/` | Our own programs for the PSP. See `docs/guest-programs.md` |
| `docs/own-ipl.md` | The IPL that we write ourselves, in `guest/ipl/` |
| `docs/build-ipl.md` | The steps to build and start this IPL |
| `firmware/` | Your firmware files. Git ignores them |
| `tools/` | Checks and scripts |
