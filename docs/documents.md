# Documents

The files in `docs/` are the only source. We plan to publish a wiki from them. Do not edit the wiki directly, because the next publication removes your changes.

## Hardware pages

Each device or subsystem has one page in `docs/hardware/`. Write the page in the same change as the code. It grows as we learn about the hardware.

Use this sequence of headings. Omit a heading that has no contents.

1. **Summary.** What the device does, in two or three sentences.
2. **Registers.** A table with the address, name, access, function and evidence label.
3. **Behavior.** How the device operates, and its timing.
4. **Differences between models.**
5. **What we do not emulate.**
6. **Open questions.** For each one, give the test that can answer it.
7. **Sources.**

## Rules

- Write a page for a reader who does not know this repo. The page must be correct without the code.
- Write each fact in one location, and link to it from other pages.
- Use relative links and standard Markdown, so that a wiki tool can convert the pages.
- Code points to page headings. If you change a heading, search the repo and correct the links.
- Do not put Sony code, keys or console data in a page.
