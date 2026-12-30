/* The limits and the error codes of PSPSDK. */
#include "../common/report.h"
#include "areas.h"
#include "mixer.h"

enum { VOICE = 3, OUTSIDE = PSP_SAS_VOICES_MAX, BLOCK = 16 };

static void examine_effect(void)
{
	check("effect-type", 0, __sceSasRevType(&core, PSP_SAS_EFFECT_TYPE_PIPE));
	check("effect-type-limit", PSP_SAS_ERROR_FX_TYPE, __sceSasRevType(&core, PSP_SAS_EFFECT_TYPE_PIPE + 1));
	check("effect-delay-limit", PSP_SAS_ERROR_FX_DELAY, __sceSasRevParam(&core, 129, 0));
	check("effect-feedback-limit", PSP_SAS_ERROR_FX_FEEDBACK, __sceSasRevParam(&core, 0, 129));
	check("effect-volume", 0, __sceSasRevEVOL(&core, FULL, FULL));
	check("effect-volume-limit", PSP_SAS_ERROR_FX_VOLUME_VAL, __sceSasRevEVOL(&core, FULL + 1, 0));
}

void examine_limits(void)
{
	static u8 __attribute__((aligned(64))) data[BLOCK];
	static SceSasCore __attribute__((aligned(64))) empty;

	measure("core-not-started", __sceSasGetGrain(&empty));
	check("core-not-aligned", PSP_SAS_ERROR_ADDRESS,
	      __sceSasInit((SceSasCore *)((u8 *)&empty + 4), GRAIN, 1, PSP_SAS_OUTPUTMODE_STEREO, PSP_SAS_SAMPLE_RATE));
	start_mixer();
	check("voice-limit", PSP_SAS_ERROR_VOICE_INDEX, __sceSasSetKeyOn(&core, OUTSIDE));
	check("pitch-highest", 0, __sceSasSetPitch(&core, VOICE, PSP_SAS_PITCH_MAX));
	check("pitch-limit", PSP_SAS_ERROR_PITCH_VAL, __sceSasSetPitch(&core, VOICE, PSP_SAS_PITCH_MAX + 1));
	/* PSPSDK tells that 1 is the smallest pitch, but 6.61 accepts 0. */
	check("pitch-lowest", 0, __sceSasSetPitch(&core, VOICE, PSP_SAS_PITCH_MIN));
	measure("pitch-zero", __sceSasSetPitch(&core, VOICE, 0));
	check("volume-limit", PSP_SAS_ERROR_VOLUME_VAL, __sceSasSetVolume(&core, VOICE, FULL + 1, 0, 0, 0));
	check("noise-highest", 0, __sceSasSetNoise(&core, VOICE, PSP_SAS_NOISE_FREQ_MAX));
	check("noise-limit", PSP_SAS_ERROR_NOISE_CLOCK, __sceSasSetNoise(&core, VOICE, PSP_SAS_NOISE_FREQ_MAX + 1));
	check("loop-limit", PSP_SAS_ERROR_LOOP_MODE, __sceSasSetVoice(&core, VOICE, data, BLOCK, 2));
	check("size-zero", PSP_SAS_ERROR_ADPCM_SIZE, __sceSasSetVoice(&core, VOICE, data, 0, 0));
	check("curve-limit", PSP_SAS_ERROR_ADSR_MODE,
	      __sceSasSetADSRmode(&core, VOICE, PSP_SAS_ADSR_ATTACK, PSP_SAS_ADSR_CURVE_MODE_DIRECT + 1, 0, 0, 0));
	check("sustain-limit", PSP_SAS_ERROR_ADSR_VAL, __sceSasSetSL(&core, VOICE, HIGHEST + 1));
	check("grain-limit", 1, __sceSasSetGrain(&core, PSP_SAS_GRAIN_SIZE_MAX + 64) < 0);
	check("grain-not-64", 1, __sceSasSetGrain(&core, PSP_SAS_GRAIN_SIZE_MIN + 1) < 0);
	examine_effect();
}
