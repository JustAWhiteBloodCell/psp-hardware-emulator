/* Measures the division by W of the GE. README.md tells the owner of a console what it does. */
#include <pspdebug.h>
#include <pspdisplay.h>
#include <pspge.h>
#include <pspiofilemgr.h>
#include <pspkernel.h>
#include <psppower.h>
#include "depths.h"
#include "ge.h"
#include "output.h"
#include "record.h"
#include "runs.h"

PSP_MODULE_INFO("GE division recorder", PSP_MODULE_USER, 1, 0);

#define UNCACHED 0x40000000
/* The GE keeps the pixels of a depth buffer in a different sequence. With a color buffer of 16
 * bits, the CPU sees them in the usual sequence here, if it reads 16 bits. The section ORDER
 * examines this. */
#define DEPTHS_FOR_CPU (DEPTHS + 0x00200000)
#define LIST_TIME 2000000 /* microseconds for one list */
#define RUN_TIME 90000000 /* microseconds for the full program */
#define POLL_TIME 100
#define CANCEL_ALL 1

static SceUID file;
static uint32_t start_time;
static PspGeContext old_context;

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

static void clear(uint32_t address)
{
    volatile uint32_t *words = (volatile uint32_t *)(address | UNCACHED);
    for (int i = 0; i < SIDE * SIDE / 2; i++)
        words[i] = 0;
}

void ge_clear(void)
{
    clear(COLORS);
    clear(DEPTHS);
}

volatile uint16_t *ge_colors(void)
{
    return (volatile uint16_t *)(COLORS | UNCACHED);
}

volatile uint16_t *ge_depths(void)
{
    return (volatile uint16_t *)(DEPTHS_FOR_CPU | UNCACHED);
}

uint32_t ge_address(const volatile void *data)
{
    if (data == ge_depths())
        return DEPTHS;
    return (uint32_t)data & 0x0FFFFFFF;
}

uint32_t ge_read(uint32_t address)
{
    return *(volatile uint32_t *)(address | UNCACHED);
}

void ge_write(uint32_t address, uint32_t value)
{
    *(volatile uint32_t *)(address | UNCACHED) = value;
}

int ge_set_width(uint32_t width)
{
    return sceGeEdramSetAddrTranslation((int)width);
}

uint32_t ge_time(void)
{
    return sceKernelGetSystemTimeLow();
}

static uint32_t time_since(uint32_t time)
{
    return ge_time() - time;
}

static int wait_for_list(int list)
{
    uint32_t start = sceKernelGetSystemTimeLow();
    while (time_since(start) < LIST_TIME) {
        int state = sceGeListSync(list, 1);
        if (state == PSP_GE_LIST_DONE)
            return 1;
        if (state < 0)
            return 0;
        sceKernelDelayThread(POLL_TIME);
    }
    return 0;
}

int ge_run(const uint32_t *list, uint32_t count)
{
    (void)count;
    if (time_since(start_time) > RUN_TIME)
        return 0;
    sceKernelDcacheWritebackAll();
    int number = sceGeListEnQueue(list, 0, -1, 0);
    if (number < 0)
        return 0;
    if (wait_for_list(number))
        return 1;
    PspGeBreakParam unused;
    sceGeBreak(CANCEL_ALL, &unused);
    return 0;
}

static int record_short(void)
{
    return record(SHORT);
}

static int record_full(void)
{
    return record(FULL);
}

static const char *make_file(const char *path, int (*measure)(void))
{
    file = sceIoOpen(path, PSP_O_WRONLY | PSP_O_CREAT | PSP_O_TRUNC, 0777);
    if (file < 0)
        return "ERROR: the program cannot make the file.\n";
    start_time = sceKernelGetSystemTimeLow();
    sceGeSaveContext(&old_context);
    int is_complete = measure();
    sceGeRestoreContext(&old_context);
    if (sceIoClose(file) < 0 || !is_complete)
        return "ERROR: the file is not complete.\n";
    return "Complete.\n";
}

static int is_on_computer(const char *program)
{
    const char *device = "host0:/";
    while (*device != 0)
        if (*program++ != *device++)
            return 0;
    return 1;
}

static const char *run(SceSize size, const char *program)
{
    char path[MOST_PATH];
    const char *name = "short.bin";
    int (*measure)(void) = record_short;
    if (has_argument(size, program, "full")) {
        name = "full.bin";
        measure = record_full;
    } else if (has_argument(size, program, "depths")) {
        name = "depths.bin";
        measure = record_depths;
    }
    if (size == 0 || !is_on_computer(program) || !output_path(path, program, name))
        return "ERROR: start the program from host0.\n";
    return make_file(path, measure);
}

/* PSPLINK continues to operate, because only this thread ends. */
static int record_and_end(SceSize size, void *arguments)
{
    void *picture;
    int width, format;
    int has_picture = sceDisplayGetFrameBuf(&picture, &width, &format, 0) >= 0 && picture != 0;
    pspDebugScreenInit();
    pspDebugScreenPuts("GE division recorder 1\n\nDo not remove the cable.\n\n");
    pspDebugScreenPuts(run(size, arguments));
    sceKernelDelayThread(3000000);
    if (has_picture)
        sceDisplaySetFrameBuf(picture, width, format, 1);
    return 0;
}

/* The program has no C library, because it does not need one. */
int module_start(SceSize size, void *arguments)
{
    SceUID thread
        = sceKernelCreateThread("record", record_and_end, 32, 0x4000, PSP_THREAD_ATTR_USER, 0);
    return thread < 0 ? thread : sceKernelStartThread(thread, size, arguments);
}
