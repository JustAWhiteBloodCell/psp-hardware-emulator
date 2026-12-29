/* The dump of the boot ROM. See docs/rom-dump.md */
#ifndef DUMP_H
#define DUMP_H

/* The number is also the number of the flashes. */
enum dump_result {
	DUMP_COMPLETE = 0, DUMP_ROM_CHANGES = 1, DUMP_NO_STICK = 2, DUMP_NO_FILE = 3,
	DUMP_NO_SECTOR = 4, DUMP_WRONG_DATA = 5, DUMP_NO_ROM = 6,
};

/* Reads the boot ROM two times into the graphics memory. */
void dump_read(void);
/* Finds the file and starts a new run in it. The report has DUMP_NO_ROM until dump_finish. */
enum dump_result dump_open(void);
/* Examines if the data is from the boot ROM. A console possibly stops here if it is not. */
enum dump_result dump_examine(void);
/* Writes the copies, or only the number of the error. Gives the result of the complete run. */
enum dump_result dump_finish(enum dump_result examined);

#endif
