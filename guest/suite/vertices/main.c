/* Examines morphing, bones, curved surfaces and the limits of a shape. See docs/feature-suite.md#vertices */
#include <pspkernel.h>
#include "../common/report.h"
#include "areas.h"

PSP_MODULE_INFO("SuiteVertices", PSP_MODULE_USER, 1, 0);

enum { CHECKS = 54 };

static void examine(void)
{
	examine_morphing();
	examine_bones();
	examine_surfaces();
	examine_limits();
}

START_PROGRAM("vertices", CHECKS, examine)
