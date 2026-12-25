/* Uses files and folders on the Memory Stick. See docs/feature-suite.md#files-on-the-stick */
#include <pspiofilemgr.h>
#include <pspkernel.h>
#include "../common/pattern.h"
#include "../common/report.h"

PSP_MODULE_INFO("SuiteFilesStick", PSP_MODULE_USER, 1, 0);

/* The file has more than one cluster of 32 KiB, and its end is not the end of a sector. */
enum { CHECKS = 35, PART = 8192, PARTS = 5, REST = 100, SIZE = PARTS * PART + REST, MODE = 0777 };
enum { ACROSS_CLUSTERS = 32768 - 3, SMALL = 10 };

#define FOLDER "ms0:/SUITE/WORK"
#define FIRST FOLDER "/FIRST.BIN"
#define SECOND FOLDER "/A second long name.bin"

static u8 bytes[PART];
static SceIoStat stat;
static SceIoDirent entry;

/* Files of an earlier run that stopped must not change the results. */
static void remove_old_files(void)
{
	sceIoRemove(FIRST);
	sceIoRemove(SECOND);
	sceIoRmdir(FOLDER);
}

static u32 write_pattern(SceUID file)
{
	u32 written = 0;

	for (u32 at = 0; at < SIZE; at += PART) {
		u32 size = SIZE - at < PART ? SIZE - at : PART;

		make_pattern(bytes, at, size);
		written += sceIoWrite(file, bytes, size);
	}
	return written;
}

static u32 read_pattern(SceUID file)
{
	u32 correct = 0;
	int size;

	while ((size = sceIoRead(file, bytes, PART)) > 0)
		correct += count_pattern(bytes, correct, size);
	return correct;
}

static void examine_write(void)
{
	SceUID file;

	check("make-folder", 0, sceIoMkdir(FOLDER, MODE));
	file = sceIoOpen(FIRST, PSP_O_WRONLY | PSP_O_CREAT | PSP_O_TRUNC, MODE);
	check("create", 1, file >= 0);
	check("write", SIZE, write_pattern(file));
	check("close", 1, sceIoClose(file) >= 0);
}

static void examine_read(void)
{
	SceUID file = sceIoOpen(FIRST, PSP_O_RDONLY, 0);

	check("open", 1, file >= 0);
	check("read", SIZE, read_pattern(file));
	check("read-after-end", 0, sceIoRead(file, bytes, SMALL));
	check("seek-end", SIZE - 4, sceIoLseek32(file, -4, PSP_SEEK_END));
	check("read-to-end", 4, sceIoRead(file, bytes, SMALL));
	check("read-to-end-data", 4, count_pattern(bytes, SIZE - 4, 4));
	check("seek-start", ACROSS_CLUSTERS, sceIoLseek32(file, ACROSS_CLUSTERS, PSP_SEEK_SET));
	check("read-clusters", SMALL, sceIoRead(file, bytes, SMALL));
	check("read-clusters-data", SMALL, count_pattern(bytes, ACROSS_CLUSTERS, SMALL));
	check("seek-current", ACROSS_CLUSTERS, sceIoLseek32(file, -SMALL, PSP_SEEK_CUR));
	sceIoClose(file);
}

/* Writes the last part of the pattern again, but from the start of the pattern. */
static void examine_change(void)
{
	SceUID file = sceIoOpen(FIRST, PSP_O_RDWR, 0);

	make_pattern(bytes, 0, SMALL);
	sceIoLseek32(file, ACROSS_CLUSTERS, PSP_SEEK_SET);
	check("change", SMALL, sceIoWrite(file, bytes, SMALL));
	sceIoLseek32(file, ACROSS_CLUSTERS - SMALL, PSP_SEEK_SET);
	sceIoRead(file, bytes, 3 * SMALL);
	check("change-before", SMALL, count_pattern(bytes, ACROSS_CLUSTERS - SMALL, SMALL));
	check("change-data", SMALL, count_pattern(bytes + SMALL, 0, SMALL));
	check("change-after", SMALL,
	      count_pattern(bytes + 2 * SMALL, ACROSS_CLUSTERS + SMALL, SMALL));
	sceIoClose(file);
	file = sceIoOpen(FIRST, PSP_O_WRONLY | PSP_O_APPEND, 0);
	check("append", SMALL, sceIoWrite(file, bytes, SMALL));
	sceIoClose(file);
	check("status", 1, sceIoGetstat(FIRST, &stat) >= 0);
	check("status-size", SIZE + SMALL, stat.st_size);
	check("status-file", 1, FIO_S_ISREG(stat.st_mode));
}

static int is_name(const char *name)
{
	const char *expected = "A second long name.bin";

	while (*expected && *expected == *name)
		expected++, name++;
	return *expected == *name;
}

static void examine_folder(void)
{
	SceUID folder = sceIoDopen(FOLDER);
	int found = 0, files = 0, result;

	check("open-folder", 1, folder >= 0);
	while ((result = sceIoDread(folder, &entry)) > 0) {
		files += FIO_S_ISREG(entry.d_stat.st_mode);
		found += is_name(entry.d_name);
	}
	check("folder-end", 0, result);
	check("folder-files", 1, files);
	check("folder-name", 1, found);
	sceIoDclose(folder);
}

static int can_open(const char *path)
{
	SceUID file = sceIoOpen(path, PSP_O_RDONLY, 0);

	if (file >= 0)
		sceIoClose(file);
	return file >= 0;
}

static void examine_names(void)
{
	/* On 1.50, the new name has no folder or the complete path. We examine the path. */
	check("rename", 1, sceIoRename(FIRST, SECOND) >= 0);
	check("rename-old", 0, can_open(FIRST));
	check("rename-new", 1, can_open(SECOND));
	examine_folder();
	check("remove", 1, sceIoRemove(SECOND) >= 0);
	check("remove-file", 0, can_open(SECOND));
}

static void examine_asynchronous(void)
{
	SceUID file = sceIoOpen(FIRST, PSP_O_RDWR | PSP_O_CREAT | PSP_O_TRUNC, MODE);
	SceInt64 result = 0;

	make_pattern(bytes, 0, PART);
	sceIoWriteAsync(file, bytes, PART);
	sceIoWaitAsync(file, &result);
	check("write-async", PART, result);
	sceIoLseek32(file, 0, PSP_SEEK_SET);
	make_pattern(bytes, 1, PART);
	sceIoReadAsync(file, bytes, PART);
	measure("poll-async", sceIoPollAsync(file, &result));
	sceIoWaitAsync(file, &result);
	check("read-async", PART, result);
	check("read-async-data", PART, count_pattern(bytes, 0, PART));
	sceIoClose(file);
	sceIoRemove(FIRST);
	check("remove-folder", 0, sceIoRmdir(FOLDER));
}

static void examine(void)
{
	remove_old_files();
	examine_write();
	examine_read();
	examine_change();
	examine_names();
	examine_asynchronous();
	measure("absent-file", sceIoOpen(FIRST, PSP_O_RDONLY, 0));
}

START_PROGRAM("files-stick", CHECKS, examine)
