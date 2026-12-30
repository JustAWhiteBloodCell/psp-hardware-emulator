#include "mixer.h"

#include <pspkernel.h>

enum { OLD = 0x5555, SIDES = 2 };

SceSasCore __attribute__((aligned(64))) core;
short left[SAMPLES], right[SAMPLES];
short __attribute__((aligned(64))) ramp[SAMPLES];
short __attribute__((aligned(64))) level[SAMPLES];

/* PSPSDK tells that the buffer has the size of four sides, also if only two of them have sound. */
static short __attribute__((aligned(64))) output[4 * GRAIN];

void make_samples(void)
{
	for (int at = 0; at < SAMPLES; at++) {
		ramp[at] = RAMP_START + at;
		level[at] = LEVEL;
	}
	sceKernelDcacheWritebackAll();
}

int start_mixer(void)
{
	return __sceSasInit(&core, GRAIN, PSP_SAS_VOICES_MAX, PSP_SAS_OUTPUTMODE_STEREO, PSP_SAS_SAMPLE_RATE);
}

int mix(int grains)
{
	int error = 0;

	for (int grain = 0; grain < grains; grain++) {
		for (int at = 0; at < 4 * GRAIN; at++)
			output[at] = OLD;
		int result = __sceSasCore(&core, output);

		if (error == 0)
			error = result;
		for (int at = 0; at < GRAIN; at++) {
			left[grain * GRAIN + at] = output[SIDES * at];
			right[grain * GRAIN + at] = output[SIDES * at + 1];
		}
	}
	return error;
}

void prepare_voice(int voice)
{
	__sceSasSetVolume(&core, voice, FULL, FULL, 0, 0);
	__sceSasSetPitch(&core, voice, PSP_SAS_PITCH_BASE);
	__sceSasSetADSRmode(&core, voice, PSP_SAS_ADSR_EVERYTHING, PSP_SAS_ADSR_CURVE_MODE_LINEAR_INCREASE,
	                    PSP_SAS_ADSR_CURVE_MODE_LINEAR_DECREASE, PSP_SAS_ADSR_CURVE_MODE_LINEAR_DECREASE,
	                    PSP_SAS_ADSR_CURVE_MODE_LINEAR_DECREASE);
	__sceSasSetADSR(&core, voice, PSP_SAS_ADSR_EVERYTHING, HIGHEST, 0, 0, HIGHEST);
	__sceSasSetSL(&core, voice, HIGHEST);
}

void play_pcm(int voice, short *samples, int count, int loop)
{
	prepare_voice(voice);
	__sceSasSetVoicePCM(&core, voice, samples, count, loop);
	__sceSasSetKeyOn(&core, voice);
}

void play_adpcm(int voice, u8 *data, int size, int loop)
{
	prepare_voice(voice);
	__sceSasSetVoice(&core, voice, data, size, loop);
	__sceSasSetKeyOn(&core, voice);
}

int first_sound(const short *samples)
{
	int at = 0;

	while (at < SAMPLES - 1 && samples[at] == 0)
		at++;
	return at;
}

int count_sounds(const short *samples, int count)
{
	int sounds = 0;

	for (int at = 0; at < count; at++)
		sounds += samples[at] != 0;
	return sounds;
}

int count_wrong_steps(const short *samples, int start, int count, int step)
{
	int wrong = 0;

	for (int at = start + 1; at < start + count; at++)
		wrong += samples[at] - samples[at - 1] != step;
	return wrong;
}

int is_ended(int voice)
{
	return PSP_SAS_GET_FLAG_AT(__sceSasGetEndFlag(&core), voice);
}
