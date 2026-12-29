PSP_PREFIX ?= $(HOME)/pspdev/bin/psp-
BUILD := build
IPL := ../ipl/src
PORTABLE := src/dump.c src/area.c src/file.c src/stick.c $(IPL)/bytes.c
SOURCES := src/start.S $(wildcard src/*.c)
SHARED := hw.c syscon.c bytes.c text.c library.c
OBJECTS := $(patsubst src/%,$(BUILD)/%.o,$(SOURCES)) $(SHARED:%=$(BUILD)/ipl-%.o)
HEADERS := $(wildcard src/*.h $(IPL)/*.h)
FLAGS := -std=c11 -Wall -Wextra -Werror -Os -G0 -ffreestanding -fno-pic -mno-abicalls \
	-fno-asynchronous-unwind-tables
HOST_FLAGS := -std=c11 -Wall -Wextra -Werror -g -fno-builtin -fsanitize=address,undefined \
	-fno-sanitize-recover=all

.PHONY: all host clean
all: $(BUILD)/ipl.bin $(BUILD)/reset.bin
host: $(BUILD)/host_dump

$(BUILD)/host_dump: tests/host_dump.c $(PORTABLE) $(HEADERS) Makefile | $(BUILD)
	$(CC) $(HOST_FLAGS) -o $@ $< $(PORTABLE)

# The form for the loader. See docs/rom-dump.md#form-of-the-program
$(BUILD)/ipl.bin: $(BUILD)/rom-dump.bin ../../tools/rom_dump_stick.py
	python3 -I ../../tools/rom_dump_stick.py form $< $@

$(BUILD)/rom-dump.bin: $(BUILD)/rom-dump.elf
	$(PSP_PREFIX)objcopy -O binary $< $@

# A loader for one test.
$(BUILD)/reset.bin: tests/reset.S Makefile | $(BUILD)
	$(PSP_PREFIX)gcc -nostdlib -Wl,--build-id=none,-Ttext=0x84070000,--entry=start -o $(BUILD)/reset.elf $<
	$(PSP_PREFIX)objcopy -O binary -j .text $(BUILD)/reset.elf $@

$(BUILD)/rom-dump.elf: $(OBJECTS) rom-dump.ld
	$(PSP_PREFIX)gcc -nostdlib -Wl,--build-id=none -T rom-dump.ld -o $@ $(OBJECTS)

$(BUILD)/ipl-%.c.o: $(IPL)/%.c $(HEADERS) Makefile | $(BUILD)
	$(PSP_PREFIX)gcc $(FLAGS) -c -o $@ $<

$(BUILD)/%.c.o: src/%.c $(HEADERS) Makefile | $(BUILD)
	$(PSP_PREFIX)gcc $(FLAGS) -c -o $@ $<

$(BUILD)/%.S.o: src/%.S Makefile | $(BUILD)
	$(PSP_PREFIX)gcc -c -o $@ $<

$(BUILD):
	mkdir -p $@

clean:
	rm -rf $(BUILD)
