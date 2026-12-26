#include "message.h"

#include <psputility_msgdialog.h>
#include <stddef.h>

enum { INCORRECT_SIZE = 16 };

void *memset(void *start, int value, size_t size);

static pspUtilityMsgDialogParams message __attribute__((aligned(64)));

static void update(void)
{
	sceUtilityMsgDialogUpdate(1);
}

static const struct dialog dialog = {
	sceUtilityMsgDialogGetStatus, update, sceUtilityMsgDialogShutdownStart,
};

static void prepare(pspUtilityMsgDialogMode mode, int options)
{
	memset(&message, 0, sizeof message);
	prepare_common(&message.base, sizeof message);
	message.mode = mode;
	message.options = options;
}

static struct answer show(void)
{
	struct answer answer = {.start = sceUtilityMsgDialogInitStart(&message)};

	if (answer.start < 0)
		return answer;
	answer.course = run_dialog(&dialog);
	answer.result = message.base.result;
	answer.pressed = message.buttonPressed;
	return answer;
}

struct answer show_text(const char *text, int options)
{
	prepare(PSP_UTILITY_MSGDIALOG_MODE_TEXT, PSP_UTILITY_MSGDIALOG_OPTION_TEXT | options);
	for (int i = 0; text[i]; i++)
		message.message[i] = text[i];
	return show();
}

struct answer show_error(u32 error)
{
	prepare(PSP_UTILITY_MSGDIALOG_MODE_ERROR, PSP_UTILITY_MSGDIALOG_OPTION_ERROR);
	message.errorValue = error;
	return show();
}

int start_with_incorrect_size(void)
{
	prepare(PSP_UTILITY_MSGDIALOG_MODE_TEXT, PSP_UTILITY_MSGDIALOG_OPTION_TEXT);
	message.base.size = INCORRECT_SIZE;
	return sceUtilityMsgDialogInitStart(&message);
}
