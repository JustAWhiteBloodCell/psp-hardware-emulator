/* Reads files and sectors of the disc. See docs/feature-suite.md#files-on-the-disc */
#include <pspiofilemgr.h>
#include <pspkernel.h>
#include <pspumd.h>
#include "../common/pattern.h"
#include "../common/report.h"

PSP_MODULE_INFO("SuiteFilesDisc", PSP_MODULE_USER, 1, 0);

/* The file has three sectors, and the last one is not complete. */
enum { CHECKS = 26, SIZE = 5000, SECTOR = 2048, SMALL = 10 };
enum { WAIT = 10 * 1000 * 1000 };

#define FOLDER "disc0:/PSP_GAME/USRDIR"
#define FILE FOLDER "/PATTERN.BIN"

/* The drive writes to complete cache lines. */
static u8 bytes[3 * SECTOR] __attribute__((aligned(64)));
static SceIoStat stat;
static SceIoDirent entry;

/* A program from the stick must connect the disc itself. The user can insert it now. */
static int connect_disc(void)
{
	check("disc", 1, sceUmdWaitDriveStatWithTimer(PSP_UMD_PRESENT, WAIT) >= 0);
	check("connect", 1, sceUmdActivate(1, "disc0:") >= 0);
	check("ready", 1, sceUmdWaitDriveStatWithTimer(PSP_UMD_READY, WAIT) >= 0);
	return sceUmdGetDriveStat() & PSP_UMD_READY;
}

static void examine_read(void)
{
	SceUID file = sceIoOpen(FILE, PSP_O_RDONLY, 0);

	check("open", 1, file >= 0);
	check("read", SIZE, sceIoRead(file, bytes, sizeof bytes));
	check("read-data", SIZE, count_pattern(bytes, 0, SIZE));
	check("read-after-end", 0, sceIoRead(file, bytes, SMALL));
	check("seek-end", SIZE - 4, sceIoLseek32(file, -4, PSP_SEEK_END));
	check("read-to-end", 4, sceIoRead(file, bytes, SMALL));
	check("read-to-end-data", 4, count_pattern(bytes, SIZE - 4, 4));
	check("seek-start", SECTOR - 3, sceIoLseek32(file, SECTOR - 3, PSP_SEEK_SET));
	check("read-sectors", SMALL, sceIoRead(file, bytes, SMALL));
	check("read-sectors-data", SMALL, count_pattern(bytes, SECTOR - 3, SMALL));
	check("seek-current", SECTOR - 3, sceIoLseek32(file, -SMALL, PSP_SEEK_CUR));
	/* 1.50 gives the error 8001000e for an address that is not a multiple of four. */
	measure("read-unaligned", sceIoRead(file, bytes + 1, SMALL));
	sceIoClose(file);
}

static void examine_status(void)
{
	check("status", 1, sceIoGetstat(FILE, &stat) >= 0);
	check("status-size", SIZE, stat.st_size);
	check("status-file", 1, FIO_S_ISREG(stat.st_mode));
	measure("first-sector", stat.st_private[0]);
}

static void examine_folder(void)
{
	SceUID folder = sceIoDopen(FOLDER);
	int files = 0, result;

	check("open-folder", 1, folder >= 0);
	while ((result = sceIoDread(folder, &entry)) > 0)
		files += FIO_S_ISREG(entry.d_stat.st_mode);
	check("folder-end", 0, result);
	check("folder-files", 1, files);
	sceIoDclose(folder);
}

static void examine_asynchronous(void)
{
	SceUID file = sceIoOpen(FILE, PSP_O_RDONLY, 0);
	SceInt64 result = 0;

	make_pattern(bytes, 1, SIZE);
	sceIoReadAsync(file, bytes, SIZE);
	measure("poll-async", sceIoPollAsync(file, &result));
	sceIoWaitAsync(file, &result);
	check("read-async", SIZE, result);
	check("read-async-data", SIZE, count_pattern(bytes, 0, SIZE));
	sceIoClose(file);
}

/* Adds the number without zeros before it, because the name must be short.
 * Gives the end of the text. */
static char *add_hex(char *text, u32 value)
{
	if (value >= 16)
		text = add_hex(text, value / 16);
	*text++ = "0123456789abcdef"[value % 16];
	return text;
}

static char *add(char *text, const char *more)
{
	while (*more)
		*text++ = *more++;
	return text;
}

/* A game can open a range of sectors by its number, without a file name. */
static void examine_sectors(void)
{
	char path[REPORT_PATH_SIZE], *end;
	SceUID file;

	end = add_hex(add(path, "disc0:/sce_lbn0x"), stat.st_private[0]);
	end = add_hex(add(end, "_size0x"), SIZE);
	*end = 0;
	file = sceIoOpen(path, PSP_O_RDONLY, 0);
	check("open-sectors", 1, file >= 0);
	make_pattern(bytes, 1, SIZE);
	check("read-sectors-of-file", SIZE, sceIoRead(file, bytes, SIZE));
	check("sectors-data", SIZE, count_pattern(bytes, 0, SIZE));
	sceIoClose(file);
	/* 1.50 refuses a name of 32 characters, with the error 80010016. */
	measure("range-32-characters",
	        sceIoOpen("disc0:/sce_lbn0x00000010_size0x00000800", PSP_O_RDONLY, 0));
}

static void examine(void)
{
	if (!connect_disc())
		return;
	examine_read();
	examine_status();
	examine_folder();
	examine_asynchronous();
	examine_sectors();
	check("absent-file", 1, sceIoOpen(FOLDER "/ABSENT.BIN", PSP_O_RDONLY, 0) < 0);
	measure("write", sceIoOpen(FILE, PSP_O_WRONLY, 0));
}

START_PROGRAM("files-disc", CHECKS, examine)
