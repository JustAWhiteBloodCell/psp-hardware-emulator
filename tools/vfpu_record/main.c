/* Records results of the VFPU. README.md tells the owner of a console what it does. */
#include <pspctrl.h>
#include <pspdebug.h>
#include <pspiofilemgr.h>
#include <pspkernel.h>
#include <psppower.h>
#include "output.h"
#include "record.h"

PSP_MODULE_INFO("VFPU recorder", PSP_MODULE_USER, 1, 0);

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

static void show_number(int number)
{
    char text[] = "   0";
    for (int i = sizeof text - 2; number > 0; i--, number /= 10)
        text[i] = '0' + number % 10;
    pspDebugScreenPuts(text);
}

static void show_part(int number)
{
    pspDebugScreenSetXY(0, 6);
    pspDebugScreenPuts("Part");
    show_number(number);
    pspDebugScreenPuts(" of");
    show_number(section_count);
}

static int record(uint32_t most)
{
    if (!write_start(sceKernelDevkitVersion()))
        return 0;
    for (int i = 0; i < section_count; i++) {
        show_part(i + 1);
        if (!write_section(&sections[i], most))
            return 0;
    }
    return write_end();
}

static const char *make_file(const char *path, uint32_t most)
{
    file = sceIoOpen(path, PSP_O_WRONLY | PSP_O_CREAT | PSP_O_TRUNC, 0777);
    if (file < 0)
        return "ERROR: the program cannot make the file.";
    int is_complete = record(most);
    if (sceIoClose(file) < 0 || !is_complete)
        return "ERROR: the file is not complete. Is the Memory Stick full?";
    return "Complete.";
}

static void run(const char *program, const char *name, uint32_t most)
{
    char path[MOST_PATH];
    pspDebugScreenClear();
    pspDebugScreenPuts("VFPU recorder 1\n\nDo not remove the Memory Stick or the cable.\n");
    if (!output_path(path, program, name)) {
        pspDebugScreenPuts("ERROR: the program is not on the Memory Stick or on host0.\n");
        return;
    }
    pspDebugScreenPuts(path);
    const char *message = make_file(path, most);
    pspDebugScreenPuts("\n\n");
    pspDebugScreenPuts(message);
}

static uint32_t wait_for_button(uint32_t buttons)
{
    SceCtrlData pad;
    do {
        sceCtrlReadBufferPositive(&pad, 1);
    } while (!(pad.Buttons & buttons));
    return pad.Buttons & buttons;
}

/* The arguments are texts, one after the other. The first one is the path of the program. */
static int has_full_argument(SceSize size, const char *arguments)
{
    SceSize second = strlen(arguments) + 1;
    return second < size && arguments[second] == 'f';
}

static int record_and_exit(SceSize size, void *arguments)
{
    const char *program = size > 0 ? arguments : "";
    pspDebugScreenInit();
    int is_full = size > 0 && has_full_argument(size, program);
    if (!is_full) {
        run(program, "short.bin", SHORT_COUNT);
        pspDebugScreenPuts("\n\nCross: start the full run.  Circle: stop.\n");
        is_full = wait_for_button(PSP_CTRL_CROSS | PSP_CTRL_CIRCLE) & PSP_CTRL_CROSS;
    }
    if (is_full) {
        run(program, "vfpu.bin", FULL_COUNT);
        pspDebugScreenPuts("\n\nPush the circle button to stop.\n");
        wait_for_button(PSP_CTRL_CIRCLE);
    }
    sceKernelExitGame();
    return 0;
}

/* The program has no C library, because that library needs functions that firmware 1.50 lacks. */
int module_start(SceSize size, void *arguments)
{
    int attributes = PSP_THREAD_ATTR_USER | PSP_THREAD_ATTR_VFPU;
    SceUID thread = sceKernelCreateThread("record", record_and_exit, 32, 0x4000, attributes, 0);
    return thread < 0 ? thread : sceKernelStartThread(thread, size, arguments);
}

/* A program for firmware 1.50 starts here. */
int _start(SceSize size, void *arguments) __attribute__((alias("module_start")));
