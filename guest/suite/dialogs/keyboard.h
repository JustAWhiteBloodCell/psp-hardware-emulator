/* Shows the keyboard of the firmware with a text in it. */
#ifndef KEYBOARD_H
#define KEYBOARD_H

#include "dialog.h"

enum { TEXT_SIZE = 32 };

struct entry {
	int start;
	int result;
	/* One of SceUtilityOskResult. */
	int change;
	u16 text[TEXT_SIZE];
	struct course course;
};

struct entry show_keyboard(const char *description, const char *text);

#endif
