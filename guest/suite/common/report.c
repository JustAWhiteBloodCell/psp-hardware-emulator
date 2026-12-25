#include "report.h"

#include <pspdisplay.h>
#include <pspiofilemgr.h>
#include <pspkernel.h>
#include "cells.h"

enum { LINE_SIZE = 128, PATH_SIZE = 64, STACK = 0x4000, PRIORITY = 0x20, MODE = 0777 };

#ifdef DELIBERATE_ERROR
enum { WRONG_BITS = 1 };
#else
enum { WRONG_BITS = 0 };
#endif

struct line {
	char text[LINE_SIZE];
	int size;
};

static struct {
	const char *name;
	void (*examine)(void);
	const char *way;
	char file[PATH_SIZE];
	int checks, done, failures;
} report;

static void add(struct line *line, const char *text)
{
	while (*text && line->size < LINE_SIZE - 1)
		line->text[line->size++] = *text++;
	line->text[line->size] = 0;
}

static void add_hex(struct line *line, u32 value)
{
	char digits[9] = {0};

	for (int i = 7; i >= 0; i--, value >>= 4)
		digits[i] = "0123456789abcdef"[value & 15];
	add(line, digits);
}

static void add_decimal(struct line *line, unsigned value)
{
	char digit[2] = {'0' + value % 10, 0};

	if (value >= 10)
		add_decimal(line, value / 10);
	add(line, digit);
}

/* Each line has its own open and close, so it stays after a stop of the program. */
static void write_line(struct line *line, int flags)
{
	int file = sceIoOpen(report.file, PSP_O_WRONLY | PSP_O_CREAT | flags, MODE);

	add(line, "\n");
	sceIoWrite(file, line->text, line->size);
	sceIoClose(file);
}

static void write_result(const char *kind, const char *name, u32 value)
{
	struct line line = {0};

	add(&line, kind);
	add(&line, name);
	add(&line, " ");
	add_hex(&line, value);
	write_line(&line, PSP_O_APPEND);
}

static void write_failure(const char *name, u32 expected, u32 value)
{
	struct line line = {0};

	add(&line, "fail ");
	add(&line, name);
	add(&line, " expected ");
	add_hex(&line, expected);
	add(&line, " got ");
	add_hex(&line, value);
	write_line(&line, PSP_O_APPEND);
}

void check(const char *name, u32 expected, u32 value)
{
	int is_correct;

	/* The deliberate error shows that the program can fail. */
	if (report.done == 0)
		expected ^= WRONG_BITS;
	is_correct = expected == value;
	if (is_correct)
		write_result("ok ", name, value);
	else
		write_failure(name, expected, value);
	report.failures += !is_correct;
	draw_cell(report.done++, is_correct ? CELL_CORRECT : CELL_WRONG);
}

void measure(const char *name, u32 value)
{
	write_result("measure ", name, value);
}

static int exists(const char *path)
{
	int file = sceIoOpen(path, PSP_O_RDONLY, 0);

	if (file < 0)
		return 0;
	sceIoClose(file);
	return 1;
}

static void make_path(char *path, const char *folder, const char *middle, const char *end)
{
	struct line line = {0};

	add(&line, folder);
	add(&line, report.name);
	add(&line, middle);
	add(&line, end);
	for (int i = 0; i <= line.size && i < PATH_SIZE; i++)
		path[i] = line.text[i];
	path[PATH_SIZE - 1] = 0;
}

/* A program from an ISO on the stick also has a path of the disc drive. */
static const char *find_way(SceSize size, const char *path)
{
	char iso[PATH_SIZE];

	if (size < 4 || path[0] != 'd')
		return "stick";
	make_path(iso, "ms0:/ISO/", ".ISO", "");
	return exists(iso) ? "iso" : "disc";
}

static void write_start(void)
{
	struct line first = {0}, second = {0};

	add(&first, "start ");
	add(&first, report.name);
	add(&first, " ");
	add(&first, report.way);
	add(&first, " ");
	add_hex(&first, sceKernelDevkitVersion());
	write_line(&first, PSP_O_TRUNC);
	add(&second, "checks ");
	add_decimal(&second, report.checks);
	write_line(&second, PSP_O_APPEND);
}

static void write_end(void)
{
	struct line line = {0};
	int is_pass = report.failures == 0 && report.done == report.checks;

	add(&line, is_pass ? "PASS" : "FAIL");
	write_line(&line, PSP_O_APPEND);
	draw_border(is_pass ? CELL_CORRECT : CELL_WRONG);
}

static int leave(int first, int second, void *common)
{
	(void)first, (void)second, (void)common;
	sceKernelExitGame();
	return 0;
}

static int run(SceSize size, void *path)
{
	report.way = find_way(size, path);
	make_path(report.file, "ms0:/SUITE/", "-", report.way);
	sceIoMkdir("ms0:/SUITE", MODE);
	write_start();
	show_cells(report.checks);
	report.examine();
	write_end();
	/* HOME ends the program. */
	sceKernelRegisterExitCallback(sceKernelCreateCallback("leave", leave, 0));
	sceKernelSleepThreadCB();
	return 0;
}

int report_program(const char *name, int checks, void (*examine)(void), SceSize size, void *path)
{
	SceUID thread;

	report.name = name;
	report.checks = checks;
	report.examine = examine;
	thread = sceKernelCreateThread(name, run, PRIORITY, STACK, PSP_THREAD_ATTR_USER, 0);
	return sceKernelStartThread(thread, size, path);
}
