/* Uses the channels of output 0, and output 1 with other sample rates.
 * See docs/feature-suite.md#sound
 *
 * The meaning of each function and the errors are `documented` in pspaudio.h of PSPSDK:
 * https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/audio/pspaudio.h
 * The page gives the source of the rate and of the limits. */
#include <pspaudio.h>
#include <pspkernel.h>
#include "../common/report.h"

PSP_MODULE_INFO("SuiteSound", PSP_MODULE_USER, 1, 0);

enum {
	CHECKS = 31,
	RATE = 44100,
	SIZE = 1024,
	/* The time of each part is approximately 0.4 s. */
	BLOCKS = 17,
	WAVE = 64,
	LEVEL = 1000,
	VOLUME = PSP_AUDIO_VOLUME_MAX,
	/* The first blocks fill the queue of the driver, so they do not wait. */
	FIRST_BLOCKS = 3,
	/* The driver mixes blocks, so the times of two outputs are not exactly equal. */
	PERMITTED_PART = 32,
	STACK = 0x1000,
	PRIORITY = 0x20,
	CHANNEL = 3,
	SIDES = 2,
};

static short __attribute__((aligned(64))) sound[2 * SIZE][SIDES];

static void make_sound(void)
{
	for (int at = 0; at < 2 * SIZE; at++)
		for (int side = 0; side < SIDES; side++)
			sound[at][side] = at % WAVE < WAVE / 2 ? LEVEL : -LEVEL;
}

/* The factor 50 is in all rates, and the numbers stay in 32 bits. */
static u32 time_of(u32 samples, u32 rate)
{
	return samples * (1000000 / 50) / (rate / 50);
}

static int is_near(u32 value, u32 expected)
{
	u32 difference = value > expected ? value - expected : expected - value;

	return difference <= expected / PERMITTED_PART;
}

static int play_channel(int channel)
{
	return sceAudioOutputPannedBlocking(channel, VOLUME, VOLUME, sound);
}

static int play_other(int channel)
{
	(void)channel;
	return sceAudioSRCOutputBlocking(VOLUME, sound);
}

/* Gives the time from the end of one call to the end of a later one. */
static u32 play(int (*output)(int channel), int channel, int blocks, int *samples)
{
	u32 start;

	for (int i = 0; i < FIRST_BLOCKS; i++)
		output(channel);
	*samples = 0;
	start = sceKernelGetSystemTimeLow();
	for (int i = 0; i < blocks; i++)
		*samples += output(channel);
	return sceKernelGetSystemTimeLow() - start;
}

/* The driver refuses a new format or size during an output. */
static void wait_for_end(int channel)
{
	while (sceAudioGetChannelRestLen(channel) > 0)
		sceKernelDelayThread(time_of(SIZE, RATE));
}

static void examine_channels(void)
{
	int channels[PSP_AUDIO_CHANNEL_MAX], count = 0, result;

	check("channel-number", CHANNEL, sceAudioChReserve(CHANNEL, SIZE, PSP_AUDIO_FORMAT_STEREO));
	result = sceAudioChReserve(CHANNEL, SIZE, PSP_AUDIO_FORMAT_STEREO);
	check("channel-in-use", 1, result < 0);
	measure("channel-in-use-error", result);
	check("channel-release", 0, sceAudioChRelease(CHANNEL));
	check("channel-released", 1, sceAudioOutput(CHANNEL, VOLUME, sound) < 0);
	for (int i = 0; i < PSP_AUDIO_CHANNEL_MAX; i++) {
		channels[i] = sceAudioChReserve(PSP_AUDIO_NEXT_CHANNEL, SIZE, PSP_AUDIO_FORMAT_STEREO);
		count += channels[i] >= 0;
	}
	check("channel-count", PSP_AUDIO_CHANNEL_MAX, count);
	result = sceAudioChReserve(PSP_AUDIO_NEXT_CHANNEL, SIZE, PSP_AUDIO_FORMAT_STEREO);
	check("channel-too-many", 1, result < 0);
	measure("channel-too-many-error", result);
	for (int i = 0; i < PSP_AUDIO_CHANNEL_MAX; i++)
		sceAudioChRelease(channels[i]);
}

static int reserve_and_release(int size)
{
	int channel = sceAudioChReserve(PSP_AUDIO_NEXT_CHANNEL, size, PSP_AUDIO_FORMAT_STEREO);

	if (channel < 0)
		return channel;
	sceAudioChRelease(channel);
	return 0;
}

static void examine_limits(void)
{
	int channel;

	check("size-smallest", 0, reserve_and_release(PSP_AUDIO_SAMPLE_MIN));
	check("size-largest", 0, reserve_and_release(PSP_AUDIO_SAMPLE_MAX));
	check("size-not-aligned", SCE_AUDIO_ERROR_INVALID_SIZE, reserve_and_release(SIZE + 1));
	check("size-too-large", SCE_AUDIO_ERROR_INVALID_SIZE,
	      reserve_and_release(PSP_AUDIO_SAMPLE_MAX + PSP_AUDIO_SAMPLE_MIN));
	channel = sceAudioChReserve(PSP_AUDIO_NEXT_CHANNEL, SIZE, PSP_AUDIO_FORMAT_STEREO);
	check("volume-too-large", SCE_AUDIO_ERROR_INVALID_VOLUME, sceAudioOutput(channel, 0x10000, sound));
	sceAudioChRelease(channel);
}

