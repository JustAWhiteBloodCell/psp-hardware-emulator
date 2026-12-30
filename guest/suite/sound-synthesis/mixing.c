/* The volumes, the sum of the voices, the form of the output, the pause and the keys. */
#include <pspkernel.h>
#include "../common/report.h"
#include "areas.h"
#include "mixer.h"

enum { VOICE = 7, SMALL = LEVEL / PSP_SAS_VOICES_MAX, SIDES = 4 };

static short __attribute__((aligned(64))) small[SAMPLES];
static short __attribute__((aligned(64))) planes[SIDES][GRAIN];

static void play_with(int volume_left, int volume_right)
{
	start_mixer();
	play_pcm(VOICE, level, SAMPLES, NO_LOOP);
	__sceSasSetVolume(&core, VOICE, volume_left, volume_right, 0, 0);
	mix(1);
}

static void examine_sum(void)
{
	int one;

	play_with(FULL, FULL);
	one = left[GRAIN - 1];
	start_mixer();
	play_pcm(0, level, SAMPLES, NO_LOOP);
	play_pcm(PSP_SAS_VOICES_MAX - 1, level, SAMPLES, NO_LOOP);
	mix(1);
	check("sum-two-voices", 2 * one, left[GRAIN - 1]);
	for (int voice = 2; voice < 16; voice++)
		play_pcm(voice, level, SAMPLES, NO_LOOP);
	mix(1);
	measure("sum-too-large", (u16)left[GRAIN - 1]);
	for (int at = 0; at < SAMPLES; at++)
		small[at] = SMALL;
	sceKernelDcacheWritebackAll();
	start_mixer();
	for (int voice = 0; voice < PSP_SAS_VOICES_MAX; voice++)
		play_pcm(voice, small, SAMPLES, NO_LOOP);
	mix(1);
	check("sum-32-voices", one, left[GRAIN - 1]);
	check("sum-32-voices-play", 0, __sceSasGetEndFlag(&core));
}

void examine_volumes(void)
{
	play_with(FULL, 0);
	check("volume-left", 1, count_sounds(left, GRAIN) > 0);
	check("volume-left-only", 0, count_sounds(right, GRAIN));
	play_with(0, FULL);
	check("volume-right", 1, count_sounds(right, GRAIN) > 0);
	check("volume-right-only", 0, count_sounds(left, GRAIN));
	play_with(FULL, FULL);
	check("volume-equal", (u16)left[GRAIN - 1], (u16)right[GRAIN - 1]);
	play_with(FULL / 2, FULL / 4);
	measure("volume-half", left[GRAIN - 1]);
	measure("volume-quarter", right[GRAIN - 1]);
	examine_sum();
}

/* Counts the samples of the four sides that are different from the documented sequence. */
static void examine_planes(void)
{
	static const char *const names[SIDES] = {
		"planes-left", "planes-right", "planes-send-left", "planes-send-right",
	};

	for (int side = 0; side < SIDES; side++) {
		int sounds[SIDES], is_only = 1;

		start_mixer();
		__sceSasSetOutputmode(&core, PSP_SAS_OUTPUTMODE_MULTICHANNEL);
		play_pcm(VOICE, level, SAMPLES, NO_LOOP);
		__sceSasSetVolume(&core, VOICE, FULL * (side == 0), FULL * (side == 1), FULL * (side == 2),
		                  FULL * (side == 3));
		__sceSasCore(&core, planes);
		for (int plane = 0; plane < SIDES; plane++) {
			sounds[plane] = count_sounds(planes[plane], GRAIN);
			is_only &= (sounds[plane] > 0) == (plane == side);
		}
		check(names[side], 1, is_only);
	}
}

void examine_outputs(void)
{
	start_mixer();
	check("mode-stereo", PSP_SAS_OUTPUTMODE_STEREO, __sceSasGetOutputmode(&core));
	check("mode-set", 0, __sceSasSetOutputmode(&core, PSP_SAS_OUTPUTMODE_MULTICHANNEL));
	check("mode-planes", PSP_SAS_OUTPUTMODE_MULTICHANNEL, __sceSasGetOutputmode(&core));
	examine_planes();
	start_mixer();
	check("grain", GRAIN, __sceSasGetGrain(&core));
	check("grain-set", 0, __sceSasSetGrain(&core, PSP_SAS_GRAIN_SIZE_MIN));
	check("grain-new", PSP_SAS_GRAIN_SIZE_MIN, __sceSasGetGrain(&core));
	/* The function adds the voices to the samples of the buffer. Here no voice plays. */
	start_mixer();
	for (int plane = 0; plane < SIDES; plane++)
		for (int at = 0; at < GRAIN; at++)
			planes[plane][at] = LEVEL;
	check("mix-with-buffer", 0, __sceSasCoreWithMix(&core, planes, FULL, FULL));
	measure("mix-with-buffer", planes[0][0]);
	check("mix-keeps-buffer", 1, planes[0][0] != 0);
}

static void examine_pause(void)
{
	const u32 bit = PSP_SAS_GET_VOICE_BIT(VOICE);
	int last;

	start_mixer();
	play_pcm(VOICE, ramp, SAMPLES, NO_LOOP);
	mix(1);
	last = left[GRAIN - 1];
	check("pause-flag-before", 0, __sceSasGetPauseFlag(&core));
	check("pause", 0, __sceSasSetPause(&core, bit, 1));
	mix(1);
	check("pause-flag", bit, __sceSasGetPauseFlag(&core));
	/* The sound does not stop immediately. */
	measure("pause-fade", count_sounds(left, GRAIN / 2));
	check("pause-silence", 0, count_sounds(left + GRAIN / 2, GRAIN / 2));
	__sceSasSetPause(&core, bit, 0);
	mix(1);
	check("pause-flag-after", 0, __sceSasGetPauseFlag(&core));
	/* The voice continues with the next sample. */
	check("pause-continues", last + 1, left[0]);
}

void examine_keys(void)
{
	int first;

	start_mixer();
	check("silence-result", 0, mix(1));
	check("silence", 0, count_sounds(left, GRAIN) + count_sounds(right, GRAIN));
	prepare_voice(VOICE);
	__sceSasSetVoicePCM(&core, VOICE, ramp, SAMPLES, NO_LOOP);
	mix(1);
	check("key-not-on", 0, count_sounds(left, GRAIN));
	check("key-on", 0, __sceSasSetKeyOn(&core, VOICE));
	mix(1);
	first = left[first_sound(left)];
	check("key-on-plays", 0, is_ended(VOICE));
	check("key-off", 0, __sceSasSetKeyOff(&core, VOICE));
	mix(2);
	check("key-off-ends", 1, is_ended(VOICE));
	check("key-off-silence", 0, count_sounds(left + GRAIN, GRAIN));
	__sceSasSetKeyOn(&core, VOICE);
	mix(1);
	check("key-on-again", (u16)first, (u16)left[first_sound(left)]);
	examine_pause();
}
