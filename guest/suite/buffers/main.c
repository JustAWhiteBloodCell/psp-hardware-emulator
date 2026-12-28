/* Uses drawn buffers again in different ways. See docs/feature-suite.md#buffers */
#include <pspkernel.h>
#include "../common/report.h"
#include "areas.h"

PSP_MODULE_INFO("SuiteBuffers", PSP_MODULE_USER, 1, 0);

enum { CHECKS = 48 };

static void examine(void)
{
	examine_turns();
	examine_textures();
	examine_access();
	examine_copies();
	examine_sources();
	examine_many();
	examine_formats();
	examine_ranges();
}

START_PROGRAM("buffers", CHECKS, examine)
