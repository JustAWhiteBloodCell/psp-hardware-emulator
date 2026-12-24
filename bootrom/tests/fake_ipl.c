#include "fake_ipl.h"

struct fake_page *fake_add_table(void) {
    struct fake_page *table = fake_add_page(128);
    for (int i = 0; i < 128; i++) table->words[i] = 0x00080008;
    return table;
}

struct fake_page *fake_add_block(uint32_t first_page, struct fake_block block) {
    uint32_t start[5] = {block.load, block.size, block.entry, block.previous, block.first_word};
    struct fake_page *first = 0;
    for (uint32_t p = 0; p < 8; p++) {
        struct fake_page *page = fake_add_page(first_page + p);
        if (p == 0) first = page;
        for (int i = 0; i < 128; i++) page->words[i] = (p == 0 && i < 5 ? start[i] : p) ^ FAKE_CIPHER;
    }
    return first;
}
