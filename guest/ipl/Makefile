PSP_PREFIX ?= $(HOME)/pspdev/bin/psp-
BUILD := build
LOAD := 0x84000000
SOURCES := src/start.S $(wildcard src/*.c)
OBJECTS := $(patsubst src/%,$(BUILD)/%.o,$(SOURCES))
HEADERS := $(wildcard src/*.h)
FLAGS := -std=c11 -Wall -Wextra -Werror -Os -G0 -ffreestanding -fno-pic -mno-abicalls \
	-fno-asynchronous-unwind-tables

HOST_FLAGS := -std=c11 -Wall -Wextra -Werror -g -fno-builtin -fsanitize=address,undefined \
	-fno-sanitize-recover=all
WAKE := src/wake.c src/sha1.c src/bytes.c
FLASH := src/blocks.c src/bytes.c src/volume.c src/names.c src/file.c

# The invented kernel of the tests. psp-prxgen makes the form of the modules of the firmware.
LIBRARIES := $(shell $(PSP_PREFIX)config --pspsdk-path 2>/dev/null)/lib
KERNEL_FLAGS := -std=c11 -Wall -Wextra -Werror -Os -G0 -ffreestanding -nostdlib -Wl,-q \
	-Wl,-T,$(LIBRARIES)/linkfile.prx -Wl,-zmax-page-size=128 -Wl,--build-id=none
KERNEL := $(BUILD)/sysmem.prx $(BUILD)/loadcore.prx $(BUILD)/sleeper.prx $(BUILD)/sleeper_wrong.prx
# The parts of the IPL that the invented kernel with the sleep also uses.
SLEEP := src/syscon.c src/sha1.c src/bytes.c src/library.c src/cache.c src/hw.c

.PHONY: all host clean
all: $(BUILD)/ipl.blocks $(KERNEL)
host: $(BUILD)/host_read $(BUILD)/host_memory $(BUILD)/host_syscon $(BUILD)/host_power \
	$(BUILD)/host_wake $(BUILD)/host_pll

$(BUILD)/host_read: tests/host_read.c $(FLASH) $(HEADERS) Makefile | $(BUILD)
	$(CC) $(HOST_FLAGS) -o $@ $< $(FLASH)

$(BUILD)/host_memory: tests/host_memory.c src/memory.c $(HEADERS) Makefile | $(BUILD)
	$(CC) $(HOST_FLAGS) -o $@ $< src/memory.c

$(BUILD)/host_syscon: tests/host_syscon.c src/syscon.c src/bytes.c $(HEADERS) Makefile | $(BUILD)
	$(CC) $(HOST_FLAGS) -o $@ $< src/syscon.c src/bytes.c

$(BUILD)/host_power: tests/host_power.c src/power.c $(HEADERS) Makefile | $(BUILD)
	$(CC) $(HOST_FLAGS) -o $@ $< src/power.c

$(BUILD)/host_pll: tests/host_pll.c src/pll.c $(HEADERS) Makefile | $(BUILD)
	$(CC) $(HOST_FLAGS) -o $@ $< src/pll.c

$(BUILD)/host_wake: tests/host_wake.c $(WAKE) $(HEADERS) Makefile | $(BUILD)
	$(CC) $(HOST_FLAGS) -o $@ $< $(WAKE)

$(BUILD)/ipl.blocks: $(BUILD)/ipl.bin ../../tools/ipl_blocks.py
	python3 -I ../../tools/ipl_blocks.py $< $(LOAD) $@ $(BUILD)/keys.txt

$(BUILD)/ipl.bin: $(BUILD)/ipl.elf
	$(PSP_PREFIX)objcopy -O binary $< $@

$(BUILD)/ipl.elf: $(OBJECTS) ipl.ld
	$(PSP_PREFIX)gcc -nostdlib -Wl,--build-id=none -T ipl.ld -o $@ $(OBJECTS)

$(BUILD)/%.prx: tests/kernel/%.c tests/kernel/kernel.h Makefile | $(BUILD)
	$(PSP_PREFIX)gcc $(KERNEL_FLAGS) -o $@.elf $<
	$(PSP_PREFIX)prxgen $@.elf $@

$(BUILD)/sleeper.prx $(BUILD)/sleeper_wrong.prx: tests/kernel/sleeper.c tests/kernel/kernel.h $(SLEEP) \
		$(HEADERS) Makefile | $(BUILD)
	$(PSP_PREFIX)gcc $(KERNEL_FLAGS) $(if $(findstring wrong,$@),-DIS_WRONG=1,-DIS_WRONG=0) \
		-o $@.elf $< $(SLEEP)
	$(PSP_PREFIX)prxgen $@.elf $@

$(BUILD)/%.c.o: src/%.c $(HEADERS) Makefile | $(BUILD)
	$(PSP_PREFIX)gcc $(FLAGS) -c -o $@ $<

$(BUILD)/%.S.o: src/%.S Makefile | $(BUILD)
	$(PSP_PREFIX)gcc -c -o $@ $<

$(BUILD):
	mkdir -p $@

clean:
	rm -rf $(BUILD)
