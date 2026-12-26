/* Shows each type of message and the keyboard. The suite or a person closes them.
 * See docs/feature-suite.md#dialogs
 *
 * The functions and values are `documented` in psputility.h, psputility_msgdialog.h and
 * psputility_osk.h of PSPSDK. The page has the links. */
#include <pspctrl.h>
#include <pspkernel.h>
#include <psputility.h>

#include "../common/cells.h"
#include "../common/report.h"
#include "keyboard.h"
#include "message.h"
#include "screen.h"

PSP_MODULE_INFO("SuiteDialogs", PSP_MODULE_USER, 1, 0);

enum { CHECKS = 44, NAME_SIZE = 32, PICTURES_AFTER = 10 };

/* INIT, VISIBLE, QUIT and NONE. 1.50 does not give FINISHED. See the page. */
#define COMPLETE_COURSE 0x1230u
/* `inferred` from utility.prx 1.50. See the page. */
#define INVALID_SIZE 0x80110004u
#define SHOWN_ERROR 0x80020148u

/* A text of up to four characters, with the first one in the low byte. */
#define TEXT_AB 0x6261u
#define TEXT_A_SPACE 0x2061u

static void add(char *name, const char *text)
{
	int size = 0;

	while (name[size])
		size++;
	while (*text && size < NAME_SIZE - 1)
		name[size++] = *text++;
	name[size] = 0;
}

static void check_part(const char *dialog, const char *part, u32 expected, u32 value)
{
	char name[NAME_SIZE] = {0};

	add(name, dialog);
	add(name, part);
	check(name, expected, value);
}

static void measure_part(const char *dialog, const char *part, u32 value)
{
	char name[NAME_SIZE] = {0};

	add(name, dialog);
	add(name, part);
	measure(name, value);
}

/* The number of pictures without an error after the end of a dialog. */
static u32 count_correct_pictures(void)
{
	u32 count = 0;

	for (int i = 0; i < PICTURES_AFTER; i++) {
		u32 color = i & 1 ? BACKGROUND : SECOND_BACKGROUND;

		draw_background(color);
		count += count_changes(color) == 0;
		show_buffer();
	}
	return count;
}

static void check_dialog(const char *name, int start, int result, const struct course *course)
{
	check_part(name, "-start", 0, start);
	check_part(name, "-course", COMPLETE_COURSE, course->statuses);
	check_part(name, "-picture", 1, course->changes > 0);
	check_part(name, "-result", 0, result);
	check_part(name, "-after", PICTURES_AFTER, count_correct_pictures());
	measure_part(name, "-changes", course->changes);
	measure_part(name, "-button", course->button);
}

static void examine_message(const char *name, struct answer answer)
{
	check_dialog(name, answer.start, answer.result, &answer.course);
	measure_part(name, "-answer", answer.pressed);
}

/* The other button closes the question without an answer. */
static void examine_question(const char *name, const char *text, int options, u32 selected)
{
	struct answer answer = show_text(text, PSP_UTILITY_MSGDIALOG_OPTION_YESNO_BUTTONS | options);

	check_dialog(name, answer.start, answer.result, &answer.course);
	check_part(name, "-answer",
		   answer.course.button == accept_button() ? selected : PSP_UTILITY_MSGDIALOG_RESULT_BACK,
		   answer.pressed);
}

static u32 pack(const u16 *text)
{
	u32 packed = 0;

	for (int i = 0; i < 4 && text[i]; i++)
		packed |= (u32)(text[i] & 0xFF) << 8 * i;
	return packed;
}

static void examine_keyboard(const char *name, const char *description, u32 expected)
{
	struct entry entry = show_keyboard(description, "ab");

	check_dialog(name, entry.start, entry.result, &entry.course);
	/* 1.50 gives CHANGED also for the same text. See the page. */
	check_part(name, "-accepted", 1,
		   entry.change == PSP_UTILITY_OSK_RESULT_CHANGED ||
		   (expected == TEXT_AB && entry.change == PSP_UTILITY_OSK_RESULT_UNCHANGED));
	measure_part(name, "-change", entry.change);
	check_part(name, "-text", expected, pack(entry.text));
}

static void examine_setting(void)
{
	int setting = read_accept_button();

	check("button-setting", 1, setting == PSP_UTILITY_ACCEPT_CROSS || setting == PSP_UTILITY_ACCEPT_CIRCLE);
	measure("accept-is-cross", setting);
}

static void examine(void)
{
	examine_setting();
	check("incorrect-size", INVALID_SIZE, start_with_incorrect_size());
	examine_message("text", show_text("A text without a question.\nClose it.", 0));
	examine_message("error", show_error(SHOWN_ERROR));
	examine_question("yes", "Select Yes.", 0, PSP_UTILITY_MSGDIALOG_RESULT_YES);
	examine_question("no", "Select No.", PSP_UTILITY_MSGDIALOG_OPTION_DEFAULT_NO,
			 PSP_UTILITY_MSGDIALOG_RESULT_NO);
	examine_question("back", "Go back.", 0, PSP_UTILITY_MSGDIALOG_RESULT_YES);
	examine_keyboard("keep", "Press START", TEXT_AB);
	/* Square removes a letter and triangle adds a space, for each setting of the buttons. */
	examine_keyboard("type", "Square, triangle, START", TEXT_A_SPACE);
	show_picture();
}

START_PROGRAM("dialogs", CHECKS, examine)
