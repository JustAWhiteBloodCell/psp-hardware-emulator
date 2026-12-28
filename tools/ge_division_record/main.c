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
#define RUN_TIME 90000000 /* microseconds to the last list */
#define FILE_TIME 110000000 /* microseconds to the last write */
#define BLOCK 0x4000
#define POLL_TIME 100
#define CANCEL_ALL 1

/* The Makefile sets the name of a run for a build that starts from the Memory Stick. The menu gives
 * no second argument, so the name takes its place. */
#ifdef STICK_TEST
#define IS_STICK_TEST 1
#else
#define IS_STICK_TEST 0
#define STICK_TEST ""
#endif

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

uint32_t ge_time(void)
{
    return sceKernelGetSystemTimeLow();
}

static uint32_t time_since(uint32_t time)
{
    return ge_time() - time;
}

/* The console does not go into the sleep mode before its next usual time for that. */
static void keep_awake(void)
{
    scePowerTick(PSP_POWER_TICK_ALL);
}

int write_file(const void *data, uint32_t size)
{
    const uint8_t *bytes = data;
    while (size > 0) {
        uint32_t part = size < BLOCK ? size : BLOCK;
        if (time_since(start_time) > FILE_TIME)
            return 0;
        keep_awake();
        if (sceIoWrite(file, bytes, part) != (int)part)
            return 0;
        bytes += part;
        size -= part;
    }
    return 1;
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

static int wait_for_list(int list)
{
    uint32_t start = ge_time();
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
    keep_awake();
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

static const char *record_divisions(enum size size)
{
    sceGeSaveContext(&old_context);
    int is_complete = record(size);
    sceGeRestoreContext(&old_context);
    return is_complete ? "Complete.\n" : "ERROR: the file is not complete.\n";
}

static const char *record_short(void)
{
    return record_divisions(SHORT);
}

static const char *record_full(void)
{
    return record_divisions(FULL);
}

/* The screen tells the outcome before the transfer, because a transfer can stop. */
static const char *record_depths(void)
{
    static const char *const messages[OUTCOMES] = {
        [ALL_READS] = "All reads are complete.\n",
        [TIME_IS_OVER] = "The time was over. The file is good, but it has fewer reads.\n",
        [GE_STOPPED] = "ERROR: the GE stopped. The file has only the reads before that.\n",
        [WIDTH_IS_WRONG] = "ERROR: the graphics memory did not get its old setting back.\n"
                           "RESTART THE CONSOLE: hold the power switch up until it goes off.\n",
    };
    sceGeSaveContext(&old_context);
    enum outcome outcome = measure_depths();
    sceGeRestoreContext(&old_context);
    pspDebugScreenPuts(messages[outcome]);
    return write_depths() ? "Complete.\n" : "ERROR: the file is not complete.\n";
}

static const char *make_file(const char *path, const char *(*measure)(void))
{
    file = sceIoOpen(path, PSP_O_WRONLY | PSP_O_CREAT | PSP_O_TRUNC, 0777);
    if (file < 0)
        return "ERROR: the program cannot make the file.\n";
    start_time = ge_time();
    const char *message = measure();
    return sceIoClose(file) < 0 ? "ERROR: the file is not complete.\n" : message;
}

static int is_on_computer(const char *program)
{
    const char *device = "host0:/";
    while (*device != 0)
        if (*program++ != *device++)
            return 0;
    return 1;
}

static int is_selected(SceSize size, const char *program, const char *name)
{
    static const char test[] = "\0" STICK_TEST;
    return IS_STICK_TEST ? has_argument(sizeof test, test, name) : has_argument(size, program, name);
}

static const char *run(SceSize size, const char *program)
{
    char path[MOST_PATH];
    const char *name = "short.bin";
    const char *(*measure)(void) = record_short;
    if (is_selected(size, program, "full")) {
        name = "full.bin";
        measure = record_full;
    } else if (is_selected(size, program, "depths")) {
        name = "depths.bin";
        measure = record_depths;
    }
    if (size == 0 || !(IS_STICK_TEST || is_on_computer(program))
        || !output_path(path, program, name))
        return "ERROR: start the program from host0.\n";
    return make_file(path, measure);
}

/* PSPLINK continues to operate, because only this thread ends. The test ends its program. */
static int record_and_end(SceSize size, void *arguments)
{
    void *picture;
    int width, format;
    int has_picture = sceDisplayGetFrameBuf(&picture, &width, &format, 0) >= 0 && picture != 0;
    pspDebugScreenInit();
    pspDebugScreenPuts("GE division recorder 1\n\nDo not remove the cable.\n\n");
    pspDebugScreenPuts(run(size, arguments));
    sceKernelDelayThread(3000000);
    if (IS_STICK_TEST)
        sceKernelExitGame();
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

/* The test in the emulator starts here. See README.md#test-in-the-emulator. */
int _start(SceSize size, void *arguments) __attribute__((alias("module_start")));
