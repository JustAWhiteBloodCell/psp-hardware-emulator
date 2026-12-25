# Makes a program in the form that firmware 1.50 accepts. See docs/guest-programs.md.
# The Makefile of the program sets NAME, TITLE and LIBS.
PSPDEV ?= $(HOME)/pspdev
BIN := $(PSPDEV)/bin
SDK := $(PSPDEV)/psp/sdk
BUILD := build
GAME := $(BUILD)/stick/PSP/GAME
ELF := $(BUILD)/$(NAME).elf
COMMON := ../tables.S ../program.mk Makefile
CFLAGS := -std=c11 -Wall -Wextra -Werror -Os -G0 -ffreestanding -I$(SDK)/include
LDFLAGS := -nostdlib -L$(SDK)/lib -Wl,-zmax-page-size=128 -Wl,--build-id=none

.PHONY: stick clean
stick: $(ELF) $(BUILD)/PARAM.SFO
	mkdir -p "$(GAME)/$(NAME)" "$(GAME)/$(NAME)%"
	$(BIN)/psp-strip -o "$(GAME)/$(NAME)/EBOOT.PBP" $(ELF)
	$(BIN)/pack-pbp "$(GAME)/$(NAME)%/EBOOT.PBP" $(BUILD)/PARAM.SFO \
		NULL NULL NULL NULL NULL NULL NULL

$(ELF): main.c $(COMMON) | $(BUILD)
	$(BIN)/psp-gcc $(CFLAGS) $(LDFLAGS) -o $@ main.c ../tables.S $(LIBS)
	$(BIN)/psp-fixup-imports $@

$(BUILD)/PARAM.SFO: $(COMMON) | $(BUILD)
	$(BIN)/mksfo '$(TITLE)' $@

$(BUILD):
	mkdir -p $@

clean:
	rm -rf $(BUILD)
