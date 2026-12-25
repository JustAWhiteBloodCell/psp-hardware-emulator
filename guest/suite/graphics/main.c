/* Draws with the graphics engine and reads the pixels. See docs/feature-suite.md#graphics */
#include <pspkernel.h>
#include "../common/report.h"
#include "areas.h"

PSP_MODULE_INFO("SuiteGraphics", PSP_MODULE_USER, 1, 0);

enum { CHECKS = 63 };

static void examine(void)
{
	examine_lists();
	examine_shapes();
	examine_transformation();
	examine_pixels();
	examine_textures();
}

START_PROGRAM("graphics", CHECKS, examine)
