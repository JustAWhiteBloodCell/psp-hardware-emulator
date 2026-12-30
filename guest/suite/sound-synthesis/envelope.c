/* The height of the envelope. PSPSDK documents the two linear curves: the height changes by the
 * rate. No source describes the other curves, so they are only measured. */
#include "../common/report.h"
#include "areas.h"
#include "mixer.h"

enum {
	VOICE = 9,
	RATE = 0x10000,
	CHANGE = GRAIN * RATE,
	HALF = HIGHEST / 2,
	CURVES = PSP_SAS_ADSR_CURVE_MODE_DIRECT + 1,
};

struct rates {
	int attack, decay, sustain, release, level;
};

static int height(void)
{
	return __sceSasGetEnvelopeHeight(&core, VOICE);
}

static void play(const struct rates *rates)
{
	start_mixer();
	play_pcm(VOICE, level, SAMPLES, NO_LOOP);
	__sceSasSetADSR(&core, VOICE, PSP_SAS_ADSR_EVERYTHING, rates->attack, rates->decay, rates->sustain,
	                rates->release);
	__sceSasSetSL(&core, VOICE, rates->level);
}

/* The first grain has the delay of the start, so the checks use the subsequent one. */
static int change_of_next_grain(void)
{
	int before = height();

	mix(1);
	return height() - before;
}

static void examine_attack(void)
{
	int heights[PSP_SAS_VOICES_MAX];

	play(&(struct rates){RATE, 0, 0, 0, HIGHEST});
	mix(1);
	measure("attack-first-grain", height());
	check("attack", CHANGE, change_of_next_grain());
	measure("attack-sound", left[GRAIN - 1]);
	check("heights", 0, __sceSasGetAllEnvelopeHeights(&core, heights));
	check("heights-voice", height(), heights[VOICE]);
	check("heights-other-voice", 0, heights[0]);
	play(&(struct rates){HIGHEST, 0, 0, 0, HIGHEST});
	mix(2);
	check("attack-top", HIGHEST, height());
}

static void examine_decay_and_sustain(void)
{
	play(&(struct rates){HIGHEST, RATE, 0, 0, HALF});
	mix(1);
	check("decay", -CHANGE, change_of_next_grain());
	play(&(struct rates){HIGHEST, HIGHEST / 64, 0, 0, HALF});
	mix(2);
	check("sustain-level", HALF, height());
	check("sustain-constant", 0, change_of_next_grain());
	play(&(struct rates){HIGHEST, HIGHEST / 64, RATE, 0, HALF});
	mix(1);
	check("sustain-decrease", -CHANGE, change_of_next_grain());
	play(&(struct rates){HIGHEST, HIGHEST / 64, RATE, 0, HALF});
	check("sustain-mode", 0,
	      __sceSasSetADSRmode(&core, VOICE, PSP_SAS_ADSR_SUSTAIN, 0, 0,
	                          PSP_SAS_ADSR_CURVE_MODE_LINEAR_INCREASE, 0));
	mix(1);
	check("sustain-increase", CHANGE, change_of_next_grain());
}

static void examine_release(void)
{
	play(&(struct rates){HIGHEST, 0, 0, RATE, HIGHEST});
	mix(1);
	__sceSasSetKeyOff(&core, VOICE);
	mix(1);
	check("release", -CHANGE, change_of_next_grain());
	check("release-plays", 0, is_ended(VOICE));
	__sceSasSetADSR(&core, VOICE, PSP_SAS_ADSR_RELEASE, 0, 0, 0, HIGHEST / 64);
	mix(2);
	check("release-end", 0, height());
	check("release-end-flag", 1, is_ended(VOICE));
}

static void measure_curves(void)
{
	static const char *const names[] = {"curves-attack", "curves-decay", "curves-sustain", "curves-release"};

	for (int part = 0; part < 4; part++) {
		u32 accepted = 0;

		for (int curve = 0; curve < CURVES; curve++)
			accepted |= (__sceSasSetADSRmode(&core, VOICE, 1 << part, curve, curve, curve, curve) == 0) << curve;
		measure(names[part], accepted);
	}
}

void examine_envelope(void)
{
	examine_attack();
	examine_decay_and_sustain();
	examine_release();
	measure_curves();
}
