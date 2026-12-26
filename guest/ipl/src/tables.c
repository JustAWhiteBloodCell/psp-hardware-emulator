#include "tables.h"

#define TABLES ((const struct tables *)0x84070000)
#define MARK 0x4C424154
enum { MOST_TABLES = 16 };

struct tables {
	uint32_t mark, count;
	struct table list[];
};

const struct table *tables_find(uint32_t tag)
{
	if (TABLES->mark != MARK || TABLES->count > MOST_TABLES)
		return 0;
	for (uint32_t i = 0; i < TABLES->count; i++)
		if (TABLES->list[i].tag == tag)
			return &TABLES->list[i];
	return 0;
}
