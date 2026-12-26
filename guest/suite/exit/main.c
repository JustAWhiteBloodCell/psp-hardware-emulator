/* Registers the callback for the exit, and starts this program a second time.
 * See docs/feature-suite.md#exit
 *
 * The first start only gives its values to the second one. The second start makes all checks, so
 * the result file is complete only if the second start operates.
 * The meaning of the functions is `documented` in psploadexec.h and pspthreadman.h of PSPSDK. */
#include <pspkernel.h>
#include <psploadexec.h>

#include "../common/report.h"

PSP_MODULE_INFO("SuiteExit", PSP_MODULE_USER, 1, 0);

enum { CHECKS = 8, MARK = 0x45584954, VALUE = 0x12345678, WAIT = 100000 };

/* The argument of the second start. The path is first, as in a usual start. */
static struct argument {
	char path[REPORT_PATH_SIZE];
	u32 mark, value;
	int callback, registration, notification, calls, given;
	u32 free_memory;
} argument;

static int calls, given;
static u32 variable_with_value = VALUE, variable_without_value;

static int count(int first, int number, void *common)
{
	(void)first, (void)common;
	calls++;
	given = number;
	return 0;
}

/* HOME calls the callback only after a person presses it, so the program itself calls it. */
static void examine_callback(void)
{
	argument.callback = sceKernelCreateCallback("exit", count, 0);
	argument.registration = sceKernelRegisterExitCallback(argument.callback);
	argument.notification = sceKernelNotifyCallback(argument.callback, 7);
	sceKernelDelayThreadCB(WAIT);
	argument.calls = calls;
	argument.given = given;
}

static void start_again(void)
{
	SceKernelLoadExecParam param = {sizeof(param), sizeof(argument), &argument, 0};

	examine_callback();
	argument.mark = MARK;
	argument.value = VALUE;
	argument.free_memory = sceKernelTotalFreeMemSize();
	/* The second start must get the values of its file, and not these. */
	variable_with_value = 0;
	variable_without_value = VALUE;
	/* A firmware can refuse the file after it stopped this program. This line is then the last one. */
	measure("start-of-second", 1);
	refused("load-exec", sceKernelLoadExec(argument.path, &param));
}

static void examine_second_start(void)
{
	check("argument", VALUE, argument.value);
	check("callback", 1, argument.callback > 0);
	check("registration", 0, argument.registration);
	check("notification", 0, argument.notification);
	check("callback-calls", 1, argument.calls);
	check("callback-argument", 7, argument.given);
	check("variable-with-value", VALUE, variable_with_value);
	check("variable-without-value", 0, variable_without_value);
	measure("free-memory-first", argument.free_memory);
	measure("free-memory-second", sceKernelTotalFreeMemSize());
}

static void copy_argument(const char *from, SceSize size)
{
	char *to = (char *)&argument;

	for (SceSize i = 0; i < size && i < sizeof(argument); i++)
		to[i] = from[i];
}

int _start(SceSize size, void *path)
{
	copy_argument(path, size);
	if (size == sizeof(argument) && argument.mark == MARK)
		return report_program("exit", CHECKS, examine_second_start, size, path);
	return report_program("exit", CHECKS, start_again, size, path);
}
