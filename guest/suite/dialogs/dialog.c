#include "dialog.h"

#include <pspctrl.h>
#include <pspkernel.h>
#include "screen.h"

/* The priorities in the samples of PSPSDK. */
enum { GRAPHICS_PRIORITY = 0x11, ACCESS_PRIORITY = 0x13, FONT_PRIORITY = 0x12, SOUND_PRIORITY = 0x10 };
enum { ANSWER_BUTTONS = PSP_CTRL_CROSS | PSP_CTRL_CIRCLE };
/* Each picture needs two vertical blanks. */
enum { PICTURES_IN_MINUTE = 1800 };
enum { BITS_OF_STATUS = 4 };

static int button_setting;

int read_accept_button(void)
{
	int error = sceUtilityGetSystemParamInt(PSP_SYSTEMPARAM_ID_INT_BUTTON_SWAP, &button_setting);

	return error < 0 ? error : button_setting;
}

u32 accept_button(void)
{
	return button_setting == PSP_UTILITY_ACCEPT_CROSS ? PSP_CTRL_CROSS : PSP_CTRL_CIRCLE;
}

void prepare_common(pspUtilityDialogCommon *common, u32 size)
{
	*common = (pspUtilityDialogCommon){
		.size = size,
		.language = PSP_SYSTEMPARAM_LANGUAGE_ENGLISH,
		.buttonSwap = button_setting,
		.graphicsThread = GRAPHICS_PRIORITY,
		.accessThread = ACCESS_PRIORITY,
		.fontThread = FONT_PRIORITY,
		.soundThread = SOUND_PRIORITY,
	};
}

static u32 read_button(void)
{
	SceCtrlData sample = {0};

	sceCtrlPeekBufferPositive(&sample, 1);
	return sample.Buttons & ANSWER_BUTTONS;
}

static void draw_dialog(const struct dialog *dialog, struct course *course)
{
	u32 button = read_button(), changes;

	if (button)
		course->button = button;
	dialog->update();
	changes = count_changes(BACKGROUND);
	if (changes > course->changes)
		course->changes = changes;
}

struct course run_dialog(const struct dialog *dialog)
{
	struct course course = {0};
	int status, last = PSP_UTILITY_DIALOG_NONE;

	for (int i = 0; i < PICTURES_IN_MINUTE; i++) {
		status = dialog->status();
		if (status != last)
			course.statuses = course.statuses << BITS_OF_STATUS | status;
		if (status <= PSP_UTILITY_DIALOG_NONE)
			break;
		last = status;
		draw_background(BACKGROUND);
		if (status == PSP_UTILITY_DIALOG_VISIBLE)
			draw_dialog(dialog, &course);
		if (status == PSP_UTILITY_DIALOG_QUIT)
			dialog->shut_down();
		show_buffer();
	}
	return course;
}
