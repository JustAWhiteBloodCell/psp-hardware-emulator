/* Examines the levels of textures, compressed textures and dithering. See
 * docs/feature-suite.md#texels */
#include <pspkernel.h>
#include "../common/report.h"
#include "areas.h"

PSP_MODULE_INFO("SuiteTexels", PSP_MODULE_USER, 1, 0);

enum { CHECKS = 35 };

static void examine(void)
{
	examine_levels();
	examine_smaller_pictures();
	examine_compressed_textures();
	examine_dithering();
}

START_PROGRAM("texels", CHECKS, examine)
