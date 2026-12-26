/* The list of the modules. See docs/hardware/ipl-handover.md#sequence-of-the-files */
#ifndef CONFIG_H
#define CONFIG_H

#include <stdint.h>

enum { FILE_IS_FOR_KERNEL = 0, FILE_IS_FOR_USER = 1, FILE_IS_LAST = 3 };
enum config_line { CONFIG_FILE, CONFIG_END, CONFIG_UNKNOWN };

/* Gives the next name, and ends it with 0 in the text. Changes `text` to the place after it. */
enum config_line config_next(char **text, const char **name, uint32_t *kind);

#endif
