#include "report.h"

#include <pspdisplay.h>
#include <pspiofilemgr.h>
#include <pspkernel.h>
#include "cells.h"

enum { LINE_SIZE = 128, PATH_SIZE = REPORT_PATH_SIZE, STACK = 0x4000, PRIORITY = 0x20, MODE = 0777 };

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
	int checks, done, failures, is_refused, is_absent, is_on_stick;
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

void refused(const char *name, u32 error)
{
	report.is_refused = 1;
	write_result("refused ", name, error);
}

void absent(const char *name, u32 error)
{
	report.is_absent = 1;
	write_result("absent ", name, error);
}

static int exists(const char *path)
{
	int file = sceIoOpen(path, PSP_O_RDONLY, 0);

	if (file < 0)
		return 0;
	sceIoClose(file);
	return 1;
}

static void join(char *path, const char *const *parts)
{
	struct line line = {0};

	while (*parts)
		add(&line, *parts++);
	for (int i = 0; i <= line.size && i < PATH_SIZE; i++)
		path[i] = line.text[i];
	path[PATH_SIZE - 1] = 0;
}

void report_data_path(char *path, const char *file)
{
	const char *const disc[] = {"disc0:/PSP_GAME/USRDIR/", file, 0};
	const char *const stick[] = {"ms0:/PSP/GAME/", report.name, "/", file, 0};

	join(path, report.is_on_stick ? stick : disc);
}

/* A program from an ISO on the stick also has a path of the disc drive. */
static const char *find_way(SceSize size, const char *path)
{
	const char *const parts[] = {"ms0:/ISO/", report.name, ".ISO", 0};
	char iso[PATH_SIZE];

	report.is_on_stick = size < 4 || path[0] != 'd';
	if (report.is_on_stick)
		return "stick";
	join(iso, parts);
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

	if ((report.is_refused || report.is_absent) && report.failures == 0) {
		add(&line, report.is_refused ? "REFUSED" : "NOT RUN");
		draw_border(CELL_REFUSED);
	} else {
		add(&line, is_pass ? "PASS" : "FAIL");
		draw_border(is_pass ? CELL_CORRECT : CELL_WRONG);
	}
	write_line(&line, PSP_O_APPEND);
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
	join(report.file, (const char *const[]){"ms0:/SUITE/", report.name, "-", report.way, ".TXT", 0});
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
