/* The start of the kernel. See docs/hardware/ipl-handover.md */
#ifndef KERNEL_H
#define KERNEL_H

#include "files.h"

/* See docs/hardware/ipl-handover.md#state-of-the-hardware */
void kernel_set_hardware(void);
/* Does not return if the kernel starts. If not, it writes a line for the error. */
void kernel_start(struct file_list *list);

#endif
