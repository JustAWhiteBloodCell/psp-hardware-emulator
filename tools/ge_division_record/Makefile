# Builds ge_division_record.prx. See README.md#build. Do not commit the result.
TARGET = ge_division_record
OBJS = main.o record.o depths.o order.o list.o file.o output.o runs.o
# The path and the arguments are the same as in the VFPU recorder.
VPATH = ../vfpu_record
INCDIR = ../vfpu_record
CFLAGS = -O2 -G0 -Wall -Wextra -Werror -ffreestanding
# See README.md#test-in-the-emulator.
ifdef STICK_TEST
CFLAGS += -DSTICK_TEST='"$(STICK_TEST)"' -DPALETTE_RANGES=1
endif
LDFLAGS = -nostdlib
BUILD_PRX ?= 1
PSP_FW_VERSION = 150

PSPSDK := $(shell psp-config --pspsdk-path)
include $(PSPSDK)/lib/build.mak
LIBS = -lpspmodinfo -lpspdebug -lpspdisplay -lpspge -lpsppower -lpspuser -lgcc

main.o record.o depths.o order.o list.o file.o: ge.h
record.o depths.o order.o list.o: list.h
record.o depths.o order.o: order.h
record.o depths.o file.o: file.h
depths.o main.o: depths.h
record.o main.o: record.h
