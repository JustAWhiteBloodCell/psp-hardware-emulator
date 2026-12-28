/* The commands with a known function, for the two models. The numbers are in
 * docs/hardware/graphics-engine.md#commands. */
#ifndef TEST_COMMANDS_H
#define TEST_COMMANDS_H

#include <stdint.h>

static int is_known_command(uint32_t command)
{
    static const uint8_t unknown[] = {0x03, 0x0D, 0x11, 0x29, 0x34, 0x35, 0x39, 0x4E,
                                      0x4F, 0x52, 0x59, 0x5A, 0xB6, 0xB7, 0xD1, 0xED, 0xEF};
    for (uint32_t i = 0; i < sizeof unknown; i++)
        if (command == unknown[i])
            return 0;
    return command < 0xFA;
}

#endif
