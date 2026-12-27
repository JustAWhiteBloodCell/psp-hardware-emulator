# Builds ge_time_record.prx and EBOOT.PBP. See README.md#build. Do not commit the results.
TARGET = ge_time_record
OBJS = main.o console.o measure.o parts.o list.o vertices.o command_cases.o vertex_cases.o \
    shape_cases.o pixel_cases.o texture_cases.o scene_cases.o stream.o output.o
# The VFPU recorder also has the files stream.c and output.c.
VPATH = ../vfpu_record
INCDIR = ../vfpu_record
# The part that a start without an argument measures.
PART ?= short
CFLAGS = -O2 -G0 -Wall -Wextra -Werror -ffreestanding -DUSUAL_PART='"$(PART)"'
LDFLAGS = -nostdlib
EXTRA_TARGETS = EBOOT.PBP
PSP_EBOOT_TITLE = GE time recorder
# Custom firmware and PSPLINK need a PRX. Firmware 1.50 needs BUILD_PRX=0.
BUILD_PRX ?= 1
PSP_FW_VERSION = 150

PSPSDK := $(shell psp-config --pspsdk-path)
include $(PSPSDK)/lib/build.mak
LIBS = -lpspmodinfo -lpspdebug -lpspdisplay -lpspge -lpsppower -lpspuser -lgcc

$(OBJS): $(wildcard *.h) Makefile
