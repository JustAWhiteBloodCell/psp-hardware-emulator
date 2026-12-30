/* The mixer of sceSasCore, and the samples that it wrote. */
#ifndef MIXER_H
#define MIXER_H

#include <pspsascore.h>

enum {
	GRAIN = PSP_SAS_GRAIN_SIZE,
	GRAINS = 8,
	SAMPLES = GRAIN * GRAINS,
	FULL = PSP_SAS_VOLUME_MAX,
	HIGHEST = PSP_SAS_ENVELOPE_HEIGHT_MAX,
	NO_LOOP = -1,
	RAMP_START = 0x100,
	LEVEL = 0x1000,
	WAVE_LENGTH = 16,
};

extern SceSasCore core;
/* The samples of the last call of `mix`. */
extern short left[SAMPLES], right[SAMPLES];
/* Each sample of `ramp` is larger by 1 than the one before. Those of `level` are all LEVEL. */
extern short ramp[SAMPLES], level[SAMPLES];

void make_samples(void);

/* No voice plays after this. It gives the result of the library. */
int start_mixer(void);

/* Mixes and records `grains` blocks. It gives the first result that is not 0. */
int mix(int grains);

/* Full volume on the two sides, the usual pitch, and an envelope that is immediately at its top. */
void prepare_voice(int voice);
void play_pcm(int voice, short *samples, int count, int loop);
void play_adpcm(int voice, u8 *data, int size, int loop);

/* The library has a delay that no source describes, so the checks start at the first sound. */
int first_sound(const short *samples);
int count_sounds(const short *samples, int count);

/* Counts the samples after `start` that do not differ by `step` from the one before. */
int count_wrong_steps(const short *samples, int start, int count, int step);

int is_ended(int voice);

#endif