static void examine_rest(void)
{
	int channel = sceAudioChReserve(PSP_AUDIO_NEXT_CHANNEL, SIZE, PSP_AUDIO_FORMAT_STEREO), rest;

	check("rest-before", 0, sceAudioGetChannelRestLen(channel));
	check("output", 1, sceAudioOutput(channel, VOLUME, sound) >= 0);
	rest = sceAudioGetChannelRestLen(channel);
	check("rest-during", 1, rest > 0 && rest <= SIZE);
	check("output-busy", SCE_AUDIO_ERROR_OUTPUT_BUSY, sceAudioOutput(channel, VOLUME, sound));
	sceKernelDelayThread(2 * time_of(SIZE, RATE));
	check("rest-after", 0, sceAudioGetChannelRestLen(channel));
	sceAudioChRelease(channel);
}

static void examine_time(void)
{
	int channel = sceAudioChReserve(PSP_AUDIO_NEXT_CHANNEL, SIZE, PSP_AUDIO_FORMAT_STEREO), samples;
	u32 expected = time_of(BLOCKS * SIZE, RATE), time;

	time = play(play_channel, channel, BLOCKS, &samples);
	measure("time-expected", expected);
	measure("time-stereo", time);
	check("time-stereo", 1, is_near(time, expected));
	check("samples-stereo", BLOCKS * SIZE, samples);
	wait_for_end(channel);
	check("mono", 0, sceAudioChangeChannelConfig(channel, PSP_AUDIO_FORMAT_MONO));
	time = play(play_channel, channel, BLOCKS, &samples);
	measure("time-mono", time);
	check("time-mono", 1, is_near(time, expected));
	wait_for_end(channel);
	sceAudioChangeChannelConfig(channel, PSP_AUDIO_FORMAT_STEREO);
	check("size-change", 0, sceAudioSetChannelDataLen(channel, 2 * SIZE));
	time = play(play_channel, channel, BLOCKS / 2, &samples);
	measure("time-long-blocks", time);
	check("time-long-blocks", 1, is_near(time, time_of(BLOCKS / 2 * 2 * SIZE, RATE)));
	sceAudioChRelease(channel);
}

static int play_second(SceSize size, void *argument)
{
	int samples;

	(void)size;
	play(play_channel, *(int *)argument, BLOCKS, &samples);
	return 0;
}

/* The driver adds the channels, so two of them need the time of one. */
static void examine_two_channels(void)
{
	int first = sceAudioChReserve(PSP_AUDIO_NEXT_CHANNEL, SIZE, PSP_AUDIO_FORMAT_STEREO);
	int second = sceAudioChReserve(PSP_AUDIO_NEXT_CHANNEL, SIZE, PSP_AUDIO_FORMAT_STEREO), samples;
	SceUID thread = sceKernelCreateThread("second", play_second, PRIORITY, STACK, PSP_THREAD_ATTR_USER, 0);
	u32 time;

	sceKernelStartThread(thread, sizeof second, &second);
	time = play(play_channel, first, BLOCKS, &samples);
	sceKernelWaitThreadEnd(thread, 0);
	sceKernelDeleteThread(thread);
	measure("time-two-channels", time);
	check("time-two-channels", 1, is_near(time, time_of(BLOCKS * SIZE, RATE)));
	sceAudioChRelease(first);
	sceAudioChRelease(second);
}

struct rate {
	u32 rate;
	int blocks;
	const char *name;
};

static void examine_rate(const struct rate *rate)
{
	int samples;
	u32 time;

	if (sceAudioSRCChReserve(SIZE, rate->rate, SIDES) < 0) {
		check(rate->name, 1, 0);
		return;
	}
	time = play(play_other, 0, rate->blocks, &samples);
	measure(rate->name, time);
	check(rate->name, 1, is_near(time, time_of(rate->blocks * SIZE, rate->rate)));
	/* The driver refuses the release until the last block is complete. */
	sceKernelDelayThread(3 * time_of(SIZE, rate->rate));
	sceAudioSRCChRelease();
}

static void examine_other_output(void)
{
	static const struct rate rates[] = {
		{44100, 17, "output1-44100"},
		{48000, 17, "output1-48000"},
		{22050, 8, "output1-22050"},
		{8000, 3, "output1-8000"},
	};

	check("output1-wrong-rate", SCE_AUDIO_ERROR_INVALID_FREQUENCY,
	      sceAudioSRCChReserve(SIZE, 12345, SIDES));
	check("output1-reserve", 0, sceAudioSRCChReserve(SIZE, 22050, SIDES));
	check("output1-in-use", 1, sceAudioSRCChReserve(SIZE, 22050, SIDES) < 0);
	check("output1-release", 0, sceAudioSRCChRelease());
	for (u32 i = 0; i < sizeof rates / sizeof rates[0]; i++)
		examine_rate(&rates[i]);
}

static void examine(void)
{
	make_sound();
	examine_channels();
	examine_limits();
	examine_rest();
	examine_time();
	examine_two_channels();
	examine_other_output();
}

START_PROGRAM("sound", CHECKS, examine)
