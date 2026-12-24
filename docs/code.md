# Code

Write code that a new reader understands without help. Rust has more rules in [rust.md](rust.md).

## Small parts

- Give each file, type and function one job. If you need "and" to describe it, divide it.
- Keep functions near 30 lines or less, and files near 300 lines or less. These are signals, not hard limits. Do not divide code only to get a smaller number.
- Put each device in its own module. Put its registers, its behavior and its tests in separate files when they become large.
- A table can be long. An instruction table is easier to read in one location.
- Keep nesting shallow. Return early.

## Code that explains itself

- Use names from the hardware documents. Write `dma_control`, not `reg24`.
- Give a name to each register address, bit and constant. Do not put unexplained numbers in the code.
- Use types to prevent errors. For example, a physical address and a virtual address have different types.
- If a block needs a comment to say what it does, move it to a function with a clear name.

## Comments

- A comment tells why, not what.
- Keep it to one or two lines. If you need more, write it in `docs/` and point to it.
- Point to the page and the heading:

```rust
// See docs/hardware/boot.md#why-the-boot-rom-is-important
```

- Do not keep old code in comments. Git has the history.

## Simple before clever

- Write the simplest code that passes the test. Do not add options or layers for a possible future use.
- Remove code that nothing uses.
- Accept some repetition. Make a shared function when three locations have the same reason to change.
- Make the code fast only after you measure it. Record the measurement in the pull request.
