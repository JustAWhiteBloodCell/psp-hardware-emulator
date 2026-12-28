/* Selects the runs from the arguments of the program. */
#ifndef RUNS_H
#define RUNS_H

/* ASK does the short run, and then a button selects what to do. The other two end without a
 * button, because nobody can push it from the computer. */
enum runs { ASK, ONLY_SHORT, ONLY_FULL };

/* The arguments are texts, one after the other. The first one is the path of the program.
 * This returns 1 if the second one is this text. */
int has_argument(unsigned int size, const char *arguments, const char *text);
enum runs selected_runs(unsigned int size, const char *arguments);

#endif
