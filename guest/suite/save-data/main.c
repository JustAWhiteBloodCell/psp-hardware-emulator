/* Saves and loads invented data with the modes that have no dialog.
 * See docs/feature-suite.md#save-data
 *
 * The meaning of the modes is `documented` in psputility_savedata.h of PSPSDK, and the errors in uOFW:
 * https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/include/utility/utility_savedata.h */
#include <pspiofilemgr.h>
#include <pspkernel.h>
#include "../common/report.h"
#include "utility.h"

PSP_MODULE_INFO("SuiteSaveData", PSP_MODULE_USER, 1, 0);

#define FIRST "0000"
#define SECOND "0001"
#define TITLE "Suite: save-data"
#define DETAIL "Invented data"

enum {
	CHECKS = 26,
	DAMAGED_BYTE = 100,
	INVALID_STATUS = 0x80110001,
	INVALID_SIZE = 0x80110004,
	LOAD_BROKEN = 0x80110306,
	LOAD_NO_DATA = 0x80110307,
};

static void fill(u8 first)
{
	for (int i = 0; i < DATA_SIZE; i++)
		data[i] = first + i * 7;
}

static int has_data(u8 first)
{
	for (int i = 0; i < DATA_SIZE; i++)
		if (data[i] != (u8)(first + i * 7))
			return 0;
	return 1;
}

static void copy(char *to, const char *from)
{
	while ((*to++ = *from++))
		;
}

static int is_equal(const char *left, const char *right)
{
	while (*left && *left == *right)
		left++, right++;
	return *left == *right;
}

static int exists(const char *path)
{
	SceIoStat status;

	return sceIoGetstat(path, &status) >= 0;
}

static u32 save(const char *name, u8 first)
{
	fill(first);
	prepare(PSP_UTILITY_SAVEDATA_AUTOSAVE, name);
	copy(request.sfoParam.title, TITLE);
	copy(request.sfoParam.savedataTitle, name);
	copy(request.sfoParam.detail, DETAIL);
	return run();
}

static u32 load(const char *name)
{
	for (int i = 0; i < DATA_SIZE; i++)
		data[i] = 0;
	prepare(PSP_UTILITY_SAVEDATA_AUTOLOAD, name);
	request.dataSize = 0;
	return run();
}

/* An earlier run can leave these files, and 1.50 cannot delete a save without a dialog. */
static void remove_files(void)
{
	sceIoRemove(FOLDER FIRST "/DATA.BIN");
	sceIoRemove(FOLDER FIRST "/PARAM.SFO");
	sceIoRmdir(FOLDER FIRST);
	sceIoRemove(FOLDER SECOND "/DATA.BIN");
	sceIoRemove(FOLDER SECOND "/PARAM.SFO");
	sceIoRmdir(FOLDER SECOND);
}

static void examine_refusals(void)
{
	check("load-absent", LOAD_NO_DATA, load(FIRST));
	check("load-absent-folder", 0, exists(FOLDER FIRST));
	prepare(PSP_UTILITY_SAVEDATA_AUTOLOAD, FIRST);
	request.base.size = 16;
	check("incorrect-size", INVALID_SIZE, sceUtilitySavedataInitStart(&request));
	prepare(PSP_UTILITY_SAVEDATA_AUTOLOAD, FIRST);
	check("start", 0, sceUtilitySavedataInitStart(&request));
	check("start-during-load", INVALID_STATUS, sceUtilitySavedataInitStart(&request));
	check("end-of-load", LOAD_NO_DATA, finish());
}

/* 1 if the file starts with the data, and thus has no encryption. */
static int file_has_data(const char *path)
{
	u8 bytes[16] = {0};
	int file = sceIoOpen(path, PSP_O_RDONLY, 0), is_equal = 1;

	sceIoRead(file, bytes, sizeof bytes);
	sceIoClose(file);
	for (u32 i = 0; i < sizeof bytes; i++)
		is_equal &= bytes[i] == data[i];
	return is_equal;
}

static void examine_save(void)
{
	SceIoStat status = {0};

	check("save", 0, save(FIRST, 1));
	check("save-data-file", 1, exists(FOLDER FIRST "/DATA.BIN"));
	check("save-sfo-file", 1, exists(FOLDER FIRST "/PARAM.SFO"));
	check("save-keeps-data", 1, has_data(1));
	sceIoGetstat(FOLDER FIRST "/DATA.BIN", &status);
	measure("file-size", status.st_size);
	measure("file-has-data", file_has_data(FOLDER FIRST "/DATA.BIN"));
}

static void examine_load(void)
{
	check("load", 0, load(FIRST));
	check("load-data", 1, has_data(1));
	check("load-size", DATA_SIZE, request.dataSize);
	check("load-title", 1, is_equal(request.sfoParam.title, TITLE));
	check("load-save-title", 1, is_equal(request.sfoParam.savedataTitle, FIRST));
	check("load-detail", 1, is_equal(request.sfoParam.detail, DETAIL));
}

static void examine_two_saves(void)
{
	check("save-second", 0, save(SECOND, 2));
	check("save-again", 0, save(FIRST, 3));
	check("load-second", 0, load(SECOND));
	check("load-second-data", 1, has_data(2));
	check("load-again", 0, load(FIRST));
	check("load-again-data", 1, has_data(3));
}

static void examine_sizes(void)
{
	static SceUtilitySavedataMsFreeInfo space;
	static SceUtilitySavedataMsDataInfo existing = {.gameName = GAME, .saveName = FIRST};
	static SceUtilitySavedataUsedDataInfo necessary;

	prepare(SCE_UTILITY_SAVEDATA_SIZES, FIRST);
	request.msFree = &space;
	request.msData = &existing;
	request.utilityData = &necessary;
	check("sizes", 0, run());
	check("sizes-space", 1, space.clusterSize > 0 && space.freeClusters > 0);
	check("sizes-used", 1, existing.info.usedClusters > 0);
	measure("cluster-size", space.clusterSize);
	measure("used-clusters", existing.info.usedClusters);
	measure("necessary-clusters", necessary.usedClusters);
}

static void damage(const char *path)
{
	int file = sceIoOpen(path, PSP_O_RDWR, 0777);
	u8 byte = 0;

	sceIoLseek32(file, DAMAGED_BYTE, PSP_SEEK_SET);
	sceIoRead(file, &byte, 1);
	byte ^= 1;
	sceIoLseek32(file, DAMAGED_BYTE, PSP_SEEK_SET);
	sceIoWrite(file, &byte, 1);
	sceIoClose(file);
}

static void examine_damage(void)
{
	damage(FOLDER SECOND "/DATA.BIN");
	check("load-damaged", LOAD_BROKEN, load(SECOND));
}

static void examine(void)
{
	remove_files();
	examine_refusals();
	examine_save();
	examine_load();
	examine_two_saves();
	examine_sizes();
	examine_damage();
	remove_files();
}

START_PROGRAM("save-data", CHECKS, examine)
