#include "output.h"

static int starts_with(const char *text, const char *start)
{
    while (*start != 0)
        if (*text++ != *start++)
            return 0;
    return 1;
}

/* The length of the text up to its last "/", with the "/". */
static int folder_length(const char *text)
{
    int length = 0;
    for (int i = 0; text[i] != 0; i++)
        if (text[i] == '/')
            length = i + 1;
    return length;
}

int output_path(char path[MOST_PATH], const char *program, const char *file)
{
    if (!starts_with(program, "ms0:/") && !starts_with(program, "host0:/"))
        return 0;
    int length = folder_length(program);
    if (length >= MOST_PATH)
        return 0;
    for (int i = 0; i < length; i++)
        path[i] = program[i];
    do {
        if (length == MOST_PATH)
            return 0;
        path[length++] = *file;
    } while (*file++ != 0);
    return 1;
}
