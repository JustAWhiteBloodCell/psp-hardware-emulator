# Builds EBOOT.PBP. See README.md#build. Do not commit the result.
TARGET = vfpu_record
OBJS = main.o record.o stream.o sections.o output.o runs.o
CFLAGS = -O2 -G0 -Wall -Wextra -Werror -ffreestanding
LDFLAGS = -nostdlib
EXTRA_TARGETS = EBOOT.PBP
PSP_EBOOT_TITLE = VFPU recorder
# Custom firmware and PSPLINK need a PRX. Firmware 1.50 needs BUILD_PRX=0.
BUILD_PRX ?= 1
PSP_FW_VERSION = 150

PSPSDK := $(shell psp-config --pspsdk-path)
include $(PSPSDK)/lib/build.mak
# Without the C library. main.c tells why.
LIBS = -lpspmodinfo -lpspdebug -lpspdisplay -lpspge -lpsppower -lpspctrl -lpspuser -lgcc

sections.o: sections.def sections.h
record.o main.o: record.h sections.h
record.o stream.o main.o: stream.h
output.o main.o: output.h
runs.o main.o: runs.h
