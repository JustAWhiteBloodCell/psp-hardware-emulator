/* Records cases of the CPU, the FPU and the VFPU. README.md tells the owner what it does. */
#include <pspctrl.h>
#include <pspdebug.h>
#include <pspiofilemgr.h>
#include <pspkernel.h>
#include <psppower.h>
#include <psputils.h>
#include "../vfpu_record/output.h"
#include "../vfpu_record/runs.h"
#include "../vfpu_record/stream.h"
#include "record.h"

PSP_MODULE_INFO("Case recorder", PSP_MODULE_USER, 1, 0);

static SceUID file;

/* libpspdebug needs it. */
unsigned int strlen(const char *text)
{
    unsigned int length = 0;
    while (text[length] != 0)
        length++;
    return length;
}

int write_file(const void *data, uint32_t size)
{
    /* The console then does not go into the sleep mode. */
    scePowerTick(PSP_POWER_TICK_ALL);
    return sceIoWrite(file, data, size) == (int)size;
}

void use_new_code(void)
{
    sceKernelDcacheWritebackInvalidateAll();
    sceKernelIcacheInvalidateAll();
}

/* The size of a file on the Memory Stick is correct only after a close. Without PSP_O_APPEND, the
 * size became 0 on firmware 1.50 in our emulator. */
static int keep_file(const char *path)
{
    if (sceIoClose(file) < 0)
        return 0;
    file = sceIoOpen(path, PSP_O_WRONLY | PSP_O_APPEND, 0777);
    return file >= 0;
}

/* If a case stops the program, the screen shows the name of its group, and the file has all groups
 * before it. */
static int record(const char *path)
{
    if (!write_start(sceKernelDevkitVersion()))
        return 0;
    for (int i = 0; i < group_count; i++) {
        pspDebugScreenSetXY(0, 6);
        pspDebugScreenPuts("Group ");
        pspDebugScreenPuts(groups[i].name);
        pspDebugScreenPuts("                ");
        if (!keep_file(path) || !write_group(&groups[i]))
            return 0;
    }
    return write_end();
}

static const char *make_file(const char *path)
{
    file = sceIoOpen(path, PSP_O_WRONLY | PSP_O_CREAT | PSP_O_TRUNC, 0777);
    if (file < 0)
        return "ERROR: the program cannot make the file.";
    int is_complete = record(path);
    if (file < 0 || sceIoClose(file) < 0 || !is_complete)
        return "ERROR: the file is not complete. Is the Memory Stick full?";
    return "Complete.";
}

static void run(const char *program)
{
    char path[MOST_PATH];
    pspDebugScreenPuts("Case recorder 1\n\nDo not remove the Memory Stick or the cable.\n");
    if (!output_path(path, program, "cases.bin")) {
        pspDebugScreenPuts("ERROR: the program is not on the Memory Stick or on host0.\n");
        return;
    }
    pspDebugScreenPuts(path);
    const char *message = make_file(path);
    pspDebugScreenPuts("\n\n");
    pspDebugScreenPuts(message);
}

static void wait_for_circle(void)
{
    SceCtrlData pad;
    pspDebugScreenPuts("\n\nPush the circle button to stop.\n");
    do {
        sceCtrlReadBufferPositive(&pad, 1);
    } while (!(pad.Buttons & PSP_CTRL_CIRCLE));
}

/* A start from the computer has no button and no sceKernelExitGame. The VFPU recorder tells why. */
static int record_and_end(SceSize size, void *arguments)
{
    const char *program = size > 0 ? arguments : "";
    pspDebugScreenInit();
    run(program);
    if (selected_runs(size, program) == ASK) {
        wait_for_circle();
        sceKernelExitGame();
    }
    return 0;
}

/* The program has no C library, because that library needs functions that firmware 1.50 lacks. */
int module_start(SceSize size, void *arguments)
{
    int attributes = PSP_THREAD_ATTR_USER | PSP_THREAD_ATTR_VFPU;
    SceUID thread = sceKernelCreateThread("record", record_and_end, 32, 0x4000, attributes, 0);
    return thread < 0 ? thread : sceKernelStartThread(thread, size, arguments);
}

/* A program for firmware 1.50 starts here. */
int _start(SceSize size, void *arguments) __attribute__((alias("module_start")));
