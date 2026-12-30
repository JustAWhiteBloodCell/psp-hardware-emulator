#include <stdio.h>

#include "check.h"

static unsigned failures;

void check_equal(const char *what, uint32_t got, uint32_t want) {
    if (got == want) {
        printf("ok   %s\n", what);
        return;
    }
    printf("FAIL %s: got 0x%08X, wanted 0x%08X\n", what, got, want);
    failures++;
}

int main(void) {
    test_init();
    test_nand();
    test_stick();
    test_kirk();
    test_ipl_parts();
    test_ipl_load();
    test_boot();
    printf("bootrom host tests: %u failures\n", failures);
    return failures != 0;
}
