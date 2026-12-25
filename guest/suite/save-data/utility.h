/* Starts one mode of the save-data function of the firmware, and waits for its end. */
#ifndef UTILITY_H
#define UTILITY_H

#include <psptypes.h>
#include <psputility.h>
#include <psputility_savedata.h>

/* The names are invented. No game has this number. */
#define GAME "SUIT00001"
#define FOLDER "ms0:/PSP/SAVEDATA/" GAME

enum { DATA_SIZE = 1000 };

/* The mode did not end. */
#define NO_END 0xffffffffu

extern SceUtilitySavedataParam request;
extern u8 data[DATA_SIZE];

/* Fills `request` for the mode. The program can change it before the start. */
void prepare(PspUtilitySavedataMode mode, const char *save);

/* Gives the error of the start, the result of the mode, or NO_END. */
u32 run(void);

/* Waits until the mode ends, and gives its result. */
u32 finish(void);

#endif
