#include "names.h"

#include "bytes.h"

enum { ATTRIBUTES = 11, PART_ATTRIBUTES = 0x0F, CHECKSUM = 13, LAST_PART = 0x40 };
enum { CHARACTERS_IN_PART = 13, MOST_PARTS = LONGEST_NAME / CHARACTERS_IN_PART };
enum { SHORT_SIZE = 11, SHORT_BASE = 8 };

bool names_is_part(const uint8_t *entry)
{
	return entry[ATTRIBUTES] == PART_ATTRIBUTES;
}

/* A character that is not ASCII is never equal to a wanted name. */
static char read_character(const uint8_t *entry, int number)
{
	static const uint8_t places[CHARACTERS_IN_PART] = {
		1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30,
	};
	uint32_t code = bytes_16(entry + places[number]);

	return code < 0x80 ? code : 1;
}

void names_add_part(struct long_name *name, const uint8_t *entry)
{
	uint32_t number = entry[0] & (LAST_PART - 1);
	bool is_last = entry[0] & LAST_PART;
	char *text;

	name->is_used = number > 0 && number <= MOST_PARTS
	                && (is_last || (name->is_used && number + 1 == name->number));
	if (!name->is_used)
		return;
	name->number = number;
	name->checksum = entry[CHECKSUM];
	text = name->text + (number - 1) * CHARACTERS_IN_PART;
	if (is_last)
		text[CHARACTERS_IN_PART] = 0;
	for (int i = 0; i < CHARACTERS_IN_PART; i++)
		text[i] = read_character(entry, i);
}

static uint8_t short_checksum(const uint8_t *entry)
{
	uint8_t sum = 0;

	for (int i = 0; i < SHORT_SIZE; i++)
		sum = (sum >> 1 | sum << 7) + entry[i];
	return sum;
}

static char to_upper(char letter)
{
	return letter >= 'a' && letter <= 'z' ? letter - 'a' + 'A' : letter;
}

static bool is_short_name(const uint8_t *entry, const char *wanted, uint32_t size)
{
	char name[SHORT_SIZE];
	uint32_t at = 0;

	for (int i = 0; i < SHORT_SIZE; i++)
		name[i] = ' ';
	for (uint32_t i = 0; i < size; i++) {
		if (wanted[i] == '.' && at <= SHORT_BASE)
			at = SHORT_BASE;
		else if (at < SHORT_SIZE)
			name[at++] = to_upper(wanted[i]);
		else
			return false;
	}
	return bytes_are_equal(name, entry, SHORT_SIZE);
}

bool names_is_equal(const struct long_name *name, const uint8_t *entry, const char *wanted,
                    uint32_t size)
{
	if (name->is_used && name->number == 1 && name->checksum == short_checksum(entry)
	    && size < LONGEST_NAME && bytes_are_equal(name->text, wanted, size) && !name->text[size])
		return true;
	return is_short_name(entry, wanted, size);
}
