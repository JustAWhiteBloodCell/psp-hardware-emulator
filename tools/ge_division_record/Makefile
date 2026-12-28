# Builds ge_division_record.prx. See README.md#build. Do not commit the result.
TARGET = ge_division_record$(KIND)
OBJS = $(addsuffix $(KIND).o,main record depths order list file output runs)
# The path and the arguments are the same as in the VFPU recorder.
VPATH = ../vfpu_record
INCDIR = ../vfpu_record
CFLAGS = -O2 -G0 -Wall -Wextra -Werror -ffreestanding
# See README.md#test-in-the-emulator.
# This build has its own names, so the program for a console never gets a part of it.
ifdef STICK_TEST
KIND = -$(STICK_TEST)-test
BUILD_PRX = 0
CFLAGS += -DSTICK_TEST='"$(STICK_TEST)"' -DPALETTE_RANGES=1
endif
LDFLAGS = -nostdlib
BUILD_PRX ?= 1
PSP_FW_VERSION = 150

PSPSDK := $(shell psp-config --pspsdk-path)
include $(PSPSDK)/lib/build.mak
LIBS = -lpspmodinfo -lpspdebug -lpspdisplay -lpspge -lpsppower -lpspuser -lgcc

$(OBJS): $(wildcard *.h) Makefile

%$(KIND).o: %.c
	$(COMPILE.c) $< -o $@
