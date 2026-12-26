#include "blocks.h"

#include "bytes.h"
#include "nand.h"

enum { FIRST_BLOCK = 64, SEGMENTS = 4, PHYSICAL = 496, LOGICAL = 480, PAGES = 32 };
/* No block of the file system is at 0, because the IPL area is there. */
enum { ABSENT = 0, GOOD = 0xFF, HAS_NEWER_COPY_BIT = 1 << 4, IS_VALID_BIT = 1 << 7 };

static uint16_t places[SEGMENTS * LOGICAL];
static struct nand_page page;

/* See docs/hardware/nand.md#ecc */
static uint32_t spare_ecc(uint32_t low, uint32_t high)
{
	uint32_t ecc = 0;

	for (uint32_t bit = 0; bit < 64; bit++)
		if ((bit < 32 ? low >> bit : high >> (bit - 32)) & 1)
			ecc ^= bit << 6 | (bit ^ 63);
	return ecc;
}

struct spare {
	uint32_t status, logical, state;
};

static bool read_spare(uint32_t block, struct spare *spare)
{
	if (!nand_read(block * PAGES, &page))
		return false;
	if ((page.spare[2] & 0xFFF) != spare_ecc(page.spare[0], page.spare[1]))
		return false;
	spare->status = page.spare[0] >> 8 & 255;
	spare->logical = (page.spare[0] >> 16 & 255) << 8 | page.spare[0] >> 24;
	spare->state = page.spare[2] >> 16;
	return true;
}

/* The logical numbers of a segment are only in the physical blocks of this segment. */
static bool add(uint32_t block, uint32_t segment)
{
	struct spare spare;
	bool is_new;

	if (!read_spare(block, &spare) || spare.status != GOOD || !(spare.state & IS_VALID_BIT))
		return false;
	if (spare.logical / LOGICAL != segment)
		return false;
	is_new = places[spare.logical] == ABSENT;
	if (is_new || spare.state & HAS_NEWER_COPY_BIT)
		places[spare.logical] = block;
	return is_new;
}

int blocks_find(void)
{
	int found = 0;

	for (uint32_t number = 0; number < SEGMENTS * LOGICAL; number++)
		places[number] = ABSENT;
	for (uint32_t number = 0; number < SEGMENTS * PHYSICAL; number++)
		found += add(FIRST_BLOCK + number, number / PHYSICAL);
	return found;
}

bool blocks_read_sector(uint32_t sector, void *data)
{
	uint32_t block = sector / PAGES;

	if (block >= SEGMENTS * LOGICAL || places[block] == ABSENT)
		return false;
	if (!nand_read(places[block] * PAGES + sector % PAGES, &page))
		return false;
	bytes_copy(data, page.data, SECTOR_SIZE);
	return true;
}
