NAME := MODULE
TITLE := Suite: module
DATA := build/data/PART.PRX
HEADERS := part.h

include ../suite.mk

# The addresses of this module are not fixed, so the loader must correct them.
PART_FLAGS := -Wl,-q -T$(SDK)/lib/linkfile.prx -Lbuild

build/data/PART.PRX: part.c part.exp part.h Makefile | $(BUILD)
	mkdir -p build/data
	$(BIN)/psp-build-exports -b part.exp > build/exports.c
	$(BIN)/psp-gcc $(CFLAGS) $(LDFLAGS) $(PART_FLAGS) -o build/part.elf part.c build/exports.c $(GUEST)/tables.S
	$(BIN)/psp-prxgen build/part.elf $@
