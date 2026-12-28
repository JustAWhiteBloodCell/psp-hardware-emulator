/* Measures where the GE stores depths, and what the four ranges of the graphics memory show. It has
 * no PSP functions. */
#ifndef DEPTHS_H
#define DEPTHS_H

/* The file has the number too. depths.py has the same sequence. */
enum outcome {
    ALL_READS,
    TIME_IS_OVER, /* The reads of the file are correct, but some are absent. */
    GE_STOPPED,   /* The GE did not complete a list, or it refused a width. */
    WIDTH_IS_WRONG, /* The console did not get its old width back. */
    OUTCOMES,
};

/* Measures everything, and then gives the old width back to the console. */
enum outcome measure_depths(void);
/* Writes the results to the file. Returns 0 if the file is not complete. */
int write_depths(void);

#endif
