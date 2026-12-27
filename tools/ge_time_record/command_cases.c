/* Group A: the list and its commands. */
#include "cases.h"
#include "list.h"

enum { COMMANDS_IN_CALL = 1024, CALLS_IN_CALL = 512, MATRICES_IN_CALL = 64 };

static void make_nothing(uint32_t first, uint32_t second)
{
    (void)first;
    (void)second;
    work_begin();
    work_end();
}

static void make_calls(uint32_t count, uint32_t unused)
{
    (void)unused;
    work_begin();
    work_calls(count);
    work_end();
}

void make_commands(uint32_t number, uint32_t count)
{
    work_begin();
    for (uint32_t i = 0; i < count; i++)
        command(number, 0);
    work_end();
}

/* Each command changes the state. */
static void make_changes(uint32_t first, uint32_t second)
{
    (void)first;
    (void)second;
    work_begin();
    for (uint32_t i = 0; i < COMMANDS_IN_CALL; i++)
        command(i % 2 ? BLENDING : ALPHA_COMPARISON, i / 2 % 2);
    work_end();
}

static void make_matrices(uint32_t select, uint32_t rows)
{
    work_begin();
    for (int i = 0; i < MATRICES_IN_CALL; i++)
        command_matrix(select, 0, rows);
    work_end();
}

const struct measured_case command_cases[] = {
    {"empty list", "list", 0, make_nothing, 0, 0, NO_WORK},
    {"no operation", "command", COMMANDS_IN_CALL, make_commands, NO_OPERATION, COMMANDS_IN_CALL, 0},
    {"change of state", "command", COMMANDS_IN_CALL, make_changes, 0, 0, 0},
    {"call", "call", CALLS_IN_CALL, make_calls, CALLS_IN_CALL, 0, 0},
    {"world matrix", "matrix", MATRICES_IN_CALL, make_matrices, WORLD_SELECT, 3, 0},
    {"projection matrix", "matrix", MATRICES_IN_CALL, make_matrices, PROJECTION_SELECT, 4, 0},
    {"stall address", "move", 1, make_nothing, 0, 0, STALLS},
    {.make = 0},
};
