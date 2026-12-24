#include "boot.h"
#include "errors.h"
#include "hw.h"

_Noreturn void second_stage(void);

void second_stage(void) {
    hw_write(ERROR_CODE_ADDRESS, boot());
    hw_sync();
    for (;;) {}
}
