/* What the second module writes for the first one. */
#ifndef PART_H
#define PART_H

#include <psptypes.h>

enum { PART_WORD = 0x0DDC0FFE, PART_SUM = 7, PART_STOPPED = 0x570FFED };

struct answer {
	u32 argument;
	u32 direct_call;
	u32 table_call;
	u32 pointer;
	u32 same_address;
	u32 empty_data;
	u32 starts;
	u32 stop;
	u32 address;
};

/* The argument of the start and of the stop. */
struct request {
	struct answer *answer;
	u32 word;
};

#endif
