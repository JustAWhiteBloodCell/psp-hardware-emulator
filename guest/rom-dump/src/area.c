#include "area.h"

#include "../../ipl/src/bytes.h"
#include "dump.h"
#include "file.h"
#include "stick.h"

enum { SECTOR_SIZE = SECTOR_WORDS * 4, MAGIC_SIZE = 16, LAST = SECTOR_WORDS - 1 };
/* The numbers after the magic, and then the data. */
enum { POSITION = 4, RUN = 5, STATE = 6, ERROR = 7, DATA = 8 };
enum { SECTORS = 1 + AREA_PARTS };

static const char MAGIC[MAGIC_SIZE] = "PSP ROM DUMP 2";
static uint32_t sectors[SECTORS], run;

static uint32_t sum_of(const uint32_t *words)
{
	uint32_t sum = 0;

	for (int i = 0; i < LAST; i++)
		sum += words[i];
	return sum;
}

static bool is_ours(const uint32_t *words, uint32_t position)
{
	return bytes_are_equal(words, MAGIC, MAGIC_SIZE) && words[POSITION] == position
	       && words[LAST] == sum_of(words);
}

/* Each sector must be ours. Thus an error in the search of the file cannot damage other data. */
int area_open(void)
{
	uint32_t words[SECTOR_WORDS];
	int error = file_find(sectors, SECTORS);

	if (error)
		return error;
	for (uint32_t i = SECTORS; i--;) {
		if (!stick_read(sectors[i], words))
			return DUMP_NO_SECTOR;
		if (!is_ours(words, i))
			return DUMP_NO_FILE;
	}
	run = words[RUN];
	return DUMP_COMPLETE;
}

/* Completes the sector, writes it, and reads it again. */
static int write(uint32_t position, uint32_t *words)
{
	uint32_t written[SECTOR_WORDS];

	bytes_copy(words, MAGIC, MAGIC_SIZE);
	words[POSITION] = position;
	words[RUN] = run;
	words[LAST] = sum_of(words);
	if (!stick_write(sectors[position], words) || !stick_read(sectors[position], written))
		return DUMP_NO_SECTOR;
	return bytes_are_equal(words, written, SECTOR_SIZE) ? DUMP_COMPLETE : DUMP_WRONG_DATA;
}

int area_start(uint32_t error)
{
	run++;
	return area_report(AREA_INCOMPLETE, error);
}

int area_write_part(uint32_t part, const uint32_t *data)
{
	uint32_t words[SECTOR_WORDS] = {0};

	bytes_copy(words + DATA, data, PART_WORDS * 4);
	return write(1 + part, words);
}

int area_report(enum area_state state, uint32_t error)
{
	uint32_t words[SECTOR_WORDS] = {0};

	words[STATE] = state;
	words[ERROR] = error;
	return write(0, words);
}
