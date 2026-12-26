# Saved state

This file has the [state of the machine](../design.md#saved-states) between two steps. The format is our own. The code is `crates/psp-core/src/saved_state/`.

**The file contains data of Sony, and it can identify a console. Do not share it or commit it.** It does not contain keys.

## Layout

All numbers are little-endian.

| Size | Contents |
|---|---|
| 8 | The magic value `PSPSTATE` |
| 4 | The version of this layout: 1 |
| | The sections |
| 20 | The SHA-1 of all bytes before it |

The SHA-1 finds damage. It does not protect against a person who changes the file.

Each section has this layout. The sequence of the sections is not important, and each name occurs one time.

| Size | Contents |
|---|---|
| 4 | The length of the name |
| | The name in UTF-8 |
| 4 | The version of the section |
| 4 | The length of the data |
| | The data |

## Values

The code of each part is the only description of its data. These are the common rules:

| Value | Bytes |
|---|---|
| Number | Its size, with the low byte first |
| Switch | One byte, 0 or 1 |
| Value that can be absent | A switch, and then the value if it exists |
| Array | Its values. The length is not in the file |
| List and queue | A length of 32 bits, and then the values |
| Text | A list of its bytes in UTF-8 |

## Errors

These are errors, and the message names the section if there is one:

- A SHA-1 or a magic value that is not correct.
- An unknown version of the layout.
- A section that is absent, or a version that the program does not know.
- A section that this program does not know, or two sections with one name.
- Data that is too short or too long for the part.
- A value that the part cannot have.

## Sources

The format is our own. All facts come from our code in `crates/psp-core/src/saved_state/`. There are no outside sources.
