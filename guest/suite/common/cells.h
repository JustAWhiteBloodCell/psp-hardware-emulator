/* Shows one cell for each check. See docs/feature-suite.md#picture */
#ifndef CELLS_H
#define CELLS_H

#include <psptypes.h>

#define CELL_CORRECT 0xFF00C000u
#define CELL_WRONG 0xFF0000E0u
#define CELL_REFUSED 0xFF00C0E0u

void show_cells(int count);
/* Shows the cells again after a program showed a different picture. */
void show_picture(void);
void draw_cell(int number, u32 color);
void draw_border(u32 color);

#endif
