#include "utility.h"

#include <pspkernel.h>
#include <stddef.h>

/* The numbers are the priorities in the samples of PSPSDK. The status is `documented` in psputility_savedata.h. */
enum {
	GRAPHICS_PRIORITY = 0x11,
	ACCESS_PRIORITY = 0x13,
	FONT_PRIORITY = 0x12,
	SOUND_PRIORITY = 0x10,
	ENGLISH = 1,
	CROSS_ACCEPTS = 1,
	NO_STATUS = 0,
	VISIBLE = 2,
	COMPLETE = 3,
	TIME_OF_POLL = 5000,
	/* 3 seconds. A mode with a dialog waits for a button and does not end. */
	POLLS = 600,
};

void *memset(void *start, int value, size_t size);

SceUtilitySavedataParam request __attribute__((aligned(64)));
u8 data[DATA_SIZE] __attribute__((aligned(64)));

static void copy(char *to, const char *from)
{
	while ((*to++ = *from++))
		;
}

void prepare(PspUtilitySavedataMode mode, const char *save)
{
	memset(&request, 0, sizeof request);
	request.base = (pspUtilityDialogCommon){
		.size = sizeof request,
		.language = ENGLISH,
		.buttonSwap = CROSS_ACCEPTS,
		.graphicsThread = GRAPHICS_PRIORITY,
		.accessThread = ACCESS_PRIORITY,
		.fontThread = FONT_PRIORITY,
		.soundThread = SOUND_PRIORITY,
	};
	request.mode = mode;
	request.overwrite = 1;
	copy(request.gameName, GAME);
	copy(request.saveName, save);
	copy(request.fileName, "DATA.BIN");
	request.dataBuf = data;
	request.dataBufSize = sizeof data;
	request.dataSize = sizeof data;
}

u32 run(void)
{
	int error = sceUtilitySavedataInitStart(&request);

	return error < 0 ? (u32)error : finish();
}

/* The next mode can start only when there is no status. */
u32 finish(void)
{
	for (int i = 0; i < POLLS; i++) {
		int status = sceUtilitySavedataGetStatus();

		if (status == NO_STATUS)
			return request.base.result;
		if (status == VISIBLE)
			sceUtilitySavedataUpdate(1);
		if (status == COMPLETE)
			sceUtilitySavedataShutdownStart();
		sceKernelDelayThread(TIME_OF_POLL);
	}
	return NO_END;
}
