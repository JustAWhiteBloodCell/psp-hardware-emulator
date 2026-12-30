# Rust

These rules are for all Rust code. [code.md](code.md) has the rules for all languages. `tools/check.sh` enforces the rules that a tool can examine. A review examines the others.

## What the tools enforce

`Cargo.toml` has the settings. `tools/check.sh` changes each warning into an error.

| Rule | Tool |
|---|---|
| The standard format | `cargo fmt` |
| No `unsafe` code, but `crates/gpu` and `crates/jit` are exceptions. See [Unsafe code](#unsafe-code) | `unsafe_code` |
| In these two crates, one operation and one `SAFETY:` comment for each `unsafe` block | Clippy |
| The groups `all` and `pedantic` of Clippy, without the exceptions below | Clippy |
| No `unwrap`, `expect`, `panic!`, `unreachable!` or output to the terminal in `psp-core`. Tests can use them | Clippy, set in `lib.rs` |
| No `todo!`, `unimplemented!` or `dbg!` | Clippy |
| No `_` in a `match` on one enum | Clippy |
| No `let _ =` or `.ok()` that hides an error | Clippy |
| A reason for each exception from a lint | Clippy |
| Links to Rust items in documentation comments are correct | `cargo doc` |
| A number that is too large stops the emulator, also in a release build | `overflow-checks` |

No tool finds these errors, so a review must look for them:

- `assert!`, an incorrect index and a division by zero. They also cause a panic.
- `_` in a `match` on a tuple of enums, and an `else` or `matches!` that hides a new variant.
- A comment that points to a page or heading in `docs/` that does not exist.

The version of the tools is not fixed. `rust-version` is only the minimum. A new Clippy can thus report old code. Correct that code in its own change, or add an exception to the table below.

Correct the code first. If a lint is wrong for one location, use `#[expect]` with a reason, not `#[allow]`. The compiler then tells us when the exception is not necessary. A module that many test files share is the only place for `#![allow(dead_code, reason = "...")]`, because each file uses a different part of it:

```rust
#[expect(clippy::unused_self, reason = "the only command changes no register")]
```

Do not add an exception to `Cargo.toml` to make a change pass. Such a change needs its own review.

### Exceptions for the full workspace

| Lint | Reason |
|---|---|
| `cast_possible_truncation`, `cast_possible_wrap`, `cast_sign_loss` | Registers and instructions move bits, and they lose bits by design. See [Numbers](#numbers) |
| `decimal_bitwise_operands` | A field can contain a decimal quantity, such as a width of 480 |
| `match_same_arms` | Two registers can have the same behavior for different reasons |
| `missing_errors_doc`, `missing_panics_doc`, `must_use_candidate` | They ask for text that repeats the types |
| `many_single_char_names`, `similar_names` | Names such as `rs` and `rt` come from the hardware documents |
| `struct_excessive_bools` | A register has many switches that do not depend on each other |
| `verbose_bit_mask` | A mask shows the bits of the hardware better than `trailing_zeros` |
| `unreadable_literal` | Test data from a console is easier to compare without separators |

## Unsafe code

Only `crates/gpu` and `crates/jit` can have `unsafe` code. The owner permitted it on 2026-12-24 for the GPU, and on 2026-12-30 for the [JIT](jit.md). See [design.md](design.md#decisions).

In `crates/jit`, only three operations need it: the start of machine code, the access to the machine from a function that machine code calls, and the release of the code. The machine code itself is also not safe, and no tool can examine it. Thus its [tests](jit.md#tests) compare it with the interpreter.

These rules are for the two crates:

- In `crates/gpu`, add a call only if we use it now, and if the safe interface of `sdl3` does not have it or can cause undefined behavior. An example is `TransferBuffer::map`, which does not examine a null pointer.
- The public functions are safe. No caller can cause undefined behavior with the calls of this crate.
- The `SAFETY:` comment tells why each condition of the call is true. It does not only repeat the condition.
- Use the types in `sdl3::sys`. Do not add `sdl3-sys` as a dependency.
- Cargo cannot change one lint of the workspace for one crate, so the `Cargo.toml` of each of the two crates has a copy of the table. When you change the table of the workspace, also change the copies. No tool compares them.
- A review examines each `unsafe` block.

## Errors

- **A guest must not cause a panic.** Firmware can write each value to each address. The result is the correct behavior, a CPU exception or a `Fault`.
- Return `Result` for a condition that input can cause. Use `Option` only if the absence is normal.
- A panic is only for an error in our own code that no input can cause. An example is two devices at one address. The message tells what is wrong.
- Use one enum for the errors of a module, and implement `Display` and `Error` for it. Do not use text as an error type in `psp-core`.
- Do not ignore a `Result`.
- An error must not contain a key or data that identifies a console.

## Types

- Make an incorrect state impossible to write. Use an enum in place of two `bool` values that depend on each other.
- Use a newtype for a value with a special meaning, such as `PhysAddr`.
- Do not use a `bool` parameter if the call does not show its meaning. Use an enum.
- Write all variants in a `match` on an enum. A new variant then shows each location that needs a change. For a number from the guest, `_` must be a `Fault` or an exception.
- Derive the usual traits that are useful: `Clone`, `Copy`, `Debug`, `PartialEq`, `Eq` and `Default`.
- **Do not derive `Debug` for a type that contains keys or console data.** The output can then show them.

## Numbers

- Use `u32::from(x)` or `.into()` when no bits can get lost. Use `as` only when the loss or the change of sign is the purpose.
- If guest values can be too large, write the behavior of the hardware: `wrapping_add`, `checked_add` or `overflowing_add`. A plain `+` then causes a panic. A plain `+` is correct for fields with a known limit.
- Do not use an index from a guest without a limit. Use a mask, `get`, or an array with the full range of the field.
- Write masks and addresses in hexadecimal, and one bit as `1 << 5`.
- Use integers for the numbers of the FPU and the VFPU, because the host can have different results. The graphics engine can use `f32`, because the GPU of the host draws.

## Saved states

- **Each new device has its state from its first commit.** Write `Device::state`. See [Saved states](design.md#saved-states).
- Write the function with `let Self { ... } = self`, without `..`. A field with `: _` needs a comment with the reason.
- A test must show the loaded values from outside. If it only compares two saved states, it cannot find a field that is not in them.
- Use `check` of `tests/saved_state/device.rs` for the test of a device. Give it a device with an unusual value in each field. It also damages each byte of the state.
- Change the version of the section if its bytes change or get a different meaning.
- Use `Section::check` for each rule between values that the code needs, for example the limit of an index. A loaded state must not cause a panic.

## Visibility and modules

- Make each item private first. Then use `pub(super)`, `pub(crate)` and `pub`, in this sequence, only if necessary.
- Keep fields private if a type has a rule between its fields.
- `psp-core` has no files, no window, no threads and no output to the terminal. It has no dependencies.
- Do not use global state. `static mut`, `OnceLock` and `thread_local!` need the permission of the owner.
- Give a device what it needs as a parameter. Use `Rc<RefCell<...>>` only where [design.md](design.md#interfaces) permits it. Hold a borrow only for one statement or one short block.

## Functions

- Take `&[T]` and `&str`, not `&Vec<T>` and `&String`.
- Take ownership only if the function keeps the value.
- Prefer iterators if they are easier to read than a loop. A plain loop is good if it has more than one effect.
- Do not clone a value only to satisfy the borrow checker. Examine the design first.
- Do not write a macro if a function or a generic type can do the work.
- Add a trait or a generic parameter only when there are two users, or when [design.md](design.md) asks for it.

## Speed

- The work of each step must not allocate memory. This is the instruction, `advance` and `interrupts`. A register access that starts a transfer or a command can allocate.
- Measure a release build before and after a change for speed, and give the two numbers.
- A debug build optimizes `psp-core` a little, because the tests calculate the SHA-1 of large files. All checks of a debug build stay on.
- Use the profile `fast` for long runs of a firmware. It has link-time optimization. Use `--release` during development, because its build takes half of the time.

## Tests in Rust

- Tests of the behavior are in `crates/*/tests` and use only the public interface. If a test needs a private item, first examine if the design is correct.
- A test name is a sentence that tells the behavior: `an_erase_keeps_the_other_blocks`.
- Use `assert_eq!` with a message when a loop examines more than one case.
- Test the limits: 0, the largest value, one after the largest value, and an incorrect alignment.
- A test must give the same result each time. Do not use the time, random numbers or the network.

## Dependencies

Each new dependency needs the permission of the owner. Give the reason, the license, the size of its own dependencies and the alternative without it. `Cargo.lock` is in git, and the checks use `--locked`.

| Package | Used by | Reason | License |
|---|---|---|---|
| `sdl3` | `gpu`, `psp` | Window, GPU, sound and controller | MIT |
| `cranelift-codegen`, `cranelift-frontend`, `cranelift-jit`, `cranelift-module`, `cranelift-native` =0.139.1 | `jit` | [Machine code](jit.md) for the main CPU | Apache-2.0 WITH LLVM-exception |
| `rust_h264` =0.6.1 | `psp` | [Pictures of a video](design.md#video-library) | MIT or Apache-2.0. We use MIT, with the text in `licenses/` |

**The feature `unsafe_textures` of `sdl3`.** With it, a texture has no lifetime, so the window can keep one. Our code needs no `unsafe` for this. A texture must not go to a different canvas, and only `picture_texture.rs` has one. We never call `Texture::destroy`, which is `unsafe`: SDL destroys the textures together with their renderer.

**Cranelift.** The owner permitted it on 2026-12-29, only in `crates/jit`. Its version is exact, because its interface is not stable. On Linux with x86-64, the program contains 36 more packages because of it, and the build needs 5 more. The [credits](credits.md#in-the-emulator) have their licenses. [Speed](speed.md#library-or-own-generator) compares the alternatives.

`rust_h264` needs no other package. Its version is exact, because we examined only this one. Before you change it, do the [trials](design.md#video-library) again.

**`unsafe` in `rust_h264`.** Our rule for `unsafe` is only for our own code. The library has 60 lines with this word:

- 29 lines in `simd/x86.rs`, for a computer with an x86-64 CPU
- 20 lines in `simd/neon.rs`, for a computer with an ARM CPU of 64 bits
- 8 lines in `picture_sync.rs` and `dpb.rs`, which share a picture between threads. They are always there, but we use no threads of the library
- 3 lines in `once.rs`, which we do not build, because we use the standard library
