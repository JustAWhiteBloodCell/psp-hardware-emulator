/* Makes a list for the GE. It has the settings, then calls of one part that does the work, and
 * then the end. More calls give more work with the same settings. */
#ifndef LIST_H
#define LIST_H

#include <stdint.h>
#include "commands.h"

#define SCREEN_WIDTH 480
#define SCREEN_HEIGHT 272
#define BUFFER_STRIDE 512
#define WORDS_IN_CALL 2
#define MOST_CALLS 2048

/* Starts with the usual settings: all switches are off, and the matrices change nothing. */
void list_begin(void);
void command(enum command_number number, uint32_t argument);
void command_float(enum command_number number, float value);
void command_vector(enum command_number number, float x, float y, float z);
/* A pair of commands: the address, and then its high bits with the stride. */
void command_address(enum command_number number, const void *address, uint32_t stride);
/* Commands that use the base: vertices, indexes and calls. */
void command_with_base(enum command_number number, const void *address);
/* A matrix that changes nothing. Bones and textures have 3 rows, and the projection has 4. */
void command_matrix(enum command_number select, uint32_t first, int rows);

/* The next commands go into the part that does the work. */
void work_begin(void);
void work_end(void);
/* Calls of a part that has only the return. They must be the only work. */
void work_calls(uint32_t count);
/* Adds the calls and the end. A new call of this function replaces them. */
void list_calls(uint32_t calls);
int list_is_correct(void);

const uint32_t *list_start(void);
const uint32_t *list_first_call(void);
const uint32_t *list_end(void);

#endif
