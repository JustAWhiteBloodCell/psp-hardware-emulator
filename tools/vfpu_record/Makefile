# Builds EBOOT.PBP. See README.md#build. Do not commit the result.
TARGET = vfpu_record
OBJS = main.o record.o sections.o
CFLAGS = -O2 -G0 -Wall -Wextra -Werror -ffreestanding
LDFLAGS = -nostdlib
EXTRA_TARGETS = EBOOT.PBP
PSP_EBOOT_TITLE = VFPU recorder
PSP_FW_VERSION = 150

PSPSDK := $(shell psp-config --pspsdk-path)
include $(PSPSDK)/lib/build.mak
# Without the C library. main.c tells why.
LIBS = -lpspmodinfo -lpspdebug -lpspdisplay -lpspge -lpspctrl -lpspuser -lgcc

sections.o: sections.def sections.h
record.o: record.h sections.h
