/* The specular light as a second color, after the texture.
 * See docs/hardware/graphics-engine.md#light and #texture-effects */
#include "../common/report.h"
#include "areas.h"
#include "scene.h"

enum { SIDE = 8, FORMAT_8888 = 3, MODULATE = 0, DOUBLE = 1 << 16 };

#define TEXEL 0x604020u
#define DIM_LAMP 0x283C50u
#define SHINE 0x20180Cu
#define BRIGHT_SHINE 0xF0F0F0u
/* Texture coordinates with 16 bits. */
#define TYPE_TEXTURE (2u | TYPE_NORMAL)

struct textured_vertex {
	s16 u, v;
	struct model_vertex model;
};

static u32 texels[SIDE * SIDE] __attribute__((aligned(16)));
static struct textured_vertex corners[2] __attribute__((aligned(16)));

/* Modulate, with the colors 1 or 2 times. */
static u32 modulate(u32 color, int times)
{
	u32 result = 0;

	for (int shift = 0; shift < 24; shift += 8) {
		u32 product = ((color >> shift & 255) + 1) * (TEXEL >> shift & 255) * times / 256;

		result |= (product > 255 ? 255 : product) << shift;
	}
	return result;
}

/* All texels have the same color. */
static void set_texture(u32 effect)
{
	for (int i = 0; i < SIDE * SIDE; i++)
		texels[i] = TEXEL;
	command(TEXTURE, 1);
	command_address(TEXTURE_ADDRESS, TEXTURE_STRIDE, texels, SIDE);
	command(TEXTURE_SIZE, 3 << 8 | 3);
	command(TEXTURE_FORMAT, FORMAT_8888);
	command(TEXTURE_EFFECT, effect);
	for (int i = 0; i < 2; i++) {
		command_float(TEXTURE_SCALE + i, 1);
		command_float(TEXTURE_OFFSET + i, 0);
	}
	command(TEXTURE_CLEAR_CACHE, 0);
}

static u32 draw_shine(int is_separate, u32 effect, u32 shine)
{
	begin_light(DIRECTIONAL | WITH_SPECULAR);
	command(DIFFUSE, MATERIAL);
	command(LIGHT_DIFFUSE, DIM_LAMP);
	command(SPECULAR, MATERIAL);
	command(LIGHT_SPECULAR, shine);
	command(SEPARATE_SPECULAR, is_separate);
	set_texture(effect);
	for (int i = 0; i < 2; i++)
		corners[i] = (struct textured_vertex){
			0, 0, {VERTEX_COLOR, {0, 0, ONE}, {i ? HALF : -HALF, i ? -HALF : HALF, 0}},
		};
	command(VERTEX_TYPE, TYPE_TEXTURE);
	go(VERTEX_ADDRESS, corners);
	command(DRAW, RECTANGLES << 16 | 2);
	run();
	return pixel(SIZE / 2, SIZE / 2);
}

void examine_second_color(void)
{
	u32 first = lit(MATERIAL, DIM_LAMP, FULL);
	u32 second = part(MATERIAL, SHINE, FULL), bright = part(MATERIAL, BRIGHT_SHINE, FULL);

	check("second-color-off", modulate(add_colors(first, second), 1), draw_shine(0, MODULATE, SHINE));
	check("second-color", add_colors(modulate(first, 1), second), draw_shine(1, MODULATE, SHINE));
	check("second-color-double", add_colors(modulate(first, 2), add_colors(second, second)),
	      draw_shine(1, MODULATE | DOUBLE, SHINE));
	check("second-color-limit", add_colors(modulate(first, 1), bright),
	      draw_shine(1, MODULATE, BRIGHT_SHINE));
}
