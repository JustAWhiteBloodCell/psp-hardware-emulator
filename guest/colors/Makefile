# Makes our own program in the form that firmware 1.50 accepts. See docs/guest-programs.md.
PSPDEV ?= $(HOME)/pspdev
BIN := $(PSPDEV)/bin
SDK := $(PSPDEV)/psp/sdk
BUILD := build
GAME := $(BUILD)/stick/PSP/GAME
TITLE := Invented colors
CFLAGS := -std=c11 -Wall -Wextra -Werror -Os -G0 -ffreestanding -I$(SDK)/include
LDFLAGS := -nostdlib -L$(SDK)/lib -Wl,-zmax-page-size=128 -Wl,--build-id=none
LIBS := -lpspdisplay -lpspctrl -lpspuser

.PHONY: stick clean
stick: $(BUILD)/colors.elf $(BUILD)/PARAM.SFO
	mkdir -p "$(GAME)/COLORS" "$(GAME)/COLORS%"
	$(BIN)/psp-strip -o "$(GAME)/COLORS/EBOOT.PBP" $(BUILD)/colors.elf
	$(BIN)/pack-pbp "$(GAME)/COLORS%/EBOOT.PBP" $(BUILD)/PARAM.SFO \
		NULL NULL NULL NULL NULL NULL NULL

$(BUILD)/colors.elf: main.c tables.S Makefile | $(BUILD)
	$(BIN)/psp-gcc $(CFLAGS) $(LDFLAGS) -o $@ main.c tables.S $(LIBS)
	$(BIN)/psp-fixup-imports $@

$(BUILD)/PARAM.SFO: Makefile | $(BUILD)
	$(BIN)/mksfo '$(TITLE)' $@

$(BUILD):
	mkdir -p $@

clean:
	rm -rf $(BUILD)
