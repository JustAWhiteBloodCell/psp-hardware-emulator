NAME := SOUND-SYNTHESIS
TITLE := Suite: sound synthesis
SOURCES := mixer.c voices.c mixing.c envelope.c limits.c
HEADERS := mixer.h areas.h build/adpcm.h
LIBS := -lpspsascore -lpsputility

include ../suite.mk

build/adpcm.h: $(TOOLS)/adpcm_data.py | $(BUILD)
	python3 -I $< $@
