/* Examines light, fog, smooth colors and linear filters. See docs/feature-suite.md#shading */
#include <pspkernel.h>
#include "../common/report.h"
#include "areas.h"

PSP_MODULE_INFO("SuiteShading", PSP_MODULE_USER, 1, 0);

enum { CHECKS = 22 };

static void examine(void)
{
	examine_light();
	examine_fog();
	examine_smooth_colors();
	examine_filter();
}

START_PROGRAM("shading", CHECKS, examine)
