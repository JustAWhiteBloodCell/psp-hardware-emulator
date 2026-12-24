#include "boot.h"

#include "errors.h"
#include "init.h"
#include "ipl.h"
#include "nand.h"

uint32_t boot(void) {
    init_hardware();
    if (init_selects_memory_stick()) return ERROR_MEMORY_STICK;
    nand_reset();
    return ipl_run();
}
