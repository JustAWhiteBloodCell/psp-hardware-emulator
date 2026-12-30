/* Uses the library sceSasCore of the firmware, and examines the samples that it writes to the RAM.
 * See docs/feature-suite.md#sound-synthesis
 *
 * The functions, limits and errors are `documented` in pspsascore.h of PSPSDK:
 * https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/sascore/pspsascore.h
 * The function that loads the library is `documented` for 2.00 and later in psputility_avmodules.h:
 * https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/utility/psputility_avmodules.h
 * docs/formats/adpcm.md has the source of the ADPCM format. */
#include <pspkernel.h>
#include <psputility_avmodules.h>
#include "../common/report.h"
#include "areas.h"
#include "mixer.h"

PSP_MODULE_INFO("SuiteSoundSynthesis", PSP_MODULE_USER, 1, 0);

enum { CHECKS = 97, FIRST_VERSION = 0x02000000 };

/* An older firmware does not have the function that loads the library. There, a call of it gives no
 * error but a random number, so the version must decide. */
static int load_library(void)
{
	int result;

	if (sceKernelDevkitVersion() < FIRST_VERSION) {
		absent("__sceSasInit", start_mixer());
		return 0;
	}
	check("load-avcodec", 0, sceUtilityLoadAvModule(PSP_AV_MODULE_AVCODEC));
	result = sceUtilityLoadAvModule(PSP_AV_MODULE_SASCORE);
	check("load-sascore", 0, result);
	return result == 0;
}

static void examine(void)
{
	if (!load_library())
		return;
	make_samples();
	check("start", 0, start_mixer());
	examine_keys();
	examine_adpcm();
	examine_pitch();
	examine_ends();
	examine_volumes();
	examine_outputs();
	examine_envelope();
	examine_limits();
}

START_PROGRAM("sound-synthesis", CHECKS, examine)
