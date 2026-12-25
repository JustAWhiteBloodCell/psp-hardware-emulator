/* Waits for each button and for the analog stick. The suite or a person moves them.
 * See docs/feature-suite.md#buttons */
#include <pspctrl.h>
#include <pspkernel.h>
#include "../common/report.h"

PSP_MODULE_INFO("SuiteButtons", PSP_MODULE_USER, 1, 0);

enum { BUTTONS = 12, DIRECTIONS = 4, CHECKS = 7 + BUTTONS + DIRECTIONS, CENTER = 0x80 };
/* A person has one minute. The suite needs less time. */
enum { SAMPLES_IN_MINUTE = 3600, REST = 1000 * 1000 };
/* The stick must be in the outer quarter. */
enum { LOW = 0x40, HIGH = 0xC0 };

static const struct {
	const char *name;
	u32 bit;
} buttons[BUTTONS] = {
	{"up", PSP_CTRL_UP}, {"right", PSP_CTRL_RIGHT}, {"down", PSP_CTRL_DOWN},
	{"left", PSP_CTRL_LEFT}, {"triangle", PSP_CTRL_TRIANGLE}, {"circle", PSP_CTRL_CIRCLE},
	{"cross", PSP_CTRL_CROSS}, {"square", PSP_CTRL_SQUARE}, {"select", PSP_CTRL_SELECT},
	{"start", PSP_CTRL_START}, {"l", PSP_CTRL_LTRIGGER}, {"r", PSP_CTRL_RTRIGGER},
};

static const char *const directions[DIRECTIONS] = {
	"stick-left", "stick-right", "stick-up", "stick-down",
};

static u32 all_buttons(void)
{
	u32 all = 0;

	for (int i = 0; i < BUTTONS; i++)
		all |= buttons[i].bit;
	return all;
}

/* The buttons that HOLD and the switches of the console have are not in the result. */
static SceCtrlData read_sample(void)
{
	SceCtrlData sample = {0};

	sceCtrlReadBufferPositive(&sample, 1);
	sample.Buttons &= all_buttons();
	return sample;
}

static void examine_rest(void)
{
	SceCtrlData sample;
	int mode = -1;

	sceCtrlSetSamplingCycle(0);
	sceCtrlSetSamplingMode(PSP_CTRL_MODE_DIGITAL);
	sceKernelDelayThread(REST);
	sample = read_sample();
	check("no-button", 0, sample.Buttons);
	/* The driver gives this value without data of the stick. See docs/hardware/syscon.md */
	check("digital-x", CENTER, sample.Lx);
	check("digital-y", CENTER, sample.Ly);
	sceCtrlPeekBufferNegative(&sample, 1);
	check("negative", all_buttons(), sample.Buttons & all_buttons());
	sceCtrlSetSamplingMode(PSP_CTRL_MODE_ANALOG);
	sceCtrlGetSamplingMode(&mode);
	check("analog-mode", PSP_CTRL_MODE_ANALOG, mode);
	sample = read_sample();
	measure("center-x", sample.Lx);
	measure("center-y", sample.Ly);
}

/* Gives one bit for each direction. */
static u32 direction_bits(const SceCtrlData *sample)
{
	return (sample->Lx < LOW) | (sample->Lx > HIGH) << 1 |
	       (sample->Ly < LOW) << 2 | (sample->Ly > HIGH) << 3;
}

/* Each button must be alone, so a wrong bit cannot pass. */
static u32 find_new_button(u32 pressed, u32 found)
{
	for (int i = 0; i < BUTTONS; i++) {
		if (pressed != buttons[i].bit || found & pressed)
			continue;
		check(buttons[i].name, buttons[i].bit, pressed);
		return pressed;
	}
	return 0;
}

static u32 find_new_direction(u32 bits, u32 found)
{
	for (int i = 0; i < DIRECTIONS; i++) {
		if (bits != 1u << i || found & bits)
			continue;
		check(directions[i], 1u << i, bits);
		return bits;
	}
	return 0;
}

static void examine(void)
{
	u32 found = 0, moved = 0, pressed = 0, released = 0;
	const u32 all = all_buttons();
	SceCtrlLatch latch;

	examine_rest();
	sceCtrlReadLatch(&latch);
	for (int i = 0; i < SAMPLES_IN_MINUTE; i++) {
		SceCtrlData sample = read_sample();

		found |= find_new_button(sample.Buttons, found);
		moved |= find_new_direction(direction_bits(&sample), moved);
		sceCtrlReadLatch(&latch);
		pressed |= latch.uiMake & all;
		released |= latch.uiBreak & all;
		if (released == all && moved == (1u << DIRECTIONS) - 1)
			break;
	}
	check("latch-press", all, pressed);
	check("latch-release", all, released);
}

START_PROGRAM("buttons", CHECKS, examine)
