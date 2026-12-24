/* Draws the measurements and writes the file. It has no PSP functions. */
#ifndef RECORD_H
#define RECORD_H

enum size { SHORT, FULL };

/* Returns 0 if the GE or the file stops. */
int record(enum size size);

#endif
