# Makes a program in the form that firmware 1.50 accepts. See docs/guest-programs.md.
# The Makefile of the program sets NAME, TITLE and LIBS. It can add files to SOURCES and FLAGS.
# The files in DATA must be in build/data. They go to the folder of the program and to the disc.
GUEST ?= ..
TOOLS := $(GUEST)/../tools
PSPDEV ?= $(HOME)/pspdev
BIN := $(PSPDEV)/bin
SDK := $(PSPDEV)/psp/sdk
BUILD := build
GAME := $(BUILD)/stick/PSP/GAME
ELF := $(BUILD)/$(NAME).elf
SOURCES := main.c $(GUEST)/tables.S $(SOURCES)
COMMON := $(SOURCES) $(HEADERS) $(GUEST)/program.mk Makefile
CFLAGS := -std=c11 -Wall -Wextra -Werror -Os -G0 -ffreestanding -I$(SDK)/include $(FLAGS)
LDFLAGS := -nostdlib -L$(SDK)/lib -Wl,-zmax-page-size=128 -Wl,--build-id=none

.PHONY: stick iso clean
stick: $(ELF) $(BUILD)/PARAM.SFO $(DATA)
	mkdir -p "$(GAME)/$(NAME)" "$(GAME)/$(NAME)%"
	$(if $(DATA),cp $(DATA) "$(GAME)/$(NAME)")
	$(BIN)/psp-strip -o "$(GAME)/$(NAME)/EBOOT.PBP" $(ELF)
	$(BIN)/pack-pbp "$(GAME)/$(NAME)%/EBOOT.PBP" $(BUILD)/PARAM.SFO \
		NULL NULL NULL NULL NULL NULL NULL

iso: $(ELF) $(DATA)
	$(BIN)/psp-strip -o $(BUILD)/EBOOT.BIN $(ELF)
	rm -f $(BUILD)/$(NAME).ISO
	python3 -I $(TOOLS)/invented_disc.py $(BUILD)/$(NAME).ISO --program $(BUILD)/EBOOT.BIN --title '$(TITLE)' \
		$(if $(DATA),--files $(BUILD)/data)

$(ELF): $(COMMON) | $(BUILD)
	$(BIN)/psp-gcc $(CFLAGS) $(LDFLAGS) -o $@ $(SOURCES) $(LIBS)
	$(BIN)/psp-fixup-imports $@

$(BUILD)/PARAM.SFO: $(COMMON) | $(BUILD)
	$(BIN)/mksfo '$(TITLE)' $@

$(BUILD):
	mkdir -p $@

clean:
	rm -rf $(BUILD)
