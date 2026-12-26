#include "file.h"

#include "blocks.h"
#include "bytes.h"
#include "names.h"

enum { ATTRIBUTES = 11, IS_VOLUME = 0x08, IS_FOLDER = 0x10, CLUSTER = 26, SIZE = 28 };
enum { END_OF_FOLDER = 0, DELETED = 0xE5 };
/* A folder can have 65536 entries. With this limit, a loop in the chain also ends. */
enum { MOST_FOLDER_SECTORS = 65536 / (SECTOR_SIZE / FOLDER_ENTRY_SIZE) };

/* The place of a sector in a folder or a file. */
struct place {
	uint32_t cluster, sector;
};

static uint8_t entries[SECTOR_SIZE];
static struct long_name long_name;

/* The root folder has no chain of clusters. */
static bool move(const struct volume *volume, struct place *place)
{
	place->sector++;
	if (!place->cluster || place->sector < volume->cluster_sectors)
		return true;
	place->sector = 0;
	place->cluster = volume_next_cluster(volume, place->cluster);
	return place->cluster != 0;
}

enum search { NOT_HERE, FOUND, AT_END };

static enum search examine(const uint8_t *entry, const char *name, uint32_t size)
{
	bool is_equal;

	if (entry[0] == END_OF_FOLDER)
		return AT_END;
	if (entry[0] != DELETED && names_is_part(entry)) {
		names_add_part(&long_name, entry);
		return NOT_HERE;
	}
	is_equal = entry[0] != DELETED && !(entry[ATTRIBUTES] & IS_VOLUME)
	           && names_is_equal(&long_name, entry, name, size);
	long_name.is_used = false;
	return is_equal ? FOUND : NOT_HERE;
}

static const uint8_t *find_entry(const struct volume *volume, uint32_t cluster, const char *name,
                                 uint32_t size)
{
	struct place place = {cluster, 0};
	uint32_t left = MOST_FOLDER_SECTORS;

	long_name.is_used = false;
	do {
		if (!volume_read(volume, place.cluster, place.sector, entries))
			return 0;
		for (int at = 0; at < SECTOR_SIZE; at += FOLDER_ENTRY_SIZE) {
			enum search result = examine(entries + at, name, size);

			if (result != NOT_HERE)
				return result == FOUND ? entries + at : 0;
		}
	} while (--left && move(volume, &place));
	return 0;
}

static uint32_t size_of_name(const char *path)
{
	uint32_t size = 0;

	while (path[size] && path[size] != '/')
		size++;
	return size;
}

bool file_find(const struct volume *volume, const char *path, struct file *file)
{
	uint32_t cluster = 0;

	for (;;) {
		uint32_t size = size_of_name(path);
		const uint8_t *entry = find_entry(volume, cluster, path, size);

		if (!entry || !(entry[ATTRIBUTES] & IS_FOLDER) != !path[size])
			return false;
		cluster = bytes_16(entry + CLUSTER);
		*file = (struct file){cluster, bytes_32(entry + SIZE)};
		if (!path[size])
			return true;
		path += size + 1;
	}
}

bool file_read(const struct volume *volume, const struct file *file, void *data)
{
	struct place place = {file->cluster, 0};
	uint8_t *out = data;

	for (uint32_t left = file->size; left;) {
		uint32_t size = left < SECTOR_SIZE ? left : SECTOR_SIZE;

		if (!place.cluster || !volume_read(volume, place.cluster, place.sector, entries))
			return false;
		bytes_copy(out, entries, size);
		out += size;
		left -= size;
		if (left && !move(volume, &place))
			return false;
	}
	return true;
}
