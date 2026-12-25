# Adds the common code to a program of the feature suite. See docs/feature-suite.md#programs
# `make DELIBERATE_ERROR=1` gives a program that must fail. Do `make clean` before and after it.
GUEST := ../..
COMMON_CODE := ../common
SOURCES := $(COMMON_CODE)/report.c $(COMMON_CODE)/cells.c $(COMMON_CODE)/memory.c
HEADERS := $(COMMON_CODE)/report.h $(COMMON_CODE)/cells.h ../suite.mk
LIBS += -lpspdisplay -lpspuser
FLAGS := $(if $(DELIBERATE_ERROR),-DDELIBERATE_ERROR)

include $(GUEST)/program.mk
