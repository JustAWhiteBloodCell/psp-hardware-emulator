/* The data of a voice: ADPCM and PCM, the pitch, the end and the loop. */
#include <pspkernel.h>
#include "../common/report.h"
#include "areas.h"
#include "build/adpcm.h"
#include "mixer.h"

enum {
	VOICE = 5,
	FILTERS = 4,
	FILTER_SIZE = 3 * 16,
	PULSE = 3,
	COMPARED = 200,
	LOOP = 64,
	WAVE_LOWEST = -0x800,
	WAVE_STEP = 0x100,
};

static short __attribute__((aligned(64))) model[SAMPLES];
static short copy[SAMPLES];

static void play_model(void)
{
	sceKernelDcacheWritebackAll();
	start_mixer();
	play_pcm(VOICE, model, SAMPLES, NO_LOOP);
	mix(2);
	for (int at = 0; at < 2 * GRAIN; at++)
		copy[at] = left[at];
}

static int find_value(const short *samples, short value)
{
	int at = 0;

	while (at < SAMPLES - COMPARED && samples[at] != value)
		at++;
	return at;
}

static int count_differences(int at, int at_model, int count)
{
	int wrong = 0;

	for (int i = 0; i < count; i++)
		wrong += left[at + i] != copy[at_model + i];
	return wrong;
}

static int filter_differences(int number)
{
	int start, start_model;

	for (int at = 0; at < SAMPLES; at++)
		model[at] = 0;
	for (int i = 0; i < PULSE; i++)
		model[GRAIN / 2 + i] = filter_samples[number][i];
	play_model();
	start_mixer();
	play_adpcm(VOICE, voice_filters + number * FILTER_SIZE, FILTER_SIZE, 0);
	mix(1);
	start = first_sound(left);
	start_model = first_sound(copy);
	/* Two silent outputs are not a result. */
	if (left[start] == 0 || copy[start_model] == 0)
		return PULSE;
	return count_differences(start, start_model, PULSE);
}

/* PCM and ADPCM with equal samples must have equal outputs. */
void examine_adpcm(void)
{
	static const char *const names[FILTERS] = {
		"adpcm-filter-1", "adpcm-filter-2", "adpcm-filter-3", "adpcm-filter-4",
	};
	int start;

	start_mixer();
	play_pcm(VOICE, level, SAMPLES, NO_LOOP);
	check("core", 0, mix(2));
	start = first_sound(left);
	measure("delay-pcm", start);
	measure("level-pcm", left[start]);
	check("pcm-level", 0, count_wrong_steps(left, start, COMPARED, 0));
	copy[0] = left[start];
	start_mixer();
	play_adpcm(VOICE, voice_level, sizeof voice_level, 0);
	mix(2);
	start = first_sound(left);
	measure("delay-adpcm", start);
	check("adpcm-level", (u16)copy[0], (u16)left[start]);
	check("adpcm-level-constant", 0, count_wrong_steps(left, start, COMPARED, 0));
	for (int at = 0; at < SAMPLES; at++)
		model[at] = WAVE_LOWEST + at % WAVE_LENGTH * WAVE_STEP;
	play_model();
	start_mixer();
	play_adpcm(VOICE, voice_wave, sizeof voice_wave, 0);
	mix(2);
	/* The two outputs have their own delays, so the lowest sample gives the start. */
	check("adpcm-wave", 0,
	      count_differences(find_value(left, WAVE_LOWEST), find_value(copy, WAVE_LOWEST), COMPARED));
	for (int number = 0; number < FILTERS; number++)
		check(names[number], 0, filter_differences(number));
}

static void play_wave(int pitch)
{
	start_mixer();
	play_adpcm(VOICE, voice_wave, sizeof voice_wave, 0);
	__sceSasSetPitch(&core, VOICE, pitch);
	mix(2);
}

/* `copy` has the wave with the usual pitch. The output must have each sample number `factor` of it.
 * No source tells which one is the first, so the first sample gives the place in the wave. */
