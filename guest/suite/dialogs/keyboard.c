#include "keyboard.h"

#include <psputility_osk.h>

enum { DESCRIPTION_SIZE = 64 };

static SceUtilityOskParams keyboard __attribute__((aligned(64)));
static SceUtilityOskData field;
static u16 description_text[DESCRIPTION_SIZE], first_text[TEXT_SIZE], last_text[TEXT_SIZE];

static void update(void)
{
	sceUtilityOskUpdate(1);
}

static void shut_down(void)
{
	sceUtilityOskShutdownStart();
}

static const struct dialog dialog = {sceUtilityOskGetStatus, update, shut_down};

/* The keyboard uses characters of 16 bits. */
static void widen(u16 *to, const char *from)
{
	while ((*to++ = (u8)*from++))
		;
}

static void prepare(const char *description, const char *text)
{
	widen(description_text, description);
	widen(first_text, text);
	for (int i = 0; i < TEXT_SIZE; i++)
		last_text[i] = 0;
	field = (SceUtilityOskData){
		.language = PSP_UTILITY_OSK_LANGUAGE_ENGLISH,
		.inputtype = PSP_UTILITY_OSK_INPUTTYPE_LATIN_LOWERCASE,
		.lines = 1,
		.desc = description_text,
		.intext = first_text,
		.outtextlength = TEXT_SIZE,
		.outtext = last_text,
		.outtextlimit = TEXT_SIZE - 1,
	};
	keyboard = (SceUtilityOskParams){.datacount = 1, .data = &field};
	prepare_common(&keyboard.base, sizeof keyboard);
}

struct entry show_keyboard(const char *description, const char *text)
{
	struct entry entry = {0};

	prepare(description, text);
	entry.start = sceUtilityOskInitStart(&keyboard);
	if (entry.start < 0)
		return entry;
	entry.course = run_dialog(&dialog);
	entry.result = keyboard.base.result;
	entry.change = field.result;
	for (int i = 0; i < TEXT_SIZE; i++)
		entry.text[i] = last_text[i];
	return entry;
}
