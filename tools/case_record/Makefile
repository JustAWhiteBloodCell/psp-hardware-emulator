# Builds EBOOT.PBP. See README.md#build. Do not commit the result.
TARGET = case_record
OBJS = main.o record.o runner.o cases.o stream.o output.o runs.o
# The other recorder has the files stream.c, output.c and runs.c.
VPATH = ../vfpu_record
CFLAGS = -O2 -G0 -Wall -Wextra -Werror -ffreestanding
LDFLAGS = -nostdlib
EXTRA_TARGETS = EBOOT.PBP
PSP_EBOOT_TITLE = Case recorder
# Custom firmware and PSPLINK need a PRX. Firmware 1.50 needs BUILD_PRX=0.
BUILD_PRX ?= 1
PSP_FW_VERSION = 150

PSPSDK := $(shell psp-config --pspsdk-path)
include $(PSPSDK)/lib/build.mak
# Without the C library. main.c tells why.
LIBS = -lpspmodinfo -lpspdebug -lpspdisplay -lpspge -lpsppower -lpspctrl -lpspuser -lgcc

cases.o: cases.def cases.h instructions.h state.h $(wildcard groups/*.def)
record.o main.o: record.h cases.h state.h
runner.o: state.h
