PSP_PREFIX ?= $(HOME)/pspdev/bin/psp-
BUILD := build
LOAD := 0x84000000
SOURCES := src/start.S $(wildcard src/*.c)
OBJECTS := $(patsubst src/%,$(BUILD)/%.o,$(SOURCES))
HEADERS := $(wildcard src/*.h)
FLAGS := -std=c11 -Wall -Wextra -Werror -Os -G0 -ffreestanding -fno-pic -mno-abicalls \
	-fno-asynchronous-unwind-tables

.PHONY: all clean
all: $(BUILD)/ipl.blocks

$(BUILD)/ipl.blocks: $(BUILD)/ipl.bin ../../tools/ipl_blocks.py
	python3 -I ../../tools/ipl_blocks.py $< $(LOAD) $@ $(BUILD)/keys.txt

$(BUILD)/ipl.bin: $(BUILD)/ipl.elf
	$(PSP_PREFIX)objcopy -O binary $< $@

$(BUILD)/ipl.elf: $(OBJECTS) ipl.ld
	$(PSP_PREFIX)gcc -nostdlib -Wl,--build-id=none -T ipl.ld -o $@ $(OBJECTS)

$(BUILD)/%.c.o: src/%.c $(HEADERS) Makefile | $(BUILD)
	$(PSP_PREFIX)gcc $(FLAGS) -c -o $@ $<

$(BUILD)/%.S.o: src/%.S Makefile | $(BUILD)
	$(PSP_PREFIX)gcc -c -o $@ $<

$(BUILD):
	mkdir -p $@

clean:
	rm -rf $(BUILD)
