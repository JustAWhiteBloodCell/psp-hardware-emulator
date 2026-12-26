#include "sha1.h"

#include "bytes.h"

enum { BLOCK_BYTES = 64, ROUNDS = 80, END_MARK = 0x80 };

static uint32_t rotate(uint32_t value, int count)
{
	return value << count | value >> (32 - count);
}

/* The function and the constant for each group of 20 rounds. See FIPS 180-4. */
static uint32_t mix(int round, uint32_t b, uint32_t c, uint32_t d)
{
	switch (round / 20) {
	case 0:
		return ((b & c) | (~b & d)) + 0x5A827999;
	case 1:
		return (b ^ c ^ d) + 0x6ED9EBA1;
	case 2:
		return ((b & c) | (b & d) | (c & d)) + 0x8F1BBCDC;
	default:
		return (b ^ c ^ d) + 0xCA62C1D6;
	}
}

void sha1_short(uint32_t words[SHA1_WORDS], const void *data, uint32_t size)
{
	uint32_t state[SHA1_WORDS] = {0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0};
	uint32_t a = state[0], b = state[1], c = state[2], d = state[3], e = state[4];
	uint8_t block[BLOCK_BYTES] = {0};
	uint32_t schedule[ROUNDS];

	bytes_copy(block, data, size);
	block[size] = END_MARK;
	block[BLOCK_BYTES - 2] = size * 8 >> 8;
	block[BLOCK_BYTES - 1] = size * 8;
	for (int i = 0; i < ROUNDS; i++) {
		schedule[i] = i < 16 ? __builtin_bswap32(bytes_32(block + i * 4))
		                     : rotate(schedule[i - 3] ^ schedule[i - 8] ^ schedule[i - 14]
		                              ^ schedule[i - 16], 1);
		uint32_t next = rotate(a, 5) + mix(i, b, c, d) + e + schedule[i];

		e = d;
		d = c;
		c = rotate(b, 30);
		b = a;
		a = next;
	}
	const uint32_t changes[SHA1_WORDS] = {a, b, c, d, e};

	for (int i = 0; i < SHA1_WORDS; i++)
		words[i] = __builtin_bswap32(state[i] + changes[i]);
}
