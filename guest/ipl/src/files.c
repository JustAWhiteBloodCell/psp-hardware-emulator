#include "files.h"

#include "address.h"
#include "config.h"
#include "file.h"
#include "module.h"
#include "text.h"

/* The addresses of the official IPL. The kernel does not use them before the last file. */
#define TEXT 0x88F00000
#define FILES 0x89000000
#define FILES_END 0x89F80000
#define LIST 0x89F80040
enum { MOST_FILES = 128, FILE_ALIGNMENT = 64 };
#define CONFIG_NAME "kd/pspbtcnf.txt"

static bool fail(const char *name, const char *error)
{
	text_write(name);
	text_write(error);
	return false;
}

bool files_decrypt(struct listed_file *file)
{
	static const char *const errors[] = {
		[MODULE_HAS_NO_HEADER] = ": ERROR, this is not a module\n",
		[MODULE_HAS_NO_TABLE] = ": NO TABLE for this tag. See docs/own-ipl.md#tables\n",
		[MODULE_HAS_WRONG_HASH] = ": ERROR in the header\n",
		[MODULE_HAS_WRONG_KEY] = ": ERROR of the key command\n",
		[MODULE_HAS_WRONG_DATA] = ": ERROR in the data\n",
	};
	uint8_t *data = without_cache(file->address);
	enum module_error error = module_decrypt(data, data, &file->size);

	return !error || fail(without_cache(file->name), errors[error]);
}

static bool read_file(const struct volume *volume, const char *name, uint32_t end,
                      struct listed_file *to)
{
	struct file file;

	if (!file_find(volume, name, &file) || file.size >= end - to->address
	    || !file_read(volume, &file, without_cache(to->address)))
		return fail(name, ": ERROR, cannot read this file\n");
	to->name = with_cache(name);
	to->size = file.size;
	return true;
}

/* The text of 1.50 is in a module. A text without a header is also correct. */
static bool read_config(const struct volume *volume)
{
	struct listed_file config = {.address = TEXT};
	char *text = without_cache(TEXT);

	if (!read_file(volume, CONFIG_NAME, FILES, &config))
		return false;
	config.name = with_cache(CONFIG_NAME);
	if (*text == '~' && !files_decrypt(&config))
		return false;
	text[config.size] = '\0';
	return true;
}

bool files_read(const struct volume *volume, struct file_list *list)
{
	char *text = without_cache(TEXT);
	uint32_t address = FILES;
	const char *name;

	*list = (struct file_list){0, without_cache(LIST)};
	if (!read_config(volume))
		return false;
	for (;;) {
		struct listed_file *file = &list->files[list->count];
		enum config_line line;

		*file = (struct listed_file){.address = address};
		line = config_next(&text, &name, &file->kind);
		if (line == CONFIG_END)
			return list->count >= 2 || fail(CONFIG_NAME, ": ERROR, no two files\n");
		if (line == CONFIG_UNKNOWN || list->count == MOST_FILES - 1)
			return fail(CONFIG_NAME, ": ERROR, unknown line or too many files\n");
		if (!read_file(volume, name, FILES_END, file))
			return false;
		address += (file->size + FILE_ALIGNMENT - 1) / FILE_ALIGNMENT * FILE_ALIGNMENT;
		list->count++;
	}
}
