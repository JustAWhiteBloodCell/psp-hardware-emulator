/* Examines morphing, bones and curved surfaces. See docs/feature-suite.md#vertices */
#include <pspkernel.h>
#include "../common/report.h"
#include "areas.h"

PSP_MODULE_INFO("SuiteVertices", PSP_MODULE_USER, 1, 0);

enum { CHECKS = 37 };

static void examine(void)
{
	examine_morphing();
	examine_bones();
	examine_surfaces();
}

START_PROGRAM("vertices", CHECKS, examine)
