#include "boot.h"

#include "init.h"
#include "ipl.h"
#include "nand.h"
#include "stick.h"

uint32_t boot(void) {
    init_hardware();
    if (init_selects_memory_stick()) {
        stick_start();
        return ipl_run_from_stick();
    }
    nand_reset();
    return ipl_run_from_nand();
}
