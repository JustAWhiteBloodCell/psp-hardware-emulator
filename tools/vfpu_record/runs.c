#include "runs.h"

static int is_equal(const char *text, const char *other)
{
    while (*text != 0 && *text == *other) {
        text++;
        other++;
    }
    return *text == *other;
}

static int is_on_computer(const char *program)
{
    const char *device = "host0:";
    while (*device != 0)
        if (*program++ != *device++)
            return 0;
    return 1;
}

/* The start of the second argument. It is "size" or more if there is none. */
static unsigned int second_argument(unsigned int size, const char *arguments)
{
    unsigned int second = 0;
    while (second < size && arguments[second] != 0)
        second++;
    return second + 1;
}

int has_argument(unsigned int size, const char *arguments, const char *text)
{
    unsigned int second = second_argument(size, arguments);
    return second < size && is_equal(arguments + second, text);
}

enum runs selected_runs(unsigned int size, const char *arguments)
{
    if (second_argument(size, arguments) < size)
        return has_argument(size, arguments, "full") ? ONLY_FULL : ONLY_SHORT;
    return size > 0 && is_on_computer(arguments) ? ONLY_SHORT : ASK;
}
