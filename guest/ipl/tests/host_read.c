/* Reads a file from a NAND image with the code of the IPL.
 * Use: host_read IMAGE PATH. The data goes to the standard output. */
#include <stdio.h>
#include <stdlib.h>

#include "../src/blocks.h"
#include "../src/file.h"
#include "../src/nand.h"

enum { RAW_PAGE = 528, SPARE_START = PAGE_SIZE + 4, NO_VOLUME = 2, NO_FILE = 3, NO_DATA = 4 };

static FILE *image;

void nand_start(void)
{
}

bool nand_read(uint32_t number, struct nand_page *page)
{
	return !fseek(image, (long)number * RAW_PAGE, SEEK_SET)
	       && fread(page->data, PAGE_SIZE, 1, image) == 1
	       && !fseek(image, (long)number * RAW_PAGE + SPARE_START, SEEK_SET)
	       && fread(page->spare, sizeof page->spare, 1, image) == 1;
}

void nand_read_spare(uint32_t number, uint32_t *spare)
{
	struct nand_page page = {0};

	nand_read(number, &page);
	for (int i = 0; i < SPARE_WORDS; i++)
		spare[i] = page.spare[i];
}

int main(int count, char **arguments)
{
	struct volume volume;
	struct file file;
	uint8_t *data;
	bool is_read;

	if (count != 3 || !(image = fopen(arguments[1], "rb")))
		return EXIT_FAILURE;
	fprintf(stderr, "%d\n", blocks_find());
	if (!volume_open(&volume))
		return NO_VOLUME;
	if (!file_find(&volume, arguments[2], &file))
		return NO_FILE;
	data = malloc(file.size + 1);
	is_read = file_read(&volume, &file, data);
	if (is_read)
		fwrite(data, file.size, 1, stdout);
	free(data);
	fclose(image);
	return is_read ? EXIT_SUCCESS : NO_DATA;
}
