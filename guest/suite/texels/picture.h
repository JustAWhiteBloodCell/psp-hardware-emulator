/* Draws a texture in through mode, from the top left corner of the buffer. */
#ifndef PICTURE_H
#define PICTURE_H

#include "../graphics/draw.h"

#define OLD 0x112233u

enum texture_format { FORMAT_565, FORMAT_5551, FORMAT_4444, FORMAT_8888, INDEX_4, DXT1 = 8, DXT3, DXT5 };

/* Starts a list with the old color, and turns the texture on. The effect is replace. */
void begin_picture(enum texture_format format);
/* The width and the height are powers of 2. The stride is in texels. */
void set_level(int level, const void *texels, int stride, int width_power, int height_power);
/* Shows `texels` x `texels` texels on `pixels` x `pixels` pixels, and waits for the end. */
void draw_picture(int texels, int pixels);

/* One color of `color`, from its lowest byte. */
static inline u32 part(u32 color, int number)
{
	return color >> number * 8 & 255;
}

/* `amount` / `whole` of the second color, and the rest of the first one, without the fractions. */
u32 mix(u32 first, u32 second, u32 amount, u32 whole);

#endif
