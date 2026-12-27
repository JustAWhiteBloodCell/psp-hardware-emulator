/* The measurement on the console: its display, its clock and its GE. */
#ifndef CONSOLE_H
#define CONSOLE_H

#include "measure.h"

struct picture {
    void *address;
    int width, format;
};

/* The picture that the LCD shows. */
void read_picture(struct picture *picture);
/* Measures a part and gives the old settings back. Returns 0 if the part is not complete. */
int measure_on_console(const struct part *part);
/* The present list is then the last one. A different thread can call it. */
void stop_measurement(void);

#endif
