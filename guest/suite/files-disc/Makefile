NAME := FILES-DISC
TITLE := Suite: files-disc
DATA := build/data/PATTERN.BIN
HEADERS := ../common/pattern.h
LIBS := -lpspumd

include ../suite.mk

# The formula is that of common/pattern.h.
$(DATA): ../common/pattern.h Makefile | $(BUILD)
	mkdir -p build/data
	python3 -I -c 'open("$@", "wb").write(bytes((at * 7 + (at >> 8)) & 255 for at in range(5000)))'
