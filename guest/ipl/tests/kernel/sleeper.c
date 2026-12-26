/* An invented kernel that sleeps immediately, and shows how the IPL continues it.
 * With IS_WRONG, the scratchpad of syscon does not have the correct address. */
#include "kernel.h"

#include "../../src/bytes.h"
#include "../../src/cache.h"
#include "../../src/hw.h"
#include "../../src/registers.h"
#include "../../src/sha1.h"
#include "../../src/syscon.h"

MODULE("invented_sleeper");

/* The IPL must not change these words. A cold start writes to each 64 KB. */
#define MARKS 0xA9000000
#define HIDDEN 0x89123458
enum { MARKS_SIZE = 16 << 20, MARK_STEP = 64 << 10, NO_CACHE = 0x20000000, VALUES = 21 };
enum { SET_PLL = 0x14 / 4, OLD_PLL_INDEX = 3, SWITCH_OR_ALARM = 0x08, CALL = 3u << 26 };

static int marks_are_correct(void)
{
	for (word at = MARKS; at < MARKS + MARKS_SIZE; at += MARK_STEP)
		if (*(volatile word *)at != (at ^ 0x5A5A5A5A))
			return 0;
	return 1;
}

__attribute__((noreturn, noinline)) static void continue_after_sleep(const word *values)
{
	write_word("kernel: awake, return ", (word)__builtin_return_address(0));
	write_text(marks_are_correct() ? ", memory ok\n" : ", memory ERROR\n");
	write_text("values:");
	for (int i = 0; i < VALUES; i++)
		write_word(" ", values[i]);
	write_text("\n");
	((void (*)(word))values[SET_PLL])(OLD_PLL_INDEX);
	write_text("kernel: end\n");
	for (;;) {
	}
}

/* The same calculation as power.prx. See docs/hardware/wake-up-1.50.md#before-the-sleep */
static word hide(word address)
{
	const byte selection = SYSCON_SEED;
	byte seed[8];
	uint32_t words[SHA1_WORDS];

	syscon_ask(SYSCON_READ_SCRATCHPAD, &selection, 1, seed, sizeof seed);
	sha1_short(words, seed, sizeof seed);
	words[0] ^= hw_read(FUSE_ID_LOW);
	words[1] ^= hw_read(FUSE_ID_HIGH);
	sha1_short(words, words, sizeof words);
	for (int i = 0; i < SHA1_WORDS; i++)
		address ^= words[i];
	return address;
}

int module_start(void)
{
	volatile word *entry = (word *)(HIDDEN | NO_CACHE);
	const word hidden = hide(HIDDEN) ^ IS_WRONG;
	byte argument[5] = {SYSCON_HIDDEN_ADDRESS};
	const byte condition = SWITCH_OR_ALARM;

	for (word at = MARKS; at < MARKS + MARKS_SIZE; at += MARK_STEP)
		*(volatile word *)at = at ^ 0x5A5A5A5A;
	entry[0] = CALL | ((word)continue_after_sleep >> 2 & 0x03FFFFFF);
	entry[1] = 0;
	bytes_copy(argument + 1, &hidden, sizeof hidden);
	syscon_ask(SYSCON_WRITE_SCRATCHPAD, argument, sizeof argument, 0, 0);
	write_text("kernel: sleep\n");
	cache_empty();
	syscon_ask(SYSCON_SLEEP, &condition, 1, 0, 0);
	for (;;) {
	}
}
