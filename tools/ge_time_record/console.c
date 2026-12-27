/* The functions of ge.h on the console. */
#include <pspdisplay.h>
#include <pspge.h>
#include <pspkernel.h>
#include <psppower.h>
#include "console.h"
#include "ge.h"

#define UNCACHED 0x40000000
#define LIST_TIME 2000000 /* microseconds for one list */
#define RUN_TIME 90000000 /* microseconds for a part */
#define CLOCK_TIME 20000000 /* the same for a part that changes the clock */
#define CANCEL_ALL 1

static SceUID finished;
static int callback;
static uint32_t start_time, most_time;
static volatile uint32_t finish_time;
static volatile int must_stop;
static PspGeContext old_context;
static struct picture own_picture;

/* A new address starts at the next picture, so the function waits for it. */
void read_picture(struct picture *picture)
{
    sceDisplayWaitVblankStart();
    sceDisplayGetFrameBuf(&picture->address, &picture->width, &picture->format, 0);
}

void stop_measurement(void)
{
    must_stop = 1;
}

uint8_t *graphics_memory(void)
{
    return (uint8_t *)((uint32_t)sceGeEdramGetAddr() | UNCACHED);
}

uint32_t ge_address(const void *data)
{
    return (uint32_t)data & 0x0FFFFFFF;
}

int show_picture(int is_on)
{
    struct picture none = {0, 0, 0};
    const struct picture *new = is_on ? &own_picture : &none;
    int result = sceDisplaySetFrameBuf(new->address, new->width, new->format, 1);
    sceDisplayWaitVblankStart();
    return result >= 0;
}

int set_clock(uint32_t cpu, uint32_t bus)
{
    int pll = cpu > 222 || bus > 111 ? 333 : 222;
    return scePowerSetClockFrequency(pll, cpu, bus) >= 0;
}

/* The firmware drops the fraction, so 166 MHz can become 165. The functions for a float are not
 * better: on 1.50 in our emulator, the one for the CPU always gave 222. */
static uint32_t correct_clock(uint32_t value)
{
    static const uint32_t usual[] = {111, 166, 222, 333};
    for (int i = 0; i < 4; i++)
        if (value + 1 == usual[i])
            return usual[i];
    return value;
}

void read_clock(uint32_t *cpu, uint32_t *bus)
{
    *cpu = correct_clock(scePowerGetCpuClockFrequencyInt());
    *bus = correct_clock(scePowerGetBusClockFrequencyInt());
}

static uint32_t time_since(uint32_t time)
{
    return sceKernelGetSystemTimeLow() - time;
}

/* The firmware calls it in the interrupt, so the time has no delay of a thread. */
static void note_finish(int number, void *argument)
{
    (void)number;
    (void)argument;
    finish_time = sceKernelGetSystemTimeLow();
    sceKernelSignalSema(finished, 1);
}

static int wait_until_done(int list)
{
    uint32_t start = sceKernelGetSystemTimeLow();
    while (time_since(start) < LIST_TIME) {
        int state = sceGeListSync(list, 1);
        if (state == PSP_GE_LIST_DONE)
            return 1;
        if (state < 0)
            return 0;
    }
    return 0;
}

static int wait_for_list(int list, uint32_t start, struct list_time *time)
{
    SceUInt limit = LIST_TIME;
    if (sceKernelWaitSema(finished, 1, &limit) < 0 || !wait_until_done(list))
        return 0;
    time->done = time_since(start);
    time->finish = finish_time - start;
    return 1;
}

static void cancel_lists(void)
{
    PspGeBreakParam unused;
    sceGeBreak(CANCEL_ALL, &unused);
}

int ge_run(const uint32_t *list, const uint32_t *end, const uint32_t *stall, uint32_t step,
           struct list_time *time)
{
    if (must_stop || time_since(start_time) > most_time)
        return 0;
    sceKernelDcacheWritebackAll();
    uint32_t start = sceKernelGetSystemTimeLow();
    int number = sceGeListEnQueue(list, (void *)stall, callback, 0);
    if (number < 0)
        return 0;
    for (; stall != 0 && stall + step < end; stall += step)
        sceGeListUpdateStallAddr(number, (void *)stall);
    if (stall != 0)
        sceGeListUpdateStallAddr(number, 0);
    if (wait_for_list(number, start, time))
        return 1;
    cancel_lists();
    return 0;
}

static int start_callback(void)
{
    PspGeCallbackData functions = {0, 0, note_finish, 0};
    finished = sceKernelCreateSema("finished", 0, 0, 1, 0);
    callback = sceGeSetCallback(&functions);
    return finished >= 0 && callback >= 0;
}

static void end_callback(void)
{
    if (callback >= 0)
        sceGeUnsetCallback(callback);
    if (finished >= 0)
        sceKernelDeleteSema(finished);
}

/* The clock has its old values after each end, also after an error or a stop. */
int measure_on_console(const struct part *part)
{
    uint32_t cpu, bus;
    read_clock(&cpu, &bus);
    read_picture(&own_picture);
    sceGeSaveContext(&old_context);
    most_time = part->changes_clock ? CLOCK_TIME : RUN_TIME;
    start_time = sceKernelGetSystemTimeLow();
    int is_complete = start_callback()
        && measure_part(part, sceKernelDevkitVersion(), sceGeEdramGetSize());
    end_callback();
    if (part->changes_clock && !set_clock(cpu, bus))
        is_complete = 0;
    sceGeRestoreContext(&old_context);
    return is_complete;
}
