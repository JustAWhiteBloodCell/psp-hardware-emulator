/* Continues the kernel after a sleep. See docs/own-ipl.md#return-from-sleep */
#ifndef RESUME_H
#define RESUME_H

/* Does not return if the kernel continues. If not, it writes a line for the error. */
void resume_kernel(void);

#endif
