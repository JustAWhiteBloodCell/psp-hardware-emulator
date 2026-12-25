/* Loads, starts, stops and unloads a second module. See docs/feature-suite.md#modules */
#include <pspkerror.h>
#include <pspkernel.h>
#include "../common/report.h"
#include "part.h"

PSP_MODULE_INFO("SuiteModule", PSP_MODULE_USER, 1, 0);

enum { CHECKS = 16 };

static struct answer answer;

static SceUID load(void)
{
	char path[REPORT_PATH_SIZE];
	SceUID module;

	report_data_path(path, "PART.PRX");
	module = sceKernelLoadModule(path, 0, 0);
	/* Official firmware has a different function for the stick. */
	if ((u32)module == SCE_KERNEL_ERROR_PROHIBIT_LOADMODULE_DEVICE)
		module = sceKernelLoadModuleMs(path, 0, 0);
	return module;
}

static int start(SceUID module)
{
	struct request request = {&answer, PART_WORD};
	int status = -1;

	return sceKernelStartModule(module, sizeof request, &request, &status, 0);
}

static int stop(SceUID module)
{
	struct request request = {&answer, 0};
	int status = -1;

	return sceKernelStopModule(module, sizeof request, &request, &status, 0);
}

static void examine_answer(void)
{
	check("start-argument", PART_WORD, answer.argument);
	check("relocated-call", PART_SUM, answer.direct_call);
	check("relocated-table", PART_SUM, answer.table_call);
	check("relocated-pointer", PART_WORD, answer.pointer);
	check("relocated-address", 1, answer.same_address);
	check("empty-data", 0, answer.empty_data);
	measure("address", answer.address);
}

/* The second load must give new data, and not the data of the first module. */
static void examine_second_load(void)
{
	SceUID module = load();

	answer.starts = 0;
	answer.empty_data = 1;
	check("second-load", 1, module > 0);
	check("second-start", 1, start(module) >= 0);
	check("second-start-data", 1, answer.starts);
	check("second-start-empty-data", 0, answer.empty_data);
	stop(module);
	sceKernelUnloadModule(module);
}

static void examine(void)
{
	SceUID module = load();
	int result;

	if ((u32)module == SCE_KERNEL_ERROR_UNSUPPORTED_PRX_TYPE) {
		refused("load", module);
		return;
	}
	measure("load-result", module);
	check("load", 1, module > 0);
	result = start(module);
	measure("start-result", result);
	check("start", 1, result >= 0);
	examine_answer();
	check("stop", 1, stop(module) >= 0);
	check("stop-runs", PART_STOPPED, answer.stop);
	check("unload", 1, sceKernelUnloadModule(module) >= 0);
	examine_second_load();
	result = sceKernelLoadModule("ms0:/ABSENT.PRX", 0, 0);
	measure("absent-result", result);
	check("absent-file", 1, result < 0);
}

START_PROGRAM("module", CHECKS, examine)
