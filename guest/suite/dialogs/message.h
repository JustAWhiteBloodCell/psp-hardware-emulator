/* Shows the messages of the firmware. */
#ifndef MESSAGE_H
#define MESSAGE_H

#include "dialog.h"

struct answer {
	int start;
	int result;
	/* One of pspUtilityMsgDialogPressed. */
	u32 pressed;
	struct course course;
};

struct answer show_text(const char *text, int options);
struct answer show_error(u32 error);
int start_with_incorrect_size(void);

#endif
