/* The places of the registers in a state. See README.md#state. runner.S also uses this file. */
#ifndef STATE_H
#define STATE_H

#define GENERAL 0
#define HI 4
#define LO 5
#define LINK 6
#define FLOATS 7
#define FPU_STATUS 11
#define MEMORY 12
#define VECTORS 20
#define CONTROLS 148

#define SCALAR 0
#define VECTOR 1
#define SCALAR_WORDS VECTORS
#define VECTOR_WORDS 160

#define CODE_WORDS 8
#define MEMORY_WORDS 8

#endif
