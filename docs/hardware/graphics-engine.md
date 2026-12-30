# Graphics engine

## Summary

The graphics engine (GE) draws points, lines, triangles and rectangles. It also copies rectangles in memory. The CPU writes commands to a list in memory, and the GE reads this list. The usual target is the [graphics memory](graphics-memory.md).

This diagram shows the way of a picture from a list to the screen. The page [Display](display.md) has the last two parts.

```mermaid
flowchart LR
    cpu["CPU"] -- "writes commands" --> list["Display list in memory"]
    list -- "the GE reads it" --> ge["Graphics engine"]
    data["Vertices and textures"] --> ge
    ge -- "draws pixels" --> buffer["Framebuffer in the graphics memory"]
    buffer -- "reads the picture" --> scanout["Scanout"]
    scanout --> lcd["LCD"]
```

We did not verify these facts on our console. This page describes the PSP-1000.

## Registers

All addresses are physical. Each register has 32 bits. The block starts at `0x1D400000`.

| Address | Name | Access | Function | Evidence |
|---|---|---|---|---|
| `0x1D400000` | Reset | R/W | A write of 1 starts the reset. Bit 0 becomes 0 at the end | `documented` [1] and `inferred` from [2] |
| `0x1D400004` | Unknown | R | The interrupt handler reads it, but does not use the value | `inferred` from [2] |
| `0x1D400008` | Memory size | R | Bits 0 to 15 are the size of the graphics memory in KiB | `documented` [1] and `inferred` from [2] |
| `0x1D400100` | Run | R/W | See [Run register](#run-register) | `inferred` from [2] |
| `0x1D400108` | List address | R/W | The address of the next command | `inferred` from [2] |
| `0x1D40010C` | Stall address | R/W | The GE waits at this address. 0 means that there is no stall address | `inferred` from [2] |
| `0x1D400110` | Return address 1 | R/W | The address after the first call | `documented` [3] |
| `0x1D400114` | Return address 2 | R/W | The address after the second, nested call | `documented` [3] |
| `0x1D400118` | Vertex address | R/W | The result of command `0x01` | `documented` [3] |
| `0x1D40011C` | Index address | R/W | The result of command `0x02` | `documented` [3] |
| `0x1D400120` | Offset | R/W | The GE adds it to addresses. See [Addresses](#addresses) | `documented` [3] |
| `0x1D400124` | Offset 1 | R/W | The offset before the first call | `documented` [3] |
| `0x1D400128` | Offset 2 | R/W | The offset before the second call | `documented` [3] |
| `0x1D400200` | Geometry clock | R/W | Bit 0 changes the clock of the geometry part. The function is unknown | `documented` [3] |
| `0x1D400300` | Causes, copy | R | It has the same bits as `0x1D400304`. The difference is unknown | `inferred` from [2] |
| `0x1D400304` | Causes | R | See [Interrupt](#interrupt) | `inferred` from [2] |
| `0x1D400308` | Enable | R/W | A write of 1 to a bit enables that cause | `inferred` from [2] and [3] |
| `0x1D40030C` | Disable | W | A write of 1 to a bit disables that cause | `inferred` from [2] and [3] |
| `0x1D400310` | Acknowledge | W | A write of 1 to a bit clears that cause | `inferred` from [2] |
| `0x1D400400` | Memory mode | R/W | 4 for 2 MiB of graphics memory, and 2 for 4 MiB | `documented` [3] and `inferred` from [2] |
| `0x1D400800` to `0x1D400BFC` | Commands | R | The last command of each of the 256 numbers | `documented` [3] and `inferred` from [2] |
| `0x1D400C00` to `0x1D400E4C` | Matrices | R | See [Matrices](#matrices) | `inferred` from [2] |

Source [7] disagrees about two registers. In [7], a write to `0x1D400308` clears a pending interrupt, and `0x1D40030C` inverts it. That does not agree with [2] and [3], which save the value of `0x1D400308` and write it again later.

## Behavior

### Run register

| Bit | Function | Evidence |
|---|---|---|
| 0 | The list runs. The CPU sets it to start a list, and clears it to stop one | `inferred` from [2] |
| 1 | The next conditional jump does not jump | `documented` [3] |
| 8 | The list is in one call | `documented` [3] |
| 9 | The list is in two calls. Then bit 8 is 0 | `inferred` from [3] |

- Bit 0 stays 1 while the GE waits at the stall address. `inferred` from [2], which looks for a running list at that address.
- A write replaces bits 8 and 9. `inferred` from [3], which writes `0x101` to put the GE in one call.

After a signal, the driver of 1.50 continues with the value 1. The later driver of [3] keeps the other bits. Thus a signal in a call is possibly an error in 1.50.

### Lists

A command has 32 bits. Bits 24 to 31 are the number of the command, and bits 0 to 23 are the argument. `documented` [4]

The driver writes the list address, the stall address and then the run register. The GE stops after command `0x0C` (end). Then the list address is the address after this command. `inferred` from [2], which reads the signal command 8 bytes before the list address.

To add commands to a list, a program writes them after the stall address. Then it moves the stall address. `inferred` from [2]

### Addresses

Some commands contain an address of 24 bits. The GE calculates the address in this way:

1. Bits 16 to 19 of command `0x10` (base) become bits 24 to 27. `documented` [4] and [5]
2. The GE adds the offset. `documented` [3] and [5]
3. The result has 28 bits. `documented` [5]

Source [3] uses eight bits of the base, and not four. This has no effect on the lowest 28 bits.

Commands `0x13` and `0x14` set the offset. A call keeps the offset, and the return restores it. The base does not change. `documented` [3] and [5]

### Interrupt

The GE uses interrupt 25. `inferred` from [2] The interrupt is active while an enabled cause is 1. This is a `guess`.

| Bit | Cause | Evidence |
|---|---|---|
| 0 | Command `0x0E` (signal) | `inferred` from [2] |
| 1 | Command `0x0C` (end) | `documented` [3] |
| 2 | Command `0x0F` (finish) | `inferred` from [2] |
| 3 | An error | `inferred` from [2] |

A list ends with `0x0F` and `0x0C`. A list that waits for the CPU has `0x0E` and `0x0C`. `inferred` from [2] We do not know which errors set bit 3.

The driver of 1.50 enables bits 1, 2 and 3, but not bit 0. The interrupt for a signal thus comes from the end command after it. `inferred` from [2]

### Reset

The driver saves the commands, the matrices and the list registers after the reset, and then runs them again as a list. `inferred` from [2] Thus these registers probably keep their values during a reset, but the drawing part does not. This is a `guess`.

### Matrices

Two commands write a matrix. The first one selects a value, and the second one writes it and selects the next value. `documented` [5]

| Address | Matrix | Commands | Values | Evidence |
|---|---|---|---|---|
| `0x1D400C00` | Bones, 8 matrices | `0x2A`, `0x2B` | 96 | `inferred` from [2] |
| `0x1D400D80` | World | `0x3A`, `0x3B` | 12 | `inferred` from [2] |
| `0x1D400DB0` | View | `0x3C`, `0x3D` | 12 | `inferred` from [2] |
| `0x1D400DE0` | Projection | `0x3E`, `0x3F` | 16 | `inferred` from [2] |
| `0x1D400E20` | Texture | `0x40`, `0x41` | 12 | `inferred` from [2] |

A value is the highest 24 bits of a 32-bit floating-point number. `documented` [4]

#### Values after the end of a matrix

A list can write more values than a matrix has. The GE has each matrix two times: one for the draws, and one that the registers show. They become different only in this case. The author of source [61] measured these rules on a console, and source [62] agrees for the values from index 0. `documented`

| | For a draw | In the registers |
|---|---|---|
| Bits of the index that the first command sets | 7 for the bones, and 4 for the others | The same |
| Too many values | They have no effect | They go to the next matrix in the table. The texture matrix is separate, so these values have no effect |
| After the highest index: 127 for the bones, and 15 for the others | The next values also have no effect. The author tested 512 values | The index becomes 0, and the next value goes to the start of the same matrix |
| End of the effect | The first command sets the index again | |

- For the bones, index 96 is the first value of the world matrix, and index 127 is value 7 of the projection matrix.
- For the world matrix and the view matrix, the indexes 12 to 15 are the values 0 to 3 of the next matrix.
- The register of the first command shows the next index, with only its 7 or 4 bits. After a value at index 95, it shows 96.
- The register of the second command always has the argument 0.

The driver reads a matrix from the registers. If it saves them and writes them back, the draws use the values of the registers. This is `documented` [61].

## Commands

The names are ours. The source for each table is in the line before it.

### List and drawing

`documented` [4] and [5]

| Number | Name | Argument |
|---|---|---|
| `0x00` | No operation | |
| `0x01`, `0x02` | Vertex address, index address | An address |
| `0x04` | Draw a primitive | Bits 0 to 15: number of vertices. Bits 16 to 18: type |
| `0x05`, `0x06` | Draw a Bezier or spline surface | Bits 0 to 7 and 8 to 15: number of points. For a spline, bits 16 to 19: edges |
| `0x07` | Test a box | Bits 0 to 15: number of vertices. The result goes to bit 1 of the run register |
| `0x08`, `0x09` | Jump, conditional jump | An address |
| `0x0A`, `0x0B` | Call, return | An address for the call |
| `0x0C` | End | A number for the driver |
| `0x0E` | Signal | A number for the driver |
| `0x0F` | Finish | A number for the driver |
| `0x10` | Base | Bits 16 to 19: bits 24 to 27 of an address |
| `0x13` | Offset | Bits 8 to 31 of the offset |
| `0x14` | Origin | The offset becomes the address of this command |
| `0xEA` | Start a copy | Bit 0: 1 for pixels of 32 bits, and 0 for 16 bits |
| `0xF0` to `0xF6`, `0xF8`, `0xF9` | Parts of one vertex | See [Single vertex](#single-vertex) |
| `0xF7` | Draw the vertex of `0xF0` to `0xF9` | See [Single vertex](#single-vertex) |

Command `0xFF` also does nothing, with each argument. `documented` [5] The other sources do not have this command.

The primitive types are points, lines, line strip, triangles, triangle strip, triangle fan and rectangles, from 0 to 6. `documented` [4]

A conditional jump clears bit 1 of the run register. `documented` [3] Source [5] does not clear it. A box without vertices also clears the bit. `documented` [5]

The numbers that are not in these tables are unknown.

### Single vertex

`documented` [5] and [54], if there is no different label

A list can draw a shape without vertices in the memory. Each command `0xF7` adds one vertex to the shape.

| Number | Part |
|---|---|
| `0xF0`, `0xF1`, `0xF2` | X, Y and depth, each with 16 bits. X and Y are in 1/16 pixel |
| `0xF3`, `0xF4`, `0xF5` | Texture coordinates U, V and Q. U and V are 1 at the end of the texture |
| `0xF6` | Color |
| `0xF7` | Bits 0 to 7: alpha. Bits 8 to 10: primitive, or 7 for the next vertex of the same shape. Bits 11 to 23: switches |
| `0xF8`, `0xF9` | Bits 0 to 7: the level of the fog, and 0 is only fog. The second color |

The vertex has no transformation and no light. The through mode bit of command `0x12` still has an effect:

| | Through mode | No through mode |
|---|---|---|
| Start of X and Y | 2048, 2048 | The screen offset of the commands `0x4C` and `0x4D` |
| Second color | None | Added if command `0x5E` is 1 |
| Fog | None. [5] | If the switch is on |

The switches of the first vertex are for the full shape. They replace the commands in this table, and these commands then have no effect.

| Bit | Switch | Command |
|---|---|---|
| 11 | Smooth edges. [5], not tested on a console | `0x25` |
| 12 to 17 | Unknown | |
| 18 | Smooth shading | `0x50` |
| 19, 20 | Culling, and its direction | `0x1D`, `0x9B` |
| 21 | Texture | `0x1E` |
| 22 | Fog | `0x1F` |
| 23 | Dithering | `0x20` |

All other settings, such as clear mode, blending and the depth test, are those of the usual shapes. The result of the fog is also the same: the 259 values of [55] agree with [Fog](#fog).

Thus `0xF7` with the argument 0 starts a new shape, and this shape is a point with alpha 0. Many programs set all commands to 0 at their start. Source [5] then gets a point with only zeros by accident, and it does not draw this point.

### State

`documented` [4], [5] and [6]

| Number | Name | Argument |
|---|---|---|
| `0x12` | Vertex type | See [Vertex type](#vertex-type) |
| `0x15`, `0x16` | Region start and end | Bits 0 to 9: X. Bits 10 to 19: Y |
| `0x17` | Lighting | Bit 0 is the switch |
| `0x18` to `0x1B` | Lights 0 to 3 | Bit 0 is the switch |
| `0x1C` | Clamp of the depth | Bit 0 is the switch |
| `0x1D`, `0x1E`, `0x1F` | Culling, texture, fog | Bit 0 is the switch |
| `0x20`, `0x21` | Dither, blending | Bit 0 is the switch |
| `0x22`, `0x23`, `0x24` | Alpha test, depth test, stencil test | Bit 0 is the switch |
| `0x25`, `0x26` | [Smooth lines](#smooth-lines), culling of surfaces | Bit 0 is the switch |
| `0x27`, `0x28` | Color test, logic operation | Bit 0 is the switch |
| `0x2C` to `0x33` | Morph weights | A floating-point number |
| `0x36` | Divisions of a surface | Bits 0 to 6 and 8 to 14 |
| `0x37`, `0x38` | Primitive and front of a surface | Bits 0 and 1. Bit 0 |
| `0x42` to `0x47` | Viewport scale and center | X, Y and Z, as floating-point numbers |
| `0x48` to `0x4B` | Texture scale and offset | U and V, as floating-point numbers |
| `0x4C`, `0x4D` | Screen offset X and Y | Bits 0 to 15, in 1/16 pixel |
| `0x50`, `0x51` | Smooth shading, reversed normals | Bit 0 is the switch |
| `0x53` | Vertex colors in the material | Bit 0: ambient. Bit 1: diffuse. Bit 2: specular |
| `0x54` to `0x57` | Emissive, ambient, diffuse and specular color | Red is in bits 0 to 7 |
| `0x58`, `0x5B` | Ambient alpha, specular power | Bits 0 to 7. A floating-point number |
| `0x5C`, `0x5D` | Ambient light, its alpha | A color. Bits 0 to 7 |
| `0x5E` | Separate specular color | Bit 0 is the switch |
| `0x5F` to `0x62` | Type of each light | Bits 0 and 1: components. Bits 8 and 9: directional, point or spot |
| `0x63` to `0x6E` | Position of each light | X, Y and Z |
| `0x6F` to `0x7A` | Direction of each light | X, Y and Z |
| `0x7B` to `0x86` | Attenuation of each light | Constant, linear and quadratic |
| `0x87` to `0x8A` | Exponent of each spot light | A floating-point number |
| `0x8B` to `0x8E` | Limit of each spot light | The cosine of the angle |
| `0x8F` to `0x9A` | Colors of each light | Ambient, diffuse and specular |
| `0x9B` | Culling order | Bit 0 |
| `0x9C`, `0x9D` | Color buffer address and stride | See [Buffers](#buffers) |
| `0x9E`, `0x9F` | Depth buffer address and stride | See [Buffers](#buffers) |
| `0xB2`, `0xB3` | Source address and stride of a copy | Bits 16 to 23 of the stride have the high bits of the address |
| `0xB4`, `0xB5` | Target address and stride of a copy | Same as the source |
| `0xCD`, `0xCE`, `0xCF` | Fog end, slope and color | Two floating-point numbers and a color |
| `0xD2` | Pixel format | See [Buffers](#buffers) |
| `0xD3` | Clear mode | Bit 0 is the switch. Bits 8, 9 and 10: write color, alpha and depth |
| `0xD4`, `0xD5` | Scissor start and end | Bits 0 to 9: X. Bits 10 to 19: Y |
| `0xD6`, `0xD7` | Depth range | Bits 0 to 15 |
| `0xD8`, `0xD9`, `0xDA` | Color test, reference and mask | Bits 0 and 1: comparison. Two colors |
| `0xDB`, `0xDC` | Alpha test, stencil test | Bits 0 to 2: comparison. Bits 8 to 15: reference. Bits 16 to 23: mask |
| `0xDD` | Stencil operations | See [Stencil operations](#stencil-operations) |
| `0xDE` | Depth test | Bits 0 to 2: comparison |
| `0xDF`, `0xE0`, `0xE1` | Blending and its fixed colors | See [Blending](#blending) |
| `0xE2` to `0xE5` | Dither rows | Four values of 4 bits with a sign |
| `0xE6` | Logic operation | Bits 0 to 3. See [Logic operations](#logic-operations) |
| `0xE7` | No depth writes | Bit 0 is the switch |
| `0xE8`, `0xE9` | Color mask, alpha mask | The GE does not write the bits that are 1 |
| `0xEB`, `0xEC` | Source and target position of a copy | Bits 0 to 9: X. Bits 10 to 19: Y |
| `0xEE` | Size of a copy | Bits 0 to 9: width minus 1. Bits 10 to 19: height minus 1 |

The texture commands are in [Texture](#texture).

The comparisons are never, always, equal, not equal, less, less or equal, greater, and greater or equal, from 0 to 7. The color test has only the first four. `documented` [4]

Source [5] does not use command `0x15` as a position. There, it is a scale for the coordinates. Source [6] always writes 0.

### Vertex type

`documented` [4] and [5]

| Bits | Part | Values |
|---|---|---|
| 0, 1 | Texture coordinates | 0: none. 1: 8 bits. 2: 16 bits. 3: floating point |
| 2 to 4 | Color | 0: none. 4: RGB565. 5: RGBA5551. 6: RGBA4444. 7: RGBA8888 |
| 5, 6 | Normal | Same as the texture coordinates |
| 7, 8 | Position | Same as the texture coordinates |
| 9, 10 | Weight | Same as the texture coordinates |
| 11, 12 | Index | 0: none. 1: 8 bits. 2: 16 bits. Only [5] gives 3: 32 bits, and the high 16 bits have no effect |
| 14 to 16 | Number of weights | Minus 1 |
| 18 to 20 | Number of morph vertices | Minus 1 |
| 23 | Through mode | 1: there is no transformation |

The parts of a vertex have this sequence: weights, texture coordinates, color, normal and position. Each part starts at a multiple of the size of its elements. The size of a vertex is a multiple of its largest element. `documented` [5]

These facts are for through mode. `documented` [5]

- Texture coordinates are in pixels. Coordinates of 16 bits have no sign.
- A position of 16 bits has X and Y with a sign, and a depth without a sign.
- A depth in floating point stays between 0 and 65535.
- The GE keeps 1/16 pixel of X and Y and drops the other bits toward 0. Thus -0.05 is 0. This is for all primitives and for the vertices of a surface. Source [5] has no test for it, and the pictures of [48] have only positive locations.
- All positions of 8 bits are 0.

These facts are for a vertex without through mode. `documented` [5]

- A number of 8 bits is a part of 128, and a number of 16 bits is a part of 32768. Thus 0x40 and 0x4000 are 0.5.
- Weights and texture coordinates have no sign. Normals and positions have a sign.
- The position is in model coordinates, and the depth has no limits.

After a draw command without indices, the vertex address is the address after the last vertex. With indices, only the index address moves. `documented` [5]

Pictures of a console show that the GE draws with indices of 32 bits. `documented` [48] and [49] The high 16 bits have no effect, so index 0x10001 is index 1. `documented` [50] That source tells this, but it gives no test. No picture has an index above 65,535, and we did not measure it.

### Morphing

`documented` [5], and [28] for the precision

- A vertex can have 2 to 8 morph vertices. They follow each other in the memory, and each one has all parts of the vertex type. An index selects a full group.
- The commands `0x2C` to `0x33` give one weight for each morph vertex. The position, the normal, the texture coordinates and the color are the sum of the parts, each multiplied by its weight.
- The GE ignores the fraction of a color, and the color stays between 0 and 255. In RGB565, alpha is always 255.
- With only one morph vertex, its weight has no effect.
- Each product keeps 16 bits. The GE adds the products in the sequence of the morph vertices, and each sum keeps 16 bits. See [Precision of the matrices](#precision-of-the-matrices).
- A color of 16 bits changes to 8 bits before the GE multiplies it. `documented` [30]
- The GE does the morphing before the [bones](#bones).

Two sources give different rules for the weights of the bones:

| Rule | Source |
|---|---|
| The GE mixes the weights of all morph vertices, as the other parts | `documented` [30], from a measurement on a console |
| The weights come from the first morph vertex | `documented` [5] |

We use the first rule, because its source is a measurement and it is newer. We did not measure it.

### Curved surfaces

Command `0x05` draws a Bezier surface, and command `0x06` draws a spline. `documented` [4], [5] and [6]

- The vertices are control points, with one row along U after the other. The normal vertex type is for them, with indices and morph vertices.
- A Bezier surface has (points - 1) / 3 patches in each direction, and a spline has points - 3. `documented` [5]
- In the bits for the edges of a spline, bit 0 is the first edge and bit 1 is the last one. Bits 16 and 17 are for U, and bits 18 and 19 are for V. `documented` [5] and [6]
- With less than 4 points in one direction, the GE draws nothing, and the addresses do not move. `documented` [5], but source [5] is not sure. A picture of a console with 4 x 2 points agrees that it draws nothing. `documented` [48]
- If not, the address moves after all control points, as for a primitive. `documented` [5]
- Bits 0 and 1 of command `0x37` select triangles, lines or points. See [Lines and points of a surface](#lines-and-points-of-a-surface).

The GE changes the surface into triangles, lines or points. `documented` [5]

- Command `0x36` gives the number of divisions of each patch along U and V. 0 operates as 1.
- A patch uses 4 x 4 control points. A Bezier patch starts 3 points after the last one, and a spline patch starts 1 point after it.
- Each point of the surface comes from 4 x 4 control points. See [Points of a surface](#points-of-a-surface).
- A spline is a cubic B-spline. Its knots have a distance of 1. The knots before an open first edge move to this edge, and the knots after an open last edge move to that one. Thus the surface goes to its last control points.
- If the vertices have no texture coordinates, U is the number of the patch + the part of the patch, and V is the same. The scale and the offset operate on it. If they have no color, the surface has the color of its first control point.
- The normals of the control points have no effect. The normal is the cross product of the direction along U and the direction along V. For this, the vertices must have normals, the light must be on, or the [texture mode](#texture-coordinates) must be 2. Bit 0 of command `0x38` changes its sign. Source [4] tells that this bit selects the front, with 0 for clockwise. If not, the normal is (0, 0, 1).
- Version 1.18.1 of source [5] does not calculate the normal for texture mode 2 without light. A later [change](https://github.com/hrydgard/ppsspp/commit/410a17443a87234dc93d65d65d80ad91041dd8bf) does, and its author gives a test on a console as the reason. We use the later one. We did not measure it.
- The usual [culling](#shapes) operates on the triangles of a surface, and command `0x38` has no effect on it.
- Command `0x26` starts a different type of culling for surfaces. We do not know what it does. Sources [4] and [6] give only its name. Source [5] and JPCSP keep its value but do not use it, and no graphics test of pspautotests starts it. Thus a surface with this culling is a fault. See [Open questions](#open-questions).
- We do not know a limit for the number of divisions. The jobs of [52] have 16 x 16 divisions or less. Our renderer stops at 1,048,576 vertices in one surface, to keep its memory small. This is not a rule of the GE.
- Each division has two triangles. With the corners (u, v), they are (0, 0), (0, 1), (1, 0) and (1, 0), (0, 1), (1, 1). The vertices have this sequence. Thus without smooth shading, the corner (1, 0) gives the color of the first triangle, and (1, 1) gives that of the second one.
- The triangles of a spline are in rows along U. For a Bezier surface, all triangles of one patch come first. The next patch is the next one along V.

#### Lines and points of a surface

| Value of `0x37` | Shape |
|---|---|
| 0 | Triangles |
| 1 | Lines |
| 2, 3 | Points |

`documented` [48]. The author has pictures of a console for the values 0 to 4. The pictures for 2 and 3 have the same pixels. The picture for 4 is a full surface, so bit 2 has no effect.

- With the corners (u, v), a division has the line from (0, 0) to (0, 1), and then the one from (0, 1) to (1, 0). `documented` [46]
- The last division of a patch along U also has the line from (1, 0) to (1, 1). `documented` [47]
- Thus the GE draws the line between two patches two times. This is also true for a spline. `documented` [47]
- There are no lines along U. `inferred` from these rules.
- The divisions have the same sequence as those with triangles.
- With points, each corner of a division is a point. `documented` [48]
- We do not know how many times the GE draws each point. Source [5] draws up to six points for one corner, but gives no test for this. The number has an effect only if a pixel uses the old color. Thus such a draw is a fault.
- We draw each corner one time, in rows along U. If two corners are at the same pixel, the last one stays. This sequence is a `guess`.
- The switch for [smooth lines](#smooth-lines) also operates on the lines of a surface. This is from source [5], which has no test for it.

#### Surfaces in through mode

In through mode, the control points are screen coordinates, and their texture coordinates are texels. The GE calculates the points of the surface as in the other mode. `documented` [48]

- The vertices of the surface have fractions, and they lose the bits below 1/16 pixel. See [Vertex type](#vertex-type).
- There is no light and no fog, and the clamp of the depth has no effect. This is a `guess`, from the rules for primitives.
- We do not know the texture coordinates if the vertices have none. Thus such a surface with a texture is a fault.

We compared our renderer with the two pictures of source [48]. They show 48 surfaces with 4 or more control points in each direction. Two of them have indices of 32 bits. We did not make these pictures.

- Triangles, lines and points have the same pixels as on the console, and the texture has the same texels.
- All colors are equal. See [Smooth colors](#smooth-colors).

#### Points of a surface

`documented` [8]. Its author tells that these rules give each bit of the results of a console. We did not measure them.

- The location in a patch is a multiple of 1/256. For step i of n, it is 256 × i / n without the fraction. In the second half of the patch, the GE does the same from the end. Thus 1/3 is 85/256, and 2/3 is 171/256.
- The GE mixes two points at a time, along V first and then along U. Three steps make 3, 2 and 1 points from 4 points. These are the formulas of de Casteljau and de Boor.
- For a Bezier patch, each step uses the location in the patch. For a spline, it uses the location between two knots, in 1/256 of their distance. The nearer knot gives the rounding: the GE divides the distance to it and drops the fraction.
- A Bezier patch is the same as a spline with one patch and two open edges.
- To mix two numbers, the GE gives them 16 bits. The larger one gives the size of the last bit, and the other bits are lost. The result is a + (b - a) × part / 256. The product goes to the next smaller number, also below 0.
- A part of 0 or 1 gives a or b with all bits. This is true for each step, for a Bezier patch and for a spline.
- A color becomes color × 128 + 127 before the first step, and the GE divides the last result by 128. Thus 25.375 becomes 26.
- The direction along U or V is the difference of the two points before the last step. The normal is their cross product.

These parts are not in our calculations yet:

- The GE adds and multiplies the numbers of the normal with less bits than we do.
- The last Bezier patch has an effect on the light of later vertices with a normal of exactly 0. This is not for the normals of a surface. `documented` [9]

#### Wave of the VSH

The VSH of firmware 1.50 uses such a surface for the wave behind its menu. `inferred` from `paf` and from the models in `system_plugin_bg.rco` and `opening_plugin.rco`:

- The wave is one spline of 22 x 11 points. The bits for the edges are 3 in the two directions.
- The vertex type has positions in floating point and indices of 16 bits. It has no through mode, no color, no normals and no texture coordinates.
- Each point has 2 morph vertices in the menu and 5 in the opening. The lists of a run in our emulator agree with this. The first few waves behind the menu also have 5. The weights are between 0 and 1 and change from one draw to the next. Thus the [morphing](#morphing) has an effect on the wave.
- For a surface without texture coordinates, `paf` sets the texture scale to 1 / patches. Thus the GE makes texture coordinates with one unit for each patch.

### Bones

`documented` [5], without through mode. If the vertex type has weights, the bones come before all other steps.

- The position is the sum of the positions from each bone matrix, each multiplied by its weight. The sum of the weights can be different from 1.
- A normal is a sum in the same way, but it uses only the first three columns of each matrix.
- For a surface, the bones change the control points.
- The GE multiplies each number of a bone matrix with the weight first. Then it adds one product after the other to the result: the translation, X, Y and Z of the first bone, then the same for the next bone. Each product and each sum keeps 16 bits, with the rules of the [division by W](#division-by-w). `documented` [28]

### Transformation

`documented` [5], without through mode. The positions and the normals of the vertices are in model coordinates.

A matrix with 12 values has four columns of three values, and the projection has four columns of four values. The commands write one column after the other. For a position V and the columns A, B, C and D, the result is A * V.x + B * V.y + C * V.z + D.

1. The world matrix gives the world coordinates, the view matrix gives the view coordinates, and the projection matrix gives the clip coordinates X, Y, Z and W.
2. A normal uses only the first three columns of the world matrix. With reversed normals, its sign changes first. Then its length becomes 1. A normal with the length 0 stays 0, so it gets no diffuse and no specular light. `documented` [18]
3. The screen coordinates are X * scale / W + center, for X, Y and the depth. The scale and the center are from the viewport.
4. X and Y of the screen must be from 0 to 4095 and 15.5/16. If not, the GE does not draw the shape. Source [5] is not sure about the exact limit.
5. The GE subtracts the screen offset from X and Y, and uses 1/16 pixel. It ignores smaller bits, so a position goes to the left and up. `documented` [16] The result is the position in the color buffer. We round before we subtract the offset.
6. With the clamp of the depth, the depth stays between 0 and 65535. Without it, a depth below 0 or from 65536 has the effect of step 4. The GE ignores the fraction of the depth.
7. The GE does not draw a pixel with a depth outside the depth range of the commands `0xD6` and `0xD7`. The two limits are in the range.

Without light, a vertex keeps its color. If the vertex type has no color, the GE uses the ambient color of the material.

Between the vertices, the values change in these ways: `documented` [5]

| Value | Change |
|---|---|
| Color, second color, fog, depth | Linear on the screen, without perspective |
| S, T and Q of the texture | With 1/W, so they have the correct perspective. Then the GE divides S and T by Q. This is also correct for a Q that is not 1. See [Texture coordinates of a pixel](#texture-coordinates-of-a-pixel) |

#### Precision of the matrices

`documented` [14]. Its author tells that these rules give each bit of the clip coordinates of a console. We did not measure them.

- The GE makes one matrix from the three: first world and view, and then the projection.
- A number has 16 bits, and the first one is always 1. The position of the vertex loses its other bits. A number below 2^-126 is 0.
- Each result is a sum of four products. A product of two numbers keeps the bits down to 2^-15 of the two powers of 2. Thus it has 16 or 17 bits.
- The term with the largest last bit sets the last bit of the sum. All other terms lose their smaller bits, so they go nearer to 0. The GE then adds them exactly, so their sequence has no effect.
- The result keeps 16 bits.

Our normals and the positions for the light have more bits than those of the GE.

#### Division by W

`documented` [15] and [16]. We did not measure these rules.

- The GE does not divide. It multiplies X, Y and Z with 1 / W, and then with the scale of the viewport. Each product keeps 16 bits. Then it adds the center.
- The GE gets 1 / W from a table with 128 parts, and each part is a line. The first 7 bits of W after the first 1 select the part, and the next 8 bits give the location in it.
- `shaders/reciprocal.glsl` has the 128 pairs of numbers. The author of [15] measured them on a console. The owner of this project permitted the use of these numbers on 2026-12-24.
- The result is exact for a power of 2, and it has an error of less than 1.5 / 2^16 for the other numbers. For example, 3 / 3 is a little less than 1.
- In the sum with the center, the smaller number first loses the bits below the last bit of the larger one. The last bit of 2048 is 1/16. Thus a position near the usual center goes to the center.

### Clipping

`documented` [5], without through mode. The GE clips only at one plane, and only with the clamp of the depth. All other limits remove the full shape.

For a triangle, the GE does these steps in this sequence:

1. It draws nothing if a vertex is outside the screen coordinates. See [Transformation](#transformation). With the clamp of the depth, a vertex with Z < -W does not count, because step 4 removes it. A vertex with Z = -W counts. `documented` [13]
2. With the clamp of the depth, it draws nothing if W is below 0 for all three vertices. Without the clamp, one vertex with a W of 0 or less is sufficient to draw nothing. `documented` [13]
3. It compares X, Y and Z with W and with -W. It draws nothing if all vertices are outside the same one of these six limits. A vertex at a limit is inside. The clamp of the depth has no effect on this. `documented` [12]
4. With the clamp of the depth, the GE clips a triangle at the plane Z = -W if a vertex has Z < -W. Without the clamp, it draws the full triangle, also the part before this plane. `documented` [13] The viewport has no effect on this. See [New vertices](#new-vertices).
5. It does not draw a new triangle with a vertex outside the screen coordinates.

Without smooth shading, all new triangles have the color of the last vertex of the first triangle.

#### New vertices

`documented` [29] and [25]. A new vertex is on a side with one vertex inside and one vertex outside the plane.

- The distance of a vertex to the plane is Z + W. The part of the side is distance / (distance - distance of the vertex outside), and it starts at the vertex inside.
- X, Y, Z and W use the numbers with 16 bits and the table for the [division](#division-by-w).
- For the colors and the fog, the GE rounds the part to the nearest 1/256. A color loses its fraction, but the fog keeps it.
- For the texture coordinates, we use the part without this step. We do not know the exact bits.
- If one vertex is outside, there are four corners. The vertex before it is in the two triangles. In a strip, this is the sequence after the change of the direction of each second triangle.

For a curved surface, the direction of the triangles is a `guess`. A test on a console with a cut surface can give the answer.

#### Other shapes

A rectangle follows steps 1 and 3, with its two vertices. The GE does not clip it, so the two vertices must always be on the screen. With and without the clamp, the GE does not draw it if a vertex has a W of 0 or less. `documented` [13]

A line follows steps 1 and 3 with its two vertices, and then steps 4 and 5. Without the clamp, it also follows step 2. `documented` [13] If the GE clips a line without smooth shading, we keep the color of its last vertex. This is a `guess`: source [5] mixes the color for a new last vertex.

A point follows steps 1 and 3, and it must always be on the screen. The depth range also operates on its pixel.

### Light

`documented` [5], without through mode. The GE calculates the light for each vertex, in world coordinates. N is the normal from [Transformation](#transformation).

**Colors.** The GE calculates with integers. For a color C from 0 to 255, F(C) is 2 * C + 1. The GE ignores the fraction of each result. A sum of more than 255 becomes 255.

- Bits 0, 1 and 2 of command `0x53` replace the ambient, diffuse and specular color of the material with the color of the vertex. They have no effect if the vertex type has no color.
- The sum starts with the emissive color + F(ambient material) * F(ambient light of command `0x5C`) / 2^10.
- Each enabled light adds up to three parts. A part starts with F(material) * F(color of the light) / 2^10.
- Then the GE multiplies the part with its strengths, one after the other: C becomes F(C) * (2 * S + 1) / 2^10. S is 256 * strength without the fraction, from 0 to 256. The first strength is that of the angle, then that of the distance, and then that of the spot. `documented` [22]
- Alpha comes only from the ambient material and the ambient light of `0x5C`.
- The specular parts go into the second color if bit 0 of command `0x5E` is 1. If not, the GE adds them to the first color.
- The GE adds the second color to red, green and blue after the [texture](#texture-effects). If the texture doubles the color, the second color is doubled too. `documented` [23] Clear mode does not add it. Without smooth shading, it comes from the last vertex.

**Strength.** L is the vector from the vertex to the light, with the length 1.

| Part | Strength of the angle | Condition |
|---|---|---|
| Ambient | 1 | |
| Diffuse | D, and D is N * L | D is more than 0 |
| Specular | (N * H) ^ power, and H is L + E with the length 1 | D is not below 0, and the light has the specular component |

- For a directional light, L is its position with the length 1. The distance has no effect. If the length is 0, L stays 0: the light has no diffuse part, and H is E. `documented` [19]
- For a point light, the strength of the distance is 1 / (constant + linear * d + quadratic * d^2), and d is the distance. It stays between 0 and 1. A result that is not a number becomes 0.
- A spot light also has the strength (direction * L) ^ exponent. The direction has the length 1. If direction * L is below the limit of the light, the strength is 0.
- The components are diffuse, diffuse and specular, and powered diffuse, from 0 to 2. For powered diffuse, D becomes D ^ power.
- If a power is 0 or less, the result is 1. If the base is 0 or less, the result is the base.
- A power keeps its first 5 bits. A power of 512 or more is 496, also if it is infinite. If it is not a number, it is 496 with a positive sign, and 0 with a negative sign. `documented` [20]
- The GE does not calculate an exact power. The result is 2 ^ (power * logarithm), with two lines in place of the curves. The bits of a number in floating point, without those of 1, are such a logarithm. The GE multiplies them with the power, drops the last 4 bits of the product, and adds the bits of 1. `documented` [21] For example, 0.8 ^ 2 is 0.6.
- E is the direction to the viewer: the third row of the view matrix without its last number, with the length 1. It is the same for all vertices. If the length is 0, E is (0, 0, 1). `documented` [10]

**A vector without a direction.** This is a `guess`. The emulator uses (0, 0, 1) in these two cases:

- A point light or a spot light is exactly at the vertex. L is then (0, 0, 1), and the distance is 0.
- L + E has the length 0, because the light is exactly opposite to the viewer. H is then (0, 0, 1).

Source [5] also uses (0, 0, 1), but a comment in it asks if this is correct for L. The console test [`light`](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/gpu/commands/light.cpp) does not examine these cases. Two facts possibly speak against this value: L of a directional light stays 0, `documented` [19], and a vector of texture mode 2 stays 0, `documented` [11]. See [Open questions](#open-questions).

The GE calculates the lengths and the angles with 16 bits and with a table for 1 / square root. We use more bits, so a color can be different by a small step.

Source [4] agrees with the components. It does not give the equations.

### Texture coordinates

`documented` [5], without through mode. The coordinates S and T are 1 at the end of the texture. The mode is in bits 0 and 1 of command `0xC0`.

| Mode | Coordinates |
|---|---|
| 0 | S = U * scale + offset, and T from V in the same way |
| 1 | S, T and Q = texture matrix * input. The scale and the offset have no effect. For each pixel, the coordinates are S / Q and T / Q |
| 2 | S = (N * L + 1) / 2, with the first light of command `0xC1`, and T with the second one. The light can be off |

- Mode 3 operates as mode 0.
- In mode 1, S, T and Q have the [precision of the matrices](#precision-of-the-matrices). `documented` [26] The GE calculates the length of a normal with fewer bits than we do.
- If Q of a pixel is 0 or less, the GE does not divide. It uses the last texel of the last line, with and without the clamp. `documented` [27]
- In mode 2, L has the length 1. For a directional light, it is the direction of the position. For other lights, it goes from the vertex to the light. `documented` [11]
- If the light has the specular component, mode 2 uses L + E with the length 1, and E is the direction to the viewer. See [Light](#light). `documented` [11]
- A vector with the length 0 stays 0 in mode 2, so the coordinate is 0.5. `documented` [11]
- The wave of the VSH uses mode 2 with the lights 2 and 3. They are directional lights to X and to Y, without the specular component. `inferred` from the commands that firmware 1.50 sends.
- The input of mode 1 is the position, (U, V, 0), the normal with the length 1, or the normal, from 0 to 3. These are model coordinates. Reversed normals have an effect.
- Sources [4] and [5] put the light for S into bits 0 and 1 of command `0xC1`, and the light for T into bits 8 and 9. Source [6] gives its parameters `lu` and `lv` the opposite locations. We use [4] and [5].

### Fog

`documented` [5], without through mode.

- The fog value of a vertex is (Z of the view + end) * slope. Z has the [precision of the matrices](#precision-of-the-matrices). The sum and the product have the 16 bits and the rules of the [division by W](#division-by-w). `documented` [24]
- The level is the value * 256 without the fraction, from 0 to 255. The GE calculates it for each vertex. Between the vertices, it changes in the same way as a color, and it has no fraction. `documented` [24]
- An infinite value, or one that is not a number, gives 0 with a negative sign and 255 with a positive sign. `documented` [5]
- The color of the pixel is (color * level + fog color * (255 - level) + 255) / 256, without the fraction. Alpha does not change.
- The GE adds the fog after the texture and the second color, and before the color test.

### Buffers

The pixel formats are RGB565, RGBA5551, RGBA4444 and RGBA8888, from 0 to 3. `documented` [4] and [5] The [scanout](display.md#pixel-formats) uses different numbers for these formats.

Red is always in the lowest bits. A pixel of 16 or 32 bits has these parts, with the first bit and the last bit of each one. `documented` [60]

| Format | Red | Green | Blue | Alpha |
|---|---|---|---|---|
| RGB565 | 0 to 4 | 5 to 10 | 11 to 15 | None |
| RGBA5551 | 0 to 4 | 5 to 9 | 10 to 14 | 15 |
| RGBA4444 | 0 to 3 | 4 to 7 | 8 to 11 | 12 to 15 |
| RGBA8888 | 0 to 7 | 8 to 15 | 16 to 23 | 24 to 31 |

The color buffer and the depth buffer are always in the graphics memory. The GE uses bits 4 to 20 of their address and bits 2 to 10 of their stride. `documented` [5] For a copy, it uses bits 3 to 10 of the stride. `documented` [5]

The drawing area can be wider than the stride. A pixel after the stride is then in the next line of the buffer. `documented` [5] and [52]

- Games use this. An example is a picture with 128 pixels in each line, with the scissor area of the full screen.
- A shape can thus draw two times on the same pixel. The GE draws a shape from top to bottom, so the pixel of the lower line comes last. `inferred` from source [5]. The jobs of [52] have rectangles that do this, but only with 2 pixels after the stride.
- The dither value is from the place on the screen, and not from the place in the buffer. `documented` [5]
- The depth buffer has its own stride. If a wide area uses the depth buffer and the two strides are different, the draw is a fault. A stride of 0 for the color buffer is also a fault.

### Copy

A copy moves the lines from top to bottom. `documented` [5] In source [5], a stride of more than 1024 operates as 0. After the end of the graphics memory, the copy continues at its start.

### Shapes

These facts are `documented` [5]. We examined only through mode.

- The GE draws a pixel if its center is in the shape. Thus the right and bottom sides of a rectangle are not in it. For a triangle, a center on the left or top side is in the shape. A rectangle with a transformation also contains a center that is 1/16 pixel to the left of its left side. If it goes from the bottom left to the top right, this rule is also for its top side. `documented` [16] and [31]
- **A known difference.** The GPU of the host finds the pixels of our triangles. It can be wrong for a center that is exactly on a side. See [Pixels on a side](#pixels-on-a-side).
- The drawing area starts at the scissor start. It ends at the smaller value of the scissor end and the region end, for X and for Y. The end is the last pixel in the area.
- Without smooth shading, a triangle has the color of its last vertex.
- In a triangle, a pixel has the color and the depth of its center. The GE drops the fractions. `documented` [17] See [Smooth colors](#smooth-colors) and [Depth of a pixel](#depth-of-a-pixel).
- A rectangle has the color and the depth of its second corner, also with smooth shading.
- With fog, the half of a rectangle with the first corner has the fog of the second corner. The other half has the fog of the first corner. Source [5] did not examine the exact middle.
- In a rectangle with a transformation, S / W changes with X, T / W changes with Y, and 1 / W changes with X. Thus the picture is not a usual perspective if the two corners have a different W. If the texture is turned, S / W changes with Y, and T / W changes with X. `documented` [31]
- For a rectangle with the texture matrix, the rule is the same, and Q / W changes with X. `documented` [56], in the picture `prims`, with a W of 1. Source [5] does not use W there.
- Culling order 0 does not draw the triangles that are clockwise on the screen. Order 1 does not draw the other ones. [6] agrees with this.
- All triangles of a strip or a fan have the direction of the first one.
- Culling has no effect on points, lines, rectangles and in clear mode.
- A draw changes alpha in the color buffer only with the stencil test or in clear mode.

#### Pixels on a side

Job `exp132` 1 in [52] shows a wrong pixel of our software GPU.

- The corners of its triangle are (4101, -12813), (1621, 17187) and (36720, 23587) in 1/16 pixel.
- The center of pixel (188, 19) is exactly on the left side, so the GE draws it.
- Our software GPU gives a wrong value only for this pixel. An exact calculation with integers gives the checksum of the console.
- A different GPU can have other wrong pixels. We did not examine one.

### Next part of a shape

Primitive 7 of command `0x04` adds vertices to the last shape. The primitive stays the same.

- The vertices of an incomplete shape stay for the next part. Two draws with 1 and 3 vertices give one triangle, or two triangles of a strip. `documented` [53]
- A strip or a fan keeps the vertices that its next line or triangle uses. `documented` [53]
- Each second triangle of a strip has the opposite direction, and the next part continues with the correct one. `documented` [5]. The picture of [53] does not show this, because it has no culling.
- A new primitive removes the old vertices. `documented` [53]
- The next part can have a different format of the vertices, and indices with a different size. `documented` [49], in through mode
- A draw without vertices changes nothing. `documented` [5]

These cases are faults, because no picture shows them. See [Open questions](#open-questions).

- Primitive 7 comes first in a list, or after a curved surface. Source [5] uses points if there was no primitive.
- A command changes the state while a shape is incomplete. Source [5] keeps the first vertices after their transformation, and it uses the new state for the pixels.

### Smooth colors

The GE calculates the color of a pixel with integers. The color, the second color and the fog use the same steps. `documented` [17], and [41] for a line

1. The corners have locations in 1/16 pixel. The area of the triangle is the cross product of two sides.
2. The GE calculates 1 / area with 16 bits, from the first bit that is 1. It drops the other bits.
3. It calculates the change of each value for 1/16 pixel along X and along Y. This is the change for the full area × (1 / area). The result has 14 bits after the point, and it goes to the next smaller number, also below 0.
4. The calculation starts at one corner, with its exact color. The value of a pixel is this color + the changes to the center of the pixel. The GE drops the fraction, and the color stays between 0 and 255.

- The start is usually the corner on the left. It is the corner on the right if the longest side along Y is on the right, and no side is horizontal. If two corners have the same X, the higher one is the start.
- A line uses its length along the longer axis in place of the area. It starts at its first vertex.

Step 2 is `inferred` from three pictures of a console, [48] and [51], and from the checksums of [52]. Source [5] uses a table there, and we do not use it. These are the results:

| Method | Surfaces: 36,506 pixels | Triangle: 4,995 pixels |
|---|---|---|
| Numbers of the host | 802 different | 139 different |
| These steps with an exact division | 104 different | 0 different |
| These steps | 0 different | 0 different |

- The surfaces have triangles, lines and points in through mode. The triangle is one primitive with a transformation.
- For the surfaces, 15 bits or less in step 2 give different pixels. 17 to 32 bits give the same pixels as 16 bits. The checksums of [52] show that it is 16: 14, 15, 17, 18, 20 and 24 bits give different checksums for seven jobs with lines, and 16 bits give equal ones.
- The result is not complete. Four jobs of [52] with smooth triangles are different (`exp109`, `exp110` and `exp111`). Source [5] uses its table there, and one of the jobs is for one part of that table. Thus the GE does not have the exact division for all areas.
- With the corner on the left as the only start, 399 pixels of the triangle are different.
- No picture has the fog or a second color.
- We did not make these pictures, and we did not measure this. See [Open questions](#open-questions).

For a triangle with a side of 4096 pixels or more, we use the floating-point numbers of the host. We do not know what the GE does.

### Depth of a pixel

`documented` [17], and [42] for a line. The depth has the steps 1 to 4 of the [smooth colors](#smooth-colors). It is a whole number of 16 bits at each corner, and the result stays between 0 and 65535.

The checksums of [52] give the evidence. These jobs read the depth buffer. Each one has 1 to 17 triangles, with a transformation or in through mode:

| Method | Jobs that became equal |
|---|---|
| Numbers of the host | 0 |
| These steps | 9: `exp36`, `exp37`, `exp27`, and all of `exp43`, `exp44` and `exp45` |
| These steps, with 17 bits in step 2 | 3 |
| These steps, always from the corner on the left | 3 |

- No job became different with these steps. With 14, 15, 18 or 20 bits in step 2, some of these jobs or other jobs are different.
- Five jobs with a depth are still different: `exp38`, `exp39`, `exp40`, `exp46` and `exp47`. The reason is probably 1 / area, as for the smooth colors. A checksum does not show this.
- If the area is a power of 2, the number of bits in step 2 has no effect. Thus some of the nine jobs have other areas, and their depth is also correct.
- For all other areas, the depth can be different from the GE.
- No job shows the depth of a line. We did not measure it.

### Texture coordinates of a pixel

`documented` [5]. The GE calculates S, T and Q of a pixel with integers, as for the [smooth colors](#smooth-colors). This is for triangles, lines, points and rectangles.

1. At each vertex, the GE multiplies S, T and Q with 1 / W from the table of the [division by W](#division-by-w). In through mode, S and T do not change, and Q is 1.
2. The three numbers of S become integers with the same last bit. The largest one has 15 bits, and the others lose their smaller bits. T and Q have their own last bits.
3. The value of a pixel comes from steps 1 to 4 of the [smooth colors](#smooth-colors), without the limits 0 and 255.
4. S and T of the pixel are the results × (1 / Q), and 1 / Q comes from the same table. The product keeps 24 bits.

A rectangle has the integers of three of its corners. They are the corners at the top left, the top right and the bottom left. If the rectangle goes from the bottom left to the top right, they are the ones at the bottom left, the top right and the bottom right. [Shapes](#shapes) tells which vertex gives each number.

We compared these steps with the pictures and the texels of a console, [56]. Each number is the quantity of different pixels, and for `negq` the quantity of different texels.

| Method | `normals` | `source` | `prims` | `negq` |
|---|---|---|---|---|
| Numbers of the host | 302 | 28 | 332 | 13 |
| These steps | 0 | 0 | 0 | 0 |
| These steps, with 14 bits in step 2 | 354 | 0 | 0 | 12 |
| These steps, with 16 bits in step 2 | 246 | 0 | 0 | 7 |
| These steps, with an exact 1 / Q | 58 | 28 | 327 | 0 |

- The areas in these pictures are powers of 2, so 1 / area is exact. For other areas, the numbers are not complete, as for the smooth colors.
- The pictures do not show the 24 bits of step 4: 20 to 25 bits give the same pixels. They also do not show the start corner of step 3.
- Four jobs of [52] are equal only with these steps: three with scaled rectangles (`exp96`), and one with a strip of two triangles (`exp167`).

### Points

`documented` [5]. A point is one pixel. It has the location without the fraction of X and Y.

### Lines

The sources give two rules for the pixels of a line. We use the diamond rule, in through mode and with a transformation.

**The old rule.** `documented` [5], version 1.18.1. A line has one pixel for each step along its longer axis. The first vertex has a pixel, and the last one has none. The source tells that this method is not exact.

**The diamond rule.** `documented` [38], [39] and [40]. Its author compared it with pictures of a console, and only about 20 % of the lines of the old rule were equal. The new rule gave the correct pixels for all 320 lines. We did not measure it.

- Each pixel has a diamond. Its corners are 1/2 pixel to the left, to the right, above and below the center of the pixel.
- A line has a pixel if it touches the diamond and does not end in it. Thus two lines of a strip do not draw the same pixel at their common vertex. Possibly no line draws the pixel there.
- The two upper sides and the upper corner are in the diamond. The other sides and corners are not in it.
- If the line is along Y, X and Y are exchanged. Then the two left sides and the left corner are in the diamond. A diagonal line is along Y. `documented` [41]

The values of a pixel come from its center:

- The color, the depth and the texture coordinates change along the longer axis. The center can be before the start of the line or after its end. Then the values continue outside those of the vertices, up to their limits. `documented` [41], [42] and [43]
- The color has the steps of [Smooth colors](#smooth-colors). The [texture coordinates](#texture-coordinates-of-a-pixel) have almost the same steps. The [depth](#depth-of-a-pixel) also has them. That the texture coordinates of through mode change in this way is a `guess`.
- A line without smooth shading has the color of its last vertex. `documented` [5]
- A line without a length has no pixels.

### Smooth lines

Bit 0 of command `0x25` starts smooth lines. `documented` [6], which gives it the name `GU_LINE_SMOOTH`. Source [5] uses it only for lines, and no source tells what it does with other shapes. Thus the other shapes with this switch are a fault.

- A smooth line has the same pixels as a usual [line](#lines). `documented` [44]
- Its alpha replaces the alpha of the vertices. It is 128 - the distance from the line to the center of the pixel, along the shorter axis. The distance is in 1/256 pixel. It goes to the next smaller number, also below 0. `documented` [44]
- Thus the blending of the program makes the line smooth.
- The GE finds the distance with the steps of [Smooth colors](#smooth-colors): the distance of the first vertex, and a change for 1/16 pixel with 14 bits after the point. `documented` [5] and [52]. An exact division gives different checksums.
- Smooth lines have no effect in clear mode. This is a `guess`.
- We do not know what a texture does with a smooth line. Source [5] has a method for it and tells that it is wrong. The tests of [52] have only smooth lines without a texture, and no other smooth shapes. Thus such a line is a fault.

### Clear mode

Bits 8, 9 and 10 of command `0xD3` select color, alpha and depth. Clear mode ignores the texture, the tests, blending, fog and the logic operation. Dithering and the write masks stay active. `documented` [5]

### Depth buffer

`documented` [5]

- A depth has 16 bits. Source [5] puts the lines one after the other, like the lines of the color buffer. A console uses a [different sequence](graphics-memory.md#sequence-of-the-depths), which our emulator does not have.
- The test compares the new depth with the depth in the buffer. "Less" passes if the new one is smaller.
- A pixel that fails the test changes nothing, if the stencil test is off.
- Without the depth test, a draw does not change the depth. Command `0xE7` stops the writes, but not in clear mode.
- The write masks do not change the depth.
- The depth range has no effect in through mode.

The stride has no effect on a buffer with one line. The VSH of 1.50 uses this: its first two draws clear one pixel, and the depth buffer has the stride 0. `inferred` from these draws

These two draws also use the same address for the color and the depth. The renderer writes the color to the memory first and then the depth, so the memory keeps the depth. This is a `guess`. Source [5] puts a depth into a different location, and then the two values do not overlap.

#### Short lines of depths

A drawing area can end after the stride of the depth buffer. A depth has the place `start + (y * stride + x) * 2`, so it is then in a later line. `documented` [Sequence of the depths](graphics-memory.md#sequence-of-the-depths)

If the area is not wider than the stride, each of its pixels still has its own depth. An example is an area from (416, 208) to (479, 271) with a stride of 64. The menu of a custom firmware draws a cube there. Its depths have addresses in the first lines of the same picture. The renderer reads and writes them at these addresses.

These draws are a fault, because the sequence of the pixels can have an effect, and we do not know this sequence on a console:

- The area is wider than the stride, so two of its pixels have the same depth.
- The draw writes colors between its first and its last depth. The renderer uses the depths of all lines from line 0 for this comparison.

### Texture filter

`documented` [5]. These facts are for through mode, where the coordinates are in texels.

- The GE uses 4 bits after the point of a coordinate, and it drops the other bits toward 0. Thus -0.9 / 16 is 0. The nearest filter then ignores the 4 bits. `documented` [32]
- The linear filter mixes the four texels with the nearest centers. It uses the 4 bits for the location between them. It mixes the two texels of each line first, and then the two results. It drops the fraction after each of these steps. `documented` [52]
- If the [level](#texture-levels) is more than 0, the GE uses the filter for a smaller picture. Bit 0 of command `0xC6` selects the linear filter for it.
- With the clamp, a coordinate outside the texture becomes the first or the last texel. Without it, the texture repeats.
- A line from the first to the second corner of a rectangle can go up on the screen. Then the texture is turned: U changes with Y, and V changes with X.

This picture shows the same texture of 8 x 8 texels with the nearest filter on the left and the linear filter on the right. Each texel is two pixels wide and high, and the picture is enlarged:

![Two squares with the same colors: large steps on the left and smaller steps on the right](../pictures/texture-filters.png)

The edge on the right has mixed colors of the opposite side, because the texture repeats.

The picture is from our emulator and not from a console. It shows two checks of the program [`shading`](../feature-suite.md#shading). This command makes it again:

```sh
python3 -I tools/doc_pictures.py --console FOLDER --only texture-filters
```

### Texture levels

`documented` [5]

A texture can have 8 levels. Usually, each level is a smaller copy of the one before it. Command `0xC8` selects how the GE calculates the level. All numbers here are in 1/16 level.

| Mode | Level |
|---|---|
| 0, automatic | log2(change) - log2(Q) + bias. `documented` [33] |
| 1, constant | bias |
| 2, slope | log2(slope) - log2(Q) + 16 + bias. `documented` [34] |
| 3 | The same as mode 1 |

- The change is for one pixel to the right or one pixel down, in texels of level 0. It comes from the integers of the [texture coordinates](#texture-coordinates-of-a-pixel). The GE uses the largest of the four changes of S and T, before the division by Q. In through mode, Q is 1.
- The logarithm has 4 bits after the point. Between two powers of 2, it is linear.
- Bit 2 of command `0xC6` lets the GE use the smaller levels. Without it, the GE uses only level 0.
- With bit 1, the GE mixes two levels. The 4 low bits are the part of the smaller level, and the result has no fraction. Without bit 1, the GE uses the nearest level, and 1.5 becomes 2.
- The last level of command `0xC2` is the limit. A level below 0 is level 0.
- Each level has its own address, stride and size. The GE multiplies S and T by the size of the level.
- If each level has its own palette, the number of the level is above the bits of the index. Level n adds n * 16 to an index of 4 bits, and n * 256 to one of 8 bits. After the end of the palette, the number starts at 0 again. `documented` [35]

**The Q of a triangle.** Four adjacent pixels of a line use the same Q for the level. The X of the first one is a multiple of 4. `documented` [5] and [36]

- The second pixel gives Q, in the direction in which the GE draws the line. It is the center of this pixel, also if the scissor area does not contain it.
- If the second pixel is outside the triangle, the first pixel in the triangle gives Q, in the same direction.
- The direction is from left to right. It is from right to left if the values start at the corner on the right. See [Smooth colors](#smooth-colors).
- The coordinates S / Q and T / Q still use the Q of each pixel.
- For a line and a rectangle, source [5] uses the Q of each pixel.

The checksum of `exp93` in [52] is equal only with this rule. It is different with the Q of each pixel, of the first pixel or of the third pixel. It is also different if a pixel outside the triangle gives Q. But it is equal if the direction is always from left to right, so only source [5] gives the direction from right to left.

### Texture effects

`documented` [5]. C is the color of the vertices, T is the texel and E is the environment color. The GE ignores the fraction of a result, and a result of more than 255 becomes 255.

| Effect | Color | Alpha |
|---|---|---|
| Modulate | (C + 1) × T / 256 | (C + 1) × T / 256 |
| Decal | ((C + 1) × (255 - alpha of T) + (T + 1) × alpha of T) / 256 | C |
| Blend | ((255 - T) × C + T × E + 255) / 256 | (C + 1) × T / 256 |
| Replace | T | T |
| Add | C + T | (C + 1) × T / 256 |

- If the effect does not use alpha, alpha is C, and the color of decal is T.
- The double color is the double of the value before the division.
- Numbers 5 to 7 operate as add.

### Blending

| Bits | Function in [5] and [6] | Function in [4] |
|---|---|---|
| 0 to 3 | Source factor | Operation |
| 4 to 7 | Target factor | Source factor |
| 8 to 11 | Operation | Target factor |

The sources disagree. We use [5] and [6], because [6] is the library that homebrew programs use. `documented` [5] and [6]

| Factor | Source | Target |
|---|---|---|
| 0, 1 | Target color, and its inverse | Source color, and its inverse |
| 2, 3 | Source alpha, and its inverse | Same |
| 4, 5 | Target alpha, and its inverse | Same |
| 6, 7 | Double source alpha, and its inverse | Same |
| 8, 9 | Double target alpha, and its inverse | Same |
| 10 | Fixed color of command `0xE0` | Fixed color of command `0xE1` |

The operations are add, subtract, reverse subtract, minimum, maximum and absolute difference, from 0 to 5. `documented` [5]

The GE calculates with integers. `documented` [5]

- For add and the two subtractions, each product is (2 × color + 1) × (2 × factor + 1) / 1024, without the fraction. A result below 0 becomes 0, and a result of more than 255 becomes 255.
- A color buffer with 16 bits for each pixel drops the low bits of each color when the GE writes it. It does not round up.
- The next pixel at the same location reads this shorter color. The GE fills its low bits again: it repeats the high bits.
- This also occurs between two shapes of one draw.
- A double alpha can be more than 255, but the inverse of a double alpha is not less than 0. Factors higher than 10 operate as 10.
- The factors have no effect on minimum, maximum and absolute difference. Operations 6 and 7 do not blend.
- The target alpha is 0 in format 5650.
- Blending does not change alpha.

### Dithering

`documented` [5]

Commands `0xE2` to `0xE5` have the rows 0 to 3 of a matrix, and bits 0 to 3 of each row are column 0. Each value is -8 to 7. The GE adds the value from row (Y AND 3) and column (X AND 3) to red, green and blue. Alpha does not change.

- The GE does this after the blending and before the logic operation. Then it changes a result below 0 to 0, and a result of more than 255 to 255. It does not do this between the blending and the dithering.
- Dithering operates with all pixel formats and in clear mode.
- A pixel with alpha 0 also gets the value, although the blending does not change its color. `documented` [37]

### Logic operations

`documented` [5]. N is the new color after the blending, and O is the old color. The GE calculates with 8 bits for each color, and alpha does not change.

| Number | Result | Number | Result |
|---|---|---|---|
| 0 | 0 | 8 | not (N or O) |
| 1 | N and O | 9 | not (N xor O) |
| 2 | N and not O | 10 | not O |
| 3 | N | 11 | N or not O |
| 4 | not N and O | 12 | not N |
| 5 | O | 13 | not N or O |
| 6 | N xor O | 14 | not (N and O) |
| 7 | N or O | 15 | All bits 1 |

### Pixel tests

`documented` [5]

- The sequence is alpha test, fog, color test, stencil test, depth test. A pixel that fails the alpha test or the color test changes no buffer.
- The alpha test and the color test have the new value on the left side of the comparison. The stencil test has the reference on the left side.
- The mask of a test is for the two values.
- The stencil value of a pixel is its alpha in the color buffer. In format 5650 it is always 0, and nothing changes it.
- Only a pixel that passes all tests changes the color and the depth. The stencil operation also changes the pixels that fail the stencil test or the depth test.
- The write mask of alpha is also for the stencil value.
- The write masks have 8 bits for each color. A format with fewer bits uses the high bits of the mask.

### Stencil operations

Bits 0 to 2 are for a stencil failure, bits 8 to 10 for a depth failure, and bits 16 to 18 for a pass. `documented` [5] and [6] Source [4] has a different sequence.

The operations are keep, zero, replace, invert, increment and decrement, from 0 to 5. `documented` [4] and [5]

`documented` [5]

- Numbers 6 and 7 operate as keep.
- Replace writes the reference without the mask.
- Increment and decrement change the lowest bit of alpha that the format has. They stop at the largest value and at 0.

### Texture

`documented` [4], [5] and [6]

| Number | Name | Argument |
|---|---|---|
| `0xA0` to `0xA7` | Address of each level | Bits 0 to 23 of the address |
| `0xA8` to `0xAF` | Stride of each level | Bits 0 to 15: pixels. Bits 16 to 19: bits 24 to 27 of the address |
| `0xB0`, `0xB1` | Palette address | Bits 0 to 23. Bits 16 to 19: bits 24 to 27 of the address |
| `0xB8` to `0xBF` | Size of each level | Bits 0 to 3 and 8 to 11: width and height as powers of 2 |
| `0xC0` | Mapping | Bits 0 and 1: coordinates, matrix or environment. Bits 8 and 9: input of the matrix |
| `0xC1` | Lights of the environment | Bits 0 and 1. Bits 8 and 9 |
| `0xC2` | Mode | Bit 0: swizzled. Bit 8: one palette for each level. Bits 16 to 18: last level |
| `0xC3` | Format | See the next list |
| `0xC4` | Load the palette | Bits 0 to 5: number of 32-byte blocks. The palette has 1024 bytes, and a load stops at its end |
| `0xC5` | Palette format | Bits 0 and 1: format. Bits 2 to 6: shift. Bits 8 to 15: mask. Bits 16 to 20: start, divided by 16 |
| `0xC6` | Filter | Bits 0 to 2: for a smaller picture. Bit 8: for a larger picture |
| `0xC7` | Clamp | Bit 0: U. Bit 8: V |
| `0xC8` | Level | Bits 0 and 1: automatic, constant or slope. Bits 16 to 23: bias in 1/16 level, with a sign |
| `0xC9` | Effect | Bits 0 to 2: effect. Bit 8: use alpha. Bit 16: double the color |
| `0xCA` | Environment color | A color |
| `0xCB` | Clear the [texture cache](#texture-cache) | |
| `0xCC` | Wait for the end of a copy | |
| `0xD0` | Slope of the level | A floating-point number |

- Formats 0 to 3 are the pixel formats. Formats 4 to 7 are indexes of 4, 8, 16 and 32 bits. Formats 8, 9 and 10 are DXT1, DXT3 and DXT5.
- The effects are modulate, decal, blend, replace and add, from 0 to 4.

### Texture data

`documented` [5]

- A line has a multiple of 16 bytes. The GE uses 11 bits of the stride and ignores the smaller part. A stride of 0 operates as 16 bytes.
- An index of 4 bits has the left texel in the low bits.
- The GE uses 9 bits of a texel coordinate. Thus a larger texture shows only its first 512 texels in each direction.
- Color number = ((index >> shift) AND mask) OR start. After the end of the palette, the number starts at 0 again.
- A swizzled texture has blocks of 16 bytes and 8 lines. The blocks of the first 8 lines come first, from left to right.

### Texture without memory

- If a texture starts at an address without memory, the GE continues. This is `inferred` from the browser of firmware 6.61. Its keyboard, menus and settings draw surfaces with a texture at address 0, and these screens operate on a console.
- The texels are 0. This is a `guess`. With a palette, they then show the color for the index 0. The value was not visible in the browser: 79 pictures were equal with texels of `0x00` and of `0xFF`.

The emulator gives a warning with the address. A texture that starts in the memory and ends after it is a fault, because we saw no program that uses one.

### Compressed textures

`documented` [5]. The formats have blocks of 4 x 4 texels. The switch for swizzled textures has no effect on them.

| Bytes | Contents |
|---|---|
| 0 to 3 | One byte for each line. The left texel has the lowest 2 bits |
| 4 to 7 | Two colors of 16 bits. Red is in bits 11 to 15, green in bits 5 to 10 and blue in bits 0 to 4 |
| 8 to 15 | DXT3: 4 bits of alpha for each texel. DXT5: 3 bits for each texel, and then two alpha values |

- The low bits that a color or an alpha value does not have are 0. All other formats repeat the high bits.
- Numbers 0 and 1 are the two colors. If the first color is larger, numbers 2 and 3 are the mixtures 2:1 and 1:2.
- If the first color is not larger, number 2 is the mean value. Number 3 is black, and in DXT1 it has alpha 0.
- In DXT5, numbers 0 and 1 are the two alpha values. If the first value is larger, the other six numbers are steps between them. If not, there are four steps, and then 0 and 255.

### Texture cache

`documented` [57], from measurements on a console. The renderer does not emulate this cache.

- The GE reads textures through a cache of 8 KiB. It has 64 lines of 16 bytes x 8 rows of the texture, so a line is one block of a swizzled texture.
- There are 16 sets of 4 lines. The GE replaces the line of the set that it did not use for the longest time.
- The cache finds a line only by its column, its row and the level. It does not compare the address, the stride, the format or the palette. Thus a different texture can get the bytes of the texture before it.
- The GE reads a line from the memory when a pixel first needs it. The bytes then stay until the clear of the cache, or until the GE replaces the line.
- DXT textures are in the cache with 32 bits for each texel. The palette is not in this cache.

The number of the set has 4 bits. The column is in units of 16 bytes, and the row is in units of 8 rows.

| Bits of a texel | Low bits | High bits |
|---|---|---|
| 32 | 3 bits of the column | 1 bit of the row |
| 8 or 16 | 2 bits of the column | 2 bits of the row |
| 4 | 1 bit of the column | 3 bits of the row |

**Clear.** Only command `0xCB` clears the cache. These do not clear it:

- Command `0xCC`. It makes the GE wait for a copy.
- The start or the end of a list.
- A write of the CPU, a copy, or a draw into the texture.
- A change of a texture register.

**When it is visible.** One of these conditions is necessary, without `0xCB` between the two steps:

- A draw changes the texture that it reads, or that a later draw reads. A usual example is a blur in the same buffer.
- The CPU or a copy changes a texture that the GE read before.
- A list selects a different texture.

| Program | Can it show the difference? |
|---|---|
| Firmware 1.50, the start and the XMB | No. In a run of 1,756 frames, we examined the first 40,000 draws with a texture. All three conditions had a count of 0. The lists sent `0xCB` 74,907 times. `inferred` from these lists |
| Programs with the library of pspsdk | Usually not. The library sends `0xCB` when it selects a texture or its mode. `documented` [58] But a draw into its own texture can show it |
| Final Fantasy Type-0 | Yes. It draws a buffer of 16 x 16 pixels onto itself three times. Without the cache, 177 pixels are different. `documented` [57] and [59] |
| Split Second | Yes, in its blur. `documented` [57] |
| Job `exp174` 0 in [52] | Yes. It has three draws into their own texture, and `0xCB` only before the first one. Our checksum is different. Job 1 has `0xCB` between the draws, and our checksum is equal |

We did not examine other firmware versions or other games.

**Not known.** In a draw into its own texture, the GE writes the pixels a short time after it reads the texels. Source [57] does not know the full rule for this delay. The sequence of the pixels in a triangle is also necessary for an exact result.

## Emulation

The modules are in `crates/psp-core/src/graphics_engine`.

- `mod.rs` has the registers and the interrupt.
- `list.rs` runs the lists.
- `state` keeps the last command of each number, the matrices and the palette. Its functions give the values of each command to a renderer. It does not draw.
- `vertices.rs` decodes the vertices, with or without indices.
- `vertex_layout.rs` finds the parts of a vertex. `vertex_number.rs` has their number formats.
- `morph.rs` mixes the morph vertices.
- `changes.rs` finds the memory that the renderer changed.
- `copy.rs` copies rectangles. It does not use the renderer.
- `open_shape.rs` keeps the vertices for the [next part of a shape](#next-part-of-a-shape).
- `single_vertex.rs` makes the shapes of the commands `0xF0` to `0xF9`.
- `drawing.rs` gives the work to the renderer. See [Renderer](#renderer).

The calculations of the triangles of [Curved surfaces](#curved-surfaces), [Bones](#bones), [Transformation](#transformation), [Clipping](#clipping), [Light](#light), [Texture coordinates](#texture-coordinates) and [Fog](#fog) are in a small reference in `crates/psp/tests/reference`. It is only for tests. See [testing.md](../testing.md#calculations-on-the-gpu). It does not clip lines, and it does not make the lines or points of a surface. If W is 0, the reference draws nothing. This is a `guess`.

These commands stop the machine: `0x07`, and `0xF7` if one of the commands `0xF0` to `0xF9` is not 0. Commands `0x04` to `0x06` also stop it if there is no renderer. Commands `0x04`, `0x07` and `0xC4` continue if their number of items is 0, because there is nothing to do.

- A list takes no time. It runs to its end or to the stall address during the write to the register. This is a `guess`.
- A signal or finish command sets its cause immediately. This is a `guess`.
- A list that is longer than the main memory is a fault, because it has a loop.
- A third nested call, a return without a call and an unknown command are faults. On a console, they possibly set bit 3 of the causes.
- A saved state from before the two values of each matrix has only the values for the draws. The registers then show these values.
- A list address or stall address that is not a multiple of 4 is a fault.
- The reset ends immediately. It stops the list, and it clears the causes and the enabled causes. All other registers keep their values.
- Register `0x1D400004` gives 0. This is a `guess`.
- At the start, each command register has its number and the argument 0. All other registers are 0. This is a `guess`.
- A vertex type without a position is a fault. In through mode, normals, weights, morph vertices and texture coordinates of 8 bits are also faults. Unknown bits and unknown colors are faults in the two modes.
- A vertex without a color has the ambient color of the material. This is a `guess`.
- A primitive with a texture but without texture coordinates is a fault, because we do not know the result. This is not true for a texture mode that uses the position, the normal or the lights. In clear mode, the texture has no effect.
- A vertex address must be a multiple of the largest element of the vertex. A different address is a fault.
- The palette is 0 at the start. This is a `guess`. A palette address outside the memory is a fault.
- These copies are faults: a stride of more than 1024, an area outside the memory, and a line that changes pixels of its own source before it reads them.
- A [single vertex](#single-vertex) with only zeros gives a warning and draws nothing. This is a `guess`.
- These parts of a single vertex are faults: the switches 11 to 17, a texture in through mode, and a texture with a Q that is not 1.
- A single vertex and a usual shape do not continue each other. A change of the state in an incomplete shape of single vertices is a fault, as for the usual shapes. This is a `guess`.
- With flat shading, the last single vertex gives the color and the second color, and the fog is smooth. This is `inferred` from the usual shapes.

### Renderer

`renderer.rs` has the trait `Renderer`. A renderer draws with the state, and it does not read commands. `crates/psp` has a renderer that uses the GPU. See [design.md](../design.md#renderer). The tests of `psp-core` use one that only keeps a record of its calls.

- `draw` receives a primitive, its decoded vertices, the state and the memory. The renderer reads the buffers and textures from the memory.
- `write_back` writes the buffers in one area to the memory. The engine calls it before a copy, a draw, a palette load or a command that uses this area. A read or write by a different part also starts it. See [Closed graphics memory](../design.md#closed-graphics-memory).
- The CPU can change the memory after `write_back`. Thus the renderer must read the buffers again at the next draw.

The CPU does not run during a list. Thus, without [fast stalls](#fast-stalls), the CPU and the scanout always see complete pixels in the memory.

`changes.rs` finds the textures that read a changed buffer. It compares the full memory areas, so it sometimes calls `write_back` when this is not necessary. It does not find two draws that use the same memory with a different format or stride. The renderer must find this. It can write the first buffer back during `draw`.

### Fast stalls

A program can move the stall address after each draw. If it also reads the graphics memory each time, the many calls of `write_back` take time. With the option `--fast-stalls`, a list that waits at the stall address keeps its pixels on the GPU. `Stalls` selects the behavior, and the exact one is the default.

- The pixels go to the memory when the list ends, stops or gives a signal or finish cause. This is also true for a reset.
- They also go to the memory before a copy, a texture or a palette load that reads them.
- The risk: a program that reads the pixels while the list waits sees old pixels. The scanout also reads old pixels then.
- If the CPU writes to a buffer while the list waits, the next `write_back` can replace these bytes with older ones.

That programs do not do this is a `guess`. Firmware 1.50 gives the same pictures with the two behaviors during its start.

## Open questions

- **Does command `0xFF` do nothing?** Run it with the arguments 0 and 0xFFFFFF. Compare all registers, the causes and the color buffer before and after it.
- **What do command `0x26` and the front face of a surface change?** Draw a flat surface and its mirror image. Use all values of the commands `0x26`, `0x38`, `0x1D` and `0x9B`, with and without light. Compare the pixels.
- **Does the GE have a limit for the size of a surface?** Draw a spline with 255 x 255 control points and 127 x 127 divisions. Read the last rows, and see if the list ends.
- **How many times, and in which sequence, does the GE draw the points of a surface?** Draw a surface of points with an addition to the old color, and read the colors. Then draw one with points of different colors at the same position.
- **Does a single vertex with only zeros draw a point?** Fill the color buffer with a known color. Set the commands `0xF0` to `0xF9` to 0, with and without through mode and with different offsets, and look for a changed pixel. Then set `0xF6` to a color and do it again.
- **What do the other switches of a single vertex do?** Draw a line and a triangle with each of the bits 11 to 17 of `0xF7`. Do it with corners outside the screen and with a depth outside the range.
- **Which texture does a single vertex have in through mode, or with a Q that is not 1?** Draw a fan with different values of Q for its corners, and read the texels.
- **Which texels does a texture without memory have?** Fill the color buffer with a known color. Draw a rectangle with a texture of 32 bits at address 0, and copy the texels without a change. Clear the texture cache before each draw. Read the pixels, and see if the list ends and if an error cause is set. Do it again at `0x04800000` and at the end of the main RAM, and after a draw with a different texture. Then use a texture that starts 256 bytes before the end of the main RAM.
- **What occurs between two single vertices?** Change the state, or draw a usual shape, before the last vertex of a line. Then read the pixels.
- **How does a copy move a line onto itself?** Copy a line with known pixels one pixel to the right, and read it.
- **Which normal does a vertex without a normal have?** Source [5] uses the last normal of an earlier vertex, and we use 0, 0, 0. Draw a vertex with a normal and then one without it, with a light.
- **Which numbers does the GE use for 1 / area?** Draw smooth lines with each length, and smooth triangles with many different areas. Compare them with the steps of [Smooth colors](#smooth-colors), and make a table of the differences.
- **Which state does a shape in two parts have?** Draw two vertices of a triangle, and change one part of the state: a matrix, the offset, the color of the material, the blending or the culling. Then draw the last vertex with primitive 7, and read the pixels. Do it also with a curved surface, a copy, a palette, or the end of a list between the two parts.
- **Does the vertex address move after a surface with less than 4 control points?** Draw one with 3 x 4 points, and read the address.
- **Which direction does a light have if it is exactly at the vertex?** Draw a point at (0, 0, 0) with a white point light at the same position, a constant attenuation of 1 and only diffuse light. Use the normal (0, 0, 1). With L = (0, 0, 1), the point is white. With L = 0, it is black. Do it again with a spot light with the direction (0, 0, 1).
- **What is the half vector if the light is opposite to the viewer?** Turn the view, so that E is (1, 0, 0). Use a directional light at (-1, 0, 0) with only specular light, a power of 1 and the normal (-0.6, 0, 0.8). With H = (0, 0, 1), the point has light. With H = 0, it is black.
- **Which color does a vertex without a color have?** Draw a point in through mode with different colors of the material.
- **What does a texture do without texture coordinates?** Draw a rectangle with a texture and a vertex type without coordinates.
- **Which weights do the bones use with morph vertices?** Draw a point with two bones and two morph vertices. Give the morph vertices different weights for the bones.
- **Which color does a clipped line have without smooth shading?** Draw a line with two colors through the plane Z = -W, with the last vertex in front of the plane and behind it.
- **Does our console have the documented [sequence of the depths](graphics-memory.md#sequence-of-the-depths)?** The [proposed measurement](../depth-sequence.md#measurement) gives the answer.
- **What does a draw write if the color and the depth have the same address?** Clear the depth of one pixel with the two addresses equal, and read the graphics memory through all its address ranges.
- **Which value is on the left side of each pixel test?** Draw with the comparison "less" and a reference that is one more and one less than the value. Do this for the alpha test and the stencil test. For the depth test, do the same with the old depth.
- **Is the mask of a pixel test for the two values?** Use a reference with bits that the mask does not have, and the comparison "equal".
- **How does a stencil operation change each format?** Do numbers 0 to 7 on all alpha values of formats 4444, 5551 and 8888. Then read alpha. Examine if replace uses the mask, and if increment changes by one step of the format.
- **What is the stencil value in format 5650?** Compare it with 0 and with 255, and draw a color if it is equal.
- **What does the write mask do in a 16-bit format?** Set one bit of the mask at a time, and find the bits that stay.
- **Which test is first?** Draw pixels that fail two tests at the same time. Use a different stencil operation for each result, and read alpha and the depth.
- **What does each logic operation do?** Draw all 16 numbers on a buffer with 32 bits and on one with 16 bits. Use colors with all pairs of bits.
- **Do many transparent layers become darker with dithering?** Use format 5650, usual alpha blending and a dither matrix with -4, -3, 0 and 3. Start with a color of 82, and draw 40 layers with a color of 102 and an alpha of 4. With our rules, the pixels with -4 and -3 become 0, and the others stay 82. A game draws its smoke in this way, and our picture has a pattern of dark pixels.
- **How does the GE round when it blends?** Draw all pairs of a color and a factor on a buffer with 32 bits. Then do two draws on the same pixels of a buffer with 16 bits, and compare the result.
- **How does the GE round the steps of DXT5?** Draw a texture with all eight numbers and different pairs of values, and read alpha.
- **How long after the read of a texel does the GE write the pixel?** Draw rectangles of different widths into their own texture. Give each pixel a different line of the cache, and read which pixels have the old value.
- **What does a reset change?** Write the commands and the matrices, reset the GE, and read them.
- **What is the difference between `0x1D400300` and `0x1D400304`?** Read both with enabled and disabled causes.
- **Which errors set bit 3 of the causes?** Run a third nested call, a return without a call and an unknown command.
- **Do bits 8 and 9 of the run register stay after a write of 1?** End a list in a call and write 1. Then read the register.
- **Does a conditional jump clear bit 1 of the run register?** Read the register after the jump.
- **How long does a list take?** The [GE time recorder](../../tools/ge_time_record/README.md) measures the cost of vertices, pixels, textures and copies. It did not run on a console yet.
- **Which positions are outside the screen coordinates?** Draw triangles near 0 and near 4096, in steps of 1/16 pixel.
- **What does the GE do if W is 0?** Draw a triangle with one such vertex.
- **Which light of command `0xC1` gives S?** Draw a texture in mode 2 with two different lights.
- **What does command `0x15` do?** Draw the same triangle with different values.
- **What does command `0x25` do with triangles, rectangles and points?** Draw each shape with the switch on and off, with blending that shows the alpha. Compare the pixels and the alpha.
- **What does a texture do with a smooth line?** Draw a smooth line with a texture that has a different color and alpha in each texel. Do this with each texture effect, and read the colors.

## Sources

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), "GraphicsEngine I/O Registers"
2. The module `ge.prx` of firmware 1.50
3. uOFW, [`src/kd/ge/ge.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/ge/ge.c) and [`include/common/hardware.h`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/include/common/hardware.h). They describe a later firmware
4. YAPSPD, [chapter 11](http://hitmen.c02.at/files/yapspd/psp_doc/chap11.html), "3D Graphics Processing"
5. PPSSPP 1.18.1, [`GPU`](https://github.com/hrydgard/ppsspp/tree/v1.18.1/GPU): `GPUState.h`, `ge_constants.h`, `GPUCommon.cpp` and the files in `Software`
6. PSPSDK, [`src/gu`](https://github.com/pspdev/pspsdk/tree/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/gu)
7. JPCSP, [`MMIOHandlerGe.java`](https://github.com/jpcsp/jpcsp/blob/00ac4d6daedd89c0492093ae83fb0d3d819af414/src/jpcsp/memory/mmio/MMIOHandlerGe.java#L677-L678)
8. PPSSPP, `GPU/Common/SplineCommon.cpp`, the changes for [Bezier surfaces](https://github.com/hrydgard/ppsspp/commit/04c03ad9226285ea1967752f3572f3a815d037cc) and [splines](https://github.com/hrydgard/ppsspp/commit/cadf5d8b2dcd05d483ab3b4ae48911735eb9c67a), and the change that added the [parts 0 and 1 of each step](https://github.com/hrydgard/ppsspp/commit/410a17443a87234dc93d65d65d80ad91041dd8bf), of 2026-10-01
9. PPSSPP, the change for a [normal of 0](https://github.com/hrydgard/ppsspp/commit/201e1be9efc59750896ba3c6707cc630bba00917) of 2026-11-04
10. PPSSPP, the change for the [direction to the viewer](https://github.com/hrydgard/ppsspp/commit/6f6d3e2a81f473c0aac90e82b66ea8ab17951a25) of 2026-09-30
11. PPSSPP, the change for the [light vector of environment textures](https://github.com/hrydgard/ppsspp/commit/a6849661ba4b657a23702b58d6c9258d4f091bc9) of 2026-09-30
12. PPSSPP, the changes for the limits of [Z](https://github.com/hrydgard/ppsspp/commit/f48251c90ab28be311ac9d86989764bf507afdbc) of 2026-09-30 and of [X and Y](https://github.com/hrydgard/ppsspp/commit/20620da37f61274b8cb10da46ea49265271b7acc) of 2026-10-02
13. PPSSPP, the changes for the [near plane](https://github.com/hrydgard/ppsspp/commit/3d4f945054a24c5880e284d7163b2e22e0f0d92e) of 2026-09-30 and for a [vertex on it](https://github.com/hrydgard/ppsspp/commit/8ca6f7697fb828f407d8d6c0384a9913c7c5e561) of 2026-10-02
14. PPSSPP, the change for the [sums of the matrices](https://github.com/hrydgard/ppsspp/commit/913777f948be1ffb5e1490482bfd910e45c48b49) of 2026-09-30
15. PPSSPP, the change for the [precision of the depth](https://github.com/hrydgard/ppsspp/commit/64fce1bb3fda82bf7c15c220e889856a56d7371e) of 2026-09-30
16. PPSSPP, the change for [X, Y and the center of a pixel](https://github.com/hrydgard/ppsspp/commit/3bf25586bd43f8b7bd5e30ef7ace85413cbcca37) of 2026-09-30
17. PPSSPP, the changes for the [depth](https://github.com/hrydgard/ppsspp/commit/df8f1663dd904d37172564033a32eeedeed3e2eb) and the [colors](https://github.com/hrydgard/ppsspp/commit/0f2b5613fbfff1f0305a8483afa8515baf0aefdd) in a triangle of 2026-09-30
18. PPSSPP, the change for a [normal of 0 with a light](https://github.com/hrydgard/ppsspp/commit/ecaa961850f44f7d70ade7f92bc2c5206276f03c) of 2026-10-02
19. PPSSPP, the change for a [light without a direction](https://github.com/hrydgard/ppsspp/commit/5aa0faa340bead1a0a73190982e92b8aedabd055) of 2026-10-02
20. PPSSPP, the change for the [limit of a power](https://github.com/hrydgard/ppsspp/commit/dcaa4d5f167d7a277bffd62e0c877765873d974b) of 2026-10-05
21. PPSSPP, the changes for the [lines of a power](https://github.com/hrydgard/ppsspp/commit/d7a96875fb6413131c436aaf9bea2768b89b02eb) of 2026-09-30, and for the [bits of its product](https://github.com/hrydgard/ppsspp/commit/e0737c0ac2b64b2f300a243f89e621b78501b6f3) of 2026-10-01
22. PPSSPP, the changes for the strengths of [diffuse light](https://github.com/hrydgard/ppsspp/commit/eb5fad4e1050c4004d82d430fad6e45f0a5e62ac) of 2026-09-30, and of [spot lights](https://github.com/hrydgard/ppsspp/commit/c6d345f2fd88dbd44ad1ca8b949662a602206d96) of 2026-10-01
23. PPSSPP, the change for the [double second color](https://github.com/hrydgard/ppsspp/commit/85d788db065adbee2500ee554a69af7a85a6b5ad) of 2026-10-01
24. PPSSPP, the changes for the [fog value](https://github.com/hrydgard/ppsspp/commit/bc8a1370e3730f1f92c847c98990986e70184336) of 2026-10-01, and for the [level of a vertex](https://github.com/hrydgard/ppsspp/commit/c35f7527a3413be8c9e1913c73546b6cdcb0850f) of 2026-09-30
25. PPSSPP, the change for the [colors and the fog of a new vertex](https://github.com/hrydgard/ppsspp/commit/61c74786792c92db57e977e8b828fcf9ab0935c2) of 2026-10-01
26. PPSSPP, the change for the [texture matrix](https://github.com/hrydgard/ppsspp/commit/abd4c21b9b55f6d19e9a2de1618c7dc48964d2e9) of 2026-09-30
27. PPSSPP, the change for a [Q of 0 or less](https://github.com/hrydgard/ppsspp/commit/763bcde73e73b3f0b2cb0ee0466ffbd2bcdbcf5a) of 2026-10-09
28. PPSSPP, the change for the [bones and the morphing](https://github.com/hrydgard/ppsspp/commit/0f0e31e373d4069e4566cc6df513ef3d24821a91) of 2026-10-01
29. PPSSPP, the change for the [clipping at the near plane](https://github.com/hrydgard/ppsspp/commit/524fac1c32c9c66a94232ded7a0b7e8d11f52ef7) of 2026-09-30
30. PPSSPP, the change for the [morphing of colors and of weights](https://github.com/hrydgard/ppsspp/commit/23acecbe307b1e33603875b2c833791a4ad8eb2d) of 2026-10-01
31. PPSSPP, the changes for [turned rectangles](https://github.com/hrydgard/ppsspp/commit/f5bfa778415c3ddd15835051225edcff507796fa) and for [rectangles with a different W at each corner](https://github.com/hrydgard/ppsspp/commit/9bca02467419410469f35f070b2645b526ed0b50) of 2026-10-01
32. PPSSPP, the change for the [coordinates of a texel](https://github.com/hrydgard/ppsspp/commit/15467e24c4a630b9115f88d05577226cefead952) of 2026-09-30
33. PPSSPP, the change for the [automatic level](https://github.com/hrydgard/ppsspp/commit/15a2543bccfe1635d05e5da0305eab50b3a44a7c) of 2026-10-01
34. PPSSPP, the change for the [level from the slope](https://github.com/hrydgard/ppsspp/commit/a75df22ddce56437108a2ed5192359cb6918b861) of 2026-10-01
35. PPSSPP, the change for the [palette of each level](https://github.com/hrydgard/ppsspp/commit/347f3668ac95001eeb80d27f3a4b5a456088caa6) of 2026-10-01
36. PPSSPP, the change for the [Q of a level](https://github.com/hrydgard/ppsspp/commit/8d8fc726a5f6799120fcc2afc22db23ea826870b) of 2026-10-01
37. PPSSPP, the change for [dithering with alpha 0](https://github.com/hrydgard/ppsspp/commit/8b3f3b20def9ac4de246a469f2881f1280df46ab) of 2026-10-01
38. PPSSPP, the change for the [diamond of a line](https://github.com/hrydgard/ppsspp/commit/5dba44d0c30f3be82de5d9b02b72b13e89b49b02) of 2026-10-01
39. PPSSPP, the change for [lines along Y](https://github.com/hrydgard/ppsspp/commit/47261f8b867c38be8bae19a59100b314930ddbaf) of 2026-10-01
40. PPSSPP, the change for the [corners of a diamond](https://github.com/hrydgard/ppsspp/commit/683f593de57f23e93c7a1c5a2d17b3ee880baf9b) of 2026-10-02
41. PPSSPP, the change for the [colors of a line](https://github.com/hrydgard/ppsspp/commit/6fe7d5d35c123234d03b37f63845a032ac288cf0) of 2026-10-01
42. PPSSPP, the change for the [depth of a line](https://github.com/hrydgard/ppsspp/commit/0357baf1b7671ed2bd67a0d97caf6035ad20c0a8) of 2026-10-02
43. PPSSPP, the change for the [texture coordinates of a line](https://github.com/hrydgard/ppsspp/commit/3fcce3895e91b1bf646c6a182e16ce60c207ca73) of 2026-10-02
44. PPSSPP, the change for [smooth lines](https://github.com/hrydgard/ppsspp/commit/e21af05123a0e51bd7df240174097364094a6e5a) of 2026-10-01
45. PPSSPP, the change for the [alpha of smooth lines](https://github.com/hrydgard/ppsspp/commit/2fc53315a61e54ee0c0c6ae7a39e12c955967d45) of 2026-10-01
46. PPSSPP, the change for the [lines of a surface](https://github.com/hrydgard/ppsspp/commit/159851b83631eb6304fd513c424563d82201617c) of 2026-10-02
47. PPSSPP, the change for the [last line of a patch](https://github.com/hrydgard/ppsspp/commit/7adf0c15ee98686c41db0715020fc589f5458da2) of 2026-10-20
48. pspautotests, the programs and the pictures [`bezier`](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/gpu/primitives/bezier.cpp) and [`spline`](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/gpu/primitives/spline.cpp)
49. pspautotests, the program and the picture [`indices`](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/gpu/primitives/indices.cpp)
50. PPSSPP, the change for the [size of an index](https://github.com/hrydgard/ppsspp/commit/16ea2cbf88e48646c66a0621aa8cc0e89c6c2322) of 2026-09-28
51. pspautotests, the program and the picture [`triangle`](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/gpu/triangle/triangle.c)
52. pspautotests, the [exact](https://github.com/hrydgard/pspautotests/tree/46f66ae/tests/gpu/exact) tests of 2026. See [Console checksums](../testing.md#console-checksums)
53. pspautotests, the program and the picture [`continue`](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/gpu/primitives/continue.cpp)
54. pspautotests, the program and the picture [`immediate`](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/gpu/primitives/immediate.cpp)
55. pspautotests, the program and the values [`fog`](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/gpu/commands/fog.cpp)
56. pspautotests, the programs, pictures and texels of the [texture matrix](https://github.com/hrydgard/pspautotests/tree/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/gpu/texmtx)
57. PPSSPP documentation, [texture cache](https://www.ppsspp.org/docs/psp-hardware/gpu/texture-cache/). The author measured this on a console
58. pspsdk, [`sceGuTexImage.c`](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/gu/sceGuTexImage.c#L36) and [`sceGuTexMode.c`](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/gu/sceGuTexMode.c#L29)
59. PPSSPP, the [report about Final Fantasy Type-0](https://github.com/hrydgard/ppsspp/issues/20104)
60. PPSSPP documentation, [image formats](https://www.ppsspp.org/docs/psp-hardware/gpu/image-formats)
61. pspautotests, the [report about the matrix registers](https://github.com/hrydgard/pspautotests/issues/190). The author measured this on a console, with comments of 2022-08-28, 2022-09-06 and 2022-09-27
62. pspautotests, the program and the results [`get`](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/gpu/ge/get.cpp)
