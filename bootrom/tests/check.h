#ifndef CHECK_H
#define CHECK_H

#include <stdint.h>

void check_equal(const char *what, uint32_t got, uint32_t want);

void test_init(void);
void test_nand(void);
void test_stick(void);
void test_kirk(void);
void test_ipl_parts(void);
void test_ipl_load(void);
void test_boot(void);

#endif
