/* The location of the file. The program writes only there. */
#ifndef OUTPUT_H
#define OUTPUT_H

#define MOST_PATH 256

/* Puts a file into the folder of the program. Returns 0 if the folder is not on the
 * Memory Stick or the computer, or if the path is too long. */
int output_path(char path[MOST_PATH], const char *program, const char *file);

#endif
