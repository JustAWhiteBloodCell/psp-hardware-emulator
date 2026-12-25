/* The checks of the pools. See pools.c */
#ifndef POOLS_H
#define POOLS_H

enum { USER_PARTITION = 2, POOL_CHECKS = 23 };

void examine_fixed_pool(void);
void examine_variable_pool(void);

#endif
