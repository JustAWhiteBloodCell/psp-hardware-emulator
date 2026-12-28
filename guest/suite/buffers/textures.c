/* A drawn buffer as a texture for a different buffer, in one list. */
#include "../common/report.h"
#include "areas.h"
#include "targets.h"

enum { SOURCE = 0, OLD_COPY = 1, NEW_COPY = 2 };

void examine_textures(void)
{
	begin_target(SOURCE, 0);
	draw_tiles(0);
	use_colors(OLD_COPY, FORMAT_8888, STRIDE);
	clear(0);
	draw_buffer(SOURCE);
	/* The next draw must not change the first copy. */
	use_colors(SOURCE, FORMAT_8888, STRIDE);
	draw_tiles(1);
	run();
	check("texture-old", PIXELS, count_tiles(OLD_COPY, 0));
	begin_target(NEW_COPY, 0);
	clear(0);
	draw_buffer(SOURCE);
	run();
	check("texture-new", PIXELS, count_tiles(NEW_COPY, 1));
	check("texture-source", PIXELS, count_tiles(SOURCE, 1));
}
