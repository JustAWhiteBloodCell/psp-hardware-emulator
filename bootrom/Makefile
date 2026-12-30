PSP_PREFIX ?= $(HOME)/pspdev/bin/psp-
BUILD := build
WARNINGS := -std=c11 -Wall -Wextra -Werror
PORTABLE := $(addprefix src/,init.c nand.c stick.c kirk.c ipl.c boot.c)
TARGET_C := $(PORTABLE) src/hw.c src/second_stage.c
TARGET_ASM := src/first_stage.S src/call_ipl.S
OBJECTS := $(patsubst src/%,$(BUILD)/%.o,$(TARGET_ASM) $(TARGET_C))
PORTABLE_OBJECTS := $(patsubst src/%,$(BUILD)/%.o,$(PORTABLE))
TESTS := $(wildcard tests/*.c)
HEADERS := $(wildcard src/*.h src/*.inc tests/*.h)
HOST_FLAGS := $(WARNINGS) -g -fsanitize=address,undefined -fno-sanitize-recover=all
# The simulator does not know the "ext" and "ins" instructions of the Allegrex.
TARGET_FLAGS := $(WARNINGS) -march=mips2 -Os -G0 -ffreestanding -fno-pic -mno-abicalls \
	-fno-asynchronous-unwind-tables

.PHONY: test-host test-image clean
test-host: $(BUILD)/host_tests
	$(BUILD)/host_tests

test-image: $(BUILD)/bootrom.bin
	python3 -I tests/check_image.py $(BUILD)/bootrom.bin
	python3 -I tests/make_nand.py $(BUILD)/nand.bin
	timeout 20 $(PSP_PREFIX)gdb -nx -batch -x tests/run_image.gdb $(BUILD)/bootrom.elf \
		>$(BUILD)/simulator.log 2>&1 || { cat $(BUILD)/simulator.log; exit 1; }
	grep -E '^(ok|FAIL|simulator)' $(BUILD)/simulator.log
	$(PSP_PREFIX)size $(BUILD)/bootrom.elf

$(BUILD)/host_tests: $(PORTABLE) $(TESTS) $(HEADERS) Makefile | $(BUILD)
	$(CC) $(HOST_FLAGS) -o $@ $(PORTABLE) $(TESTS)

# The ROM has only 4 KiB. Together, these files need less space.
# The tests use the functions of hw.c as breakpoints, so that file stays separate.
$(PORTABLE_OBJECTS): TARGET_FLAGS += -flto

$(BUILD)/%.c.o: src/%.c $(HEADERS) Makefile | $(BUILD)
	$(PSP_PREFIX)gcc $(TARGET_FLAGS) -c -o $@ $<

$(BUILD)/%.S.o: src/%.S $(HEADERS) Makefile | $(BUILD)
	$(PSP_PREFIX)gcc -c -o $@ $<

$(BUILD)/bootrom.elf: $(OBJECTS) rom.ld
	$(PSP_PREFIX)gcc $(TARGET_FLAGS) -flto -nostdlib -Wl,--build-id=none -T rom.ld -o $@ $(OBJECTS)

$(BUILD)/bootrom.bin: $(BUILD)/bootrom.elf
	$(PSP_PREFIX)objcopy -O binary $< $@

$(BUILD):
	mkdir -p $@

clean:
	rm -rf $(BUILD)
