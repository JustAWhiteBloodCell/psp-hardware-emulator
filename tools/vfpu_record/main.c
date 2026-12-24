/* Records results of the VFPU. README.md tells the owner of a console what it does. */
#include <pspctrl.h>
#include <pspdebug.h>
#include <pspiofilemgr.h>
#include <pspkernel.h>
#include "record.h"

#define FOLDER "ms0:/VFPUREC"
#define FILE_NAME FOLDER "/vfpu.bin"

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
    pspDebugScreenSetXY(0, 4);
    pspDebugScreenPuts("Part");
    show_number(number);
    pspDebugScreenPuts(" of");
    show_number(section_count);
}

static int record(void)
{
    if (!write_start(sceKernelDevkitVersion()))
        return 0;
    for (int i = 0; i < section_count; i++) {
        show_part(i + 1);
        if (!write_section(&sections[i], FULL_COUNT))
            return 0;
    }
    return write_end();
}

static const char *make_file(void)
{
    sceIoMkdir(FOLDER, 0777);
    file = sceIoOpen(FILE_NAME, PSP_O_WRONLY | PSP_O_CREAT | PSP_O_TRUNC, 0777);
    if (file < 0)
        return "ERROR: the program cannot make the file.";
    int is_complete = record();
    if (sceIoClose(file) < 0 || !is_complete)
        return "ERROR: the file is not complete. Is the Memory Stick full?";
    return "Complete. The file is " FILE_NAME;
}

static void wait_for_cross(void)
{
    SceCtrlData pad;
    do {
        sceCtrlReadBufferPositive(&pad, 1);
    } while (!(pad.Buttons & PSP_CTRL_CROSS));
}

static int run(SceSize size, void *arguments)
{
    (void)size, (void)arguments;
    pspDebugScreenInit();
    pspDebugScreenPuts("VFPU recorder 1\n\nDo not remove the Memory Stick.\n");
    const char *message = make_file();
    pspDebugScreenPuts("\n\n");
    pspDebugScreenPuts(message);
    pspDebugScreenPuts("\n\nPush the cross button to stop.\n");
    wait_for_cross();
    sceKernelExitGame();
    return 0;
}

/* The program has no C library, because that library needs functions that firmware 1.50 lacks. */
int _start(SceSize size, void *arguments)
{
    int attributes = PSP_THREAD_ATTR_USER | PSP_THREAD_ATTR_VFPU;
    SceUID thread = sceKernelCreateThread("record", run, 32, 0x4000, attributes, 0);
    return thread < 0 ? thread : sceKernelStartThread(thread, size, arguments);
}
