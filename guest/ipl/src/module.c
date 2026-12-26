#include "module.h"

#include "bytes.h"
#include "kirk.h"
#include "tables.h"

#define MARK 0x5053507E
enum { SECOND_KEYS = 0x80, TAG = 0xD0, HASH = 0xD4, OTHER = 0xE8 };
enum { FIRST_KEYS = 0x110, DATA = 0x150, FRONT_SIZE = 0x80 };
enum { OTHER_SIZE = FIRST_KEYS - OTHER, FIRST_SIZE = DATA - FIRST_KEYS };
enum { BLOCK_SIZE = 0x90, HIDDEN_SIZE = 0x70, SECOND_SIZE = BLOCK_SIZE - FIRST_SIZE };
enum { BLOCK_DATA_SIZE = 0x70 };
/* The parts of a table. */
enum { TABLE_HASH_SIZE = 0x14, TABLE_BEFORE = 0x14, TABLE_AFTER = 0x20 };

/* A place in the main memory for the small commands of KIRK. */
#define WORK ((uint8_t *)0xA8400000)

static void read_block(const uint8_t *file, uint8_t *block)
{
	bytes_copy(block, file + FIRST_KEYS, FIRST_SIZE);
	bytes_copy(block + FIRST_SIZE, file + SECOND_KEYS, SECOND_SIZE);
}

static bool has_correct_hash(const uint8_t *file, const uint8_t *block, const struct table *table)
{
	uint8_t *data = WORK + KIRK_HASH_HEADER, *hash = WORK + 0x200;

	bytes_copy(data, table->data, TABLE_HASH_SIZE);
	data += TABLE_HASH_SIZE;
	bytes_copy(data, file + OTHER, OTHER_SIZE);
	data += OTHER_SIZE;
	bytes_copy(data, block, BLOCK_SIZE);
	data += BLOCK_SIZE;
	bytes_copy(data, file, FRONT_SIZE);
	data += FRONT_SIZE;
	return kirk_hash(hash, WORK, data - WORK - KIRK_HASH_HEADER)
	       && bytes_are_equal(hash, file + HASH, KIRK_HASH_SIZE);
}

static void mix(uint8_t *data, const uint8_t *with)
{
	for (int i = 0; i < HIDDEN_SIZE; i++)
		data[i] ^= with[i];
}

static bool show_keys(uint8_t *block, const struct table *table)
{
	uint8_t *data = WORK + KIRK_KEY_HEADER;

	bytes_copy(data, block, HIDDEN_SIZE);
	mix(data, table->data + TABLE_BEFORE);
	if (!kirk_decrypt_with_key(WORK, WORK, HIDDEN_SIZE, table->key))
		return false;
	bytes_copy(block, WORK, HIDDEN_SIZE);
	mix(block, table->data + TABLE_AFTER);
	return true;
}

/* KIRK needs the block, the first part of the file and the data in one piece. */
static uint8_t *join(uint8_t *file, const uint8_t *block)
{
	uint8_t *front = file + DATA - FRONT_SIZE;

	bytes_copy(WORK, file, FRONT_SIZE);
	bytes_copy(front, WORK, FRONT_SIZE);
	bytes_copy(front - BLOCK_SIZE, block, BLOCK_SIZE);
	return front - BLOCK_SIZE;
}

enum module_error module_decrypt(uint8_t *file, uint8_t *program, uint32_t *size)
{
	uint8_t block[BLOCK_SIZE];
	const struct table *table;

	if (bytes_32(file) != MARK)
		return MODULE_HAS_NO_HEADER;
	table = tables_find(bytes_32(file + TAG));
	if (!table)
		return MODULE_HAS_NO_TABLE;
	read_block(file, block);
	if (!has_correct_hash(file, block, table))
		return MODULE_HAS_WRONG_HASH;
	if (!show_keys(block, table))
		return MODULE_HAS_WRONG_KEY;
	*size = bytes_32(block + BLOCK_DATA_SIZE);
	return kirk_decrypt_block(program, join(file, block)) ? MODULE_OK : MODULE_HAS_WRONG_DATA;
}
