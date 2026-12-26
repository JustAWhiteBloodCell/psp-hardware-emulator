/* Changes the addresses in a module. See docs/formats/psp-module.md#relocations */
#ifndef RELOCATE_H
#define RELOCATE_H

#include "elf.h"
#include "program.h"

#include <stdbool.h>

bool relocate(const struct elf_relocation *list, uint32_t count, const struct program *program);

#endif
