/* Draws the background of a dialog with the graphics engine, and shows one picture after the other. */
#ifndef SCREEN_H
#define SCREEN_H

#include <psptypes.h>

/* No dialog has a large area with one of these colors. */
#define BACKGROUND 0xFF604020u
#define SECOND_BACKGROUND 0xFF206040u

/* Fills the hidden buffer. A dialog then draws into the same buffer. */
void draw_background(u32 color);

/* Gives the number of the examined pixels in the hidden buffer that have a different color. */
u32 count_changes(u32 color);

/* Shows the hidden buffer at the next vertical blank. */
void show_buffer(void);

#endif
