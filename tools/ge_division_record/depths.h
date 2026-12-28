/* Measures where the GE stores depths, and what the four ranges of the graphics memory show. It has
 * no PSP functions. */
#ifndef DEPTHS_H
#define DEPTHS_H

/* Returns 0 if the GE or the file stops, or if there is not sufficient time. */
int record_depths(void);

#endif
