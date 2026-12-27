/* Measures how long the GE needs for its lists. README.md tells the owner what it does. */
#include <pspdebug.h>
#include <pspdisplay.h>
#include <pspiofilemgr.h>
#include <pspkernel.h>
#include <psppower.h>
#include "console.h"
#include "ge.h"
#include "output.h"
#include "stream.h"

PSP_MODULE_INFO("GE time recorder", PSP_MODULE_USER, 1, 0);

#define MESSAGE_TIME 3000000 /* microseconds */

static SceUID file;

/* libpspdebug needs it. */
unsigned int strlen(const char *text)
{
    unsigned int length = 0;
    while (text[length] != 0)
        length++;
    return length;
}

/* The compiler makes calls of it, and the program has no C library. */
void *memset(void *target, int value, unsigned int size)
{
    volatile uint8_t *bytes = target;
    while (size-- > 0)
        *bytes++ = value;
    return target;
}

int write_file(const void *data, uint32_t size)
{
    /* The console then does not go into the sleep mode. */
    scePowerTick(PSP_POWER_TICK_ALL);
    return sceIoWrite(file, data, size) == (int)size;
}

void show_case(const char *name)
{
    pspDebugScreenSetXY(0, 6);
    pspDebugScreenPuts(name);
    pspDebugScreenPuts("                        ");
}

static void show_number(uint32_t number)
{
    char text[] = {'0' + number / 100 % 10, '0' + number / 10 % 10, '0' + number % 10, 0};
    pspDebugScreenPuts(text);
}

/* The owner can see that the old clock is back. */
static void show_clock(void)
{
    uint32_t cpu, bus;
    read_clock(&cpu, &bus);
    pspDebugScreenSetXY(0, 10);
    pspDebugScreenPuts("Clock now: ");
    show_number(cpu);
    pspDebugScreenPuts("/");
    show_number(bus);
    pspDebugScreenPuts(" MHz");
}

static const char *make_file(const char *program, const struct part *part)
{
    char path[MOST_PATH], name[16];
    int length = strlen(part->name);
    for (int i = 0; i <= length + 4; i++)
        name[i] = i < length ? part->name[i] : ".bin"[i - length];
    if (!output_path(path, program, name))
        return "ERROR: the program is not on the Memory Stick or on host0.\n";
    file = sceIoOpen(path, PSP_O_WRONLY | PSP_O_CREAT | PSP_O_TRUNC, 0777);
    if (file < 0)
        return "ERROR: the program cannot make the file.\n";
    pspDebugScreenPuts(path);
    int is_complete = measure_on_console(part);
    if (part->changes_clock)
        show_clock();
    if (sceIoClose(file) < 0 || !is_complete)
        return "ERROR: the file is not complete.\n";
    return "Complete.\n";
}

/* The arguments are the path of the program and then the name of a part. */
static const char *run(SceSize size, const char *program)
{
    uint32_t second = size > 0 ? strlen(program) + 1 : 0;
    const struct part *part = find_part(second < size ? program + second : USUAL_PART);
    if (size == 0 || part == 0)
        return "ERROR: use short, vertices, pixels, textures or clock.\n";
    return make_file(program, part);
}

static int is_on_computer(const char *program)
{
    return program[0] == 'h';
}

/* HOME stops the measurement. The clock then gets its old values before the program ends. */
static int note_home(int unused, int also_unused, void *argument)
{
    (void)unused;
    (void)also_unused;
    (void)argument;
    stop_measurement();
    return 0;
}

static int wait_for_home(SceSize size, void *arguments)
{
    (void)size;
    (void)arguments;
    int home = sceKernelCreateCallback("home", note_home, 0);
    sceKernelRegisterExitCallback(home);
    sceKernelSleepThreadCB();
    return 0;
}

static void start_home_thread(void)
{
    SceUID thread
        = sceKernelCreateThread("home", wait_for_home, 17, 0x1000, PSP_THREAD_ATTR_USER, 0);
    if (thread >= 0)
        sceKernelStartThread(thread, 0, 0);
}

/* With PSPLINK only this thread ends, and PSPLINK continues to operate. It has its own function for
 * HOME, so the program must not replace it. */
static int record_and_end(SceSize size, void *arguments)
{
    const char *program = size > 0 ? arguments : "";
    int is_from_stick = !is_on_computer(program);
    struct picture old;
    read_picture(&old);
    if (is_from_stick)
        start_home_thread();
    pspDebugScreenInit();
    pspDebugScreenPuts("GE time recorder 1\n\nDo not remove the Memory Stick or the cable.\n\n");
    const char *message = run(size, program);
    pspDebugScreenSetXY(0, 8);
    pspDebugScreenPuts(message);
    sceKernelDelayThread(MESSAGE_TIME);
    if (is_from_stick)
        sceKernelExitGame();
    else if (old.address != 0)
        sceDisplaySetFrameBuf(old.address, old.width, old.format, 1);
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
