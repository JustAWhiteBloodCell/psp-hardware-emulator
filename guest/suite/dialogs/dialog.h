/* Runs one dialog of the firmware from its start to its end. */
#ifndef DIALOG_H
#define DIALOG_H

#include <psptypes.h>
#include <psputility.h>

/* The functions that are different for each type of dialog. */
struct dialog {
	int (*status)(void);
	void (*update)(void);
	void (*shut_down)(void);
};

/* What the program saw while the dialog was open. */
struct course {
	/* Each new status is one more digit, for example 0x1230. */
	u32 statuses;
	/* The largest number of changed pixels in one picture. */
	u32 changes;
	/* PSP_CTRL_CROSS or PSP_CTRL_CIRCLE, the last one while the dialog was visible. */
	u32 button;
};

/* The first part of the data of each dialog. */
void prepare_common(pspUtilityDialogCommon *common, u32 size);

/* Reads which button accepts in this region. Gives the error, or
 * 0 for the circle and 1 for the cross. */
int read_accept_button(void);

/* PSP_CTRL_CROSS or PSP_CTRL_CIRCLE. */
u32 accept_button(void);

/* Draws pictures until the dialog closes. The user has one minute to close it. */
struct course run_dialog(const struct dialog *dialog);

#endif