static int count_wrong_wave(int factor)
{
	int start = first_sound(left) + 1, place = 0, wrong = 0;

	while (place < WAVE_LENGTH && copy[place] != left[start])
		place++;
	for (int i = 0; i < COMPARED; i++)
		wrong += left[start + i] != copy[(place + i * factor) % WAVE_LENGTH];
	return wrong;
}

/* The firmware changes the pitch of a PCM voice in its own way, so only ADPCM has checks. See the page. */
static void measure_pcm_pitch(void)
{
	static const struct {
		const char *name;
		int pitch;
	} pitches[] = {{"pitch-pcm-2", 2 * PSP_SAS_PITCH_BASE}, {"pitch-pcm-half", PSP_SAS_PITCH_BASE / 2}};

	for (int at = 0; at < 2; at++) {
		start_mixer();
		play_pcm(VOICE, ramp, SAMPLES, NO_LOOP);
		__sceSasSetPitch(&core, VOICE, pitches[at].pitch);
		mix(1);
		for (int i = 0; i < 4; i++)
			measure(pitches[at].name, left[GRAIN / 2 + i]);
	}
}

void examine_pitch(void)
{
	int start, wrong = 0;

	play_wave(PSP_SAS_PITCH_BASE);
	start = find_value(left, WAVE_LOWEST);
	for (int i = 0; i < WAVE_LENGTH; i++)
		copy[i] = left[start + i];
	check("pitch-1", 0, count_wrong_steps(copy, 0, WAVE_LENGTH, WAVE_STEP) + count_wrong_wave(1));
	play_wave(2 * PSP_SAS_PITCH_BASE);
	check("pitch-2", 0, count_wrong_wave(2));
	play_wave(PSP_SAS_PITCH_MAX);
	check("pitch-4", 0, count_wrong_wave(PSP_SAS_PITCH_MAX / PSP_SAS_PITCH_BASE));
	/* Each second sample is one of the data. No source tells how the library calculates the others. */
	play_wave(PSP_SAS_PITCH_BASE / 2);
	start = find_value(left, WAVE_LOWEST);
	for (int i = 0; i < COMPARED / 2; i++)
		wrong += left[start + 2 * i] != copy[i % WAVE_LENGTH];
	check("pitch-half", 0, wrong);
	measure("pitch-half-between", left[start + 1]);
	measure_pcm_pitch();
}

void examine_ends(void)
{
	int wrong = 0;

	start_mixer();
	play_adpcm(VOICE, voice_short, sizeof voice_short, 0);
	play_adpcm(VOICE + 1, voice_level, sizeof voice_level, 0);
	mix(1);
	measure("end-count-adpcm", count_sounds(left, GRAIN));
	check("end-adpcm", 1, is_ended(VOICE));
	check("end-other-voice", 0, is_ended(VOICE + 1));
	start_mixer();
	play_pcm(VOICE, level, GRAIN + GRAIN / 2, NO_LOOP);
	mix(1);
	check("end-pcm-before", 0, is_ended(VOICE));
	mix(1);
	check("end-pcm", 1, is_ended(VOICE));
	measure("end-count-pcm", count_sounds(left, GRAIN));
	mix(1);
	check("end-silence", 0, count_sounds(left, GRAIN));
	start_mixer();
	play_adpcm(VOICE, voice_loop, sizeof voice_loop, 1);
	mix(GRAINS);
	check("loop-adpcm", 0, is_ended(VOICE));
	check("loop-adpcm-level", 0, count_wrong_steps(left, first_sound(left), COMPARED * GRAINS, 0));
	start_mixer();
	play_adpcm(VOICE, voice_loop, sizeof voice_loop, 0);
	mix(GRAINS);
	check("loop-off", 1, is_ended(VOICE));
	/* The samples 64 to 127 repeat, so each sample is equal to the one 64 samples later. */
	start_mixer();
	play_pcm(VOICE, ramp, 2 * LOOP, LOOP);
	mix(GRAINS);
	check("loop-pcm", 0, is_ended(VOICE));
	for (int at = GRAIN; at < 2 * GRAIN; at++)
		wrong += left[at] != left[at + LOOP];
	check("loop-pcm-repeats", 0, wrong);
	check("loop-pcm-start", 1, count_wrong_steps(left, GRAIN, LOOP + 1, 1));
}
