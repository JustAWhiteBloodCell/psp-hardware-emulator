#include "file.h"

#include "../../ipl/src/bytes.h"
#include "dump.h"
#include "stick.h"

enum { SECTOR_SIZE = SECTOR_WORDS * 4, SIGNATURE = 510, SIGNATURE_VALUE = 0xAA55 };
/* The first partition in sector 0. */
enum { PARTITION_KIND = 450, PARTITION_START = 454, FAT32 = 0x0B, FAT32_LBA = 0x0C };
/* The first sector of the partition. */
enum {
	BYTES_IN_SECTOR = 11, CLUSTER_SECTORS = 13, RESERVED = 14, FATS = 16, SMALL_FAT_SECTORS = 22,
	FAT_SECTORS = 36, ROOT = 44,
};
/* An entry of a folder. */
enum {
	ENTRY_SIZE = 32, NAME_SIZE = 11, KIND = 11, CLUSTER_HIGH = 20, CLUSTER_LOW = 26, FILE_SIZE = 28,
	VOLUME = 0x08, FOLDER = 0x10,
};
enum { ENTRIES_IN_FAT_SECTOR = SECTOR_SIZE / 4, FIRST_CLUSTER = 2, CLUSTER_BITS = 0x0FFFFFFF };
enum { LAST_CLUSTER = 0x0FFFFFF7 };
/* A folder that has a circle must not stop the program. */
enum { MOST_FOLDER_SECTORS = 4096 };

struct volume {
	uint32_t fat, fat_sectors, data, cluster_sectors, root;
};

/* A position in a chain of clusters. */
struct place {
	uint32_t cluster, sector;
};

static int read_volume(struct volume *volume)
{
	uint32_t words[SECTOR_WORDS], start;
	const uint8_t *sector = (const uint8_t *)words;

	if (!stick_read(0, words))
		return DUMP_NO_SECTOR;
	if (bytes_16(sector + SIGNATURE) != SIGNATURE_VALUE
	    || (sector[PARTITION_KIND] != FAT32 && sector[PARTITION_KIND] != FAT32_LBA))
		return DUMP_NO_FILE;
	start = bytes_32(sector + PARTITION_START);
	if (!stick_read(start, words))
		return DUMP_NO_SECTOR;
	if (bytes_16(sector + SIGNATURE) != SIGNATURE_VALUE
	    || bytes_16(sector + BYTES_IN_SECTOR) != SECTOR_SIZE || !sector[CLUSTER_SECTORS]
	    || bytes_16(sector + SMALL_FAT_SECTORS))
		return DUMP_NO_FILE;
	volume->fat = start + bytes_16(sector + RESERVED);
	volume->fat_sectors = bytes_32(sector + FAT_SECTORS);
	volume->data = volume->fat + sector[FATS] * volume->fat_sectors;
	volume->cluster_sectors = sector[CLUSTER_SECTORS];
	volume->root = bytes_32(sector + ROOT);
	return DUMP_COMPLETE;
}

static bool has_cluster(const struct volume *volume, uint32_t cluster)
{
	return cluster >= FIRST_CLUSTER && cluster < LAST_CLUSTER
	       && cluster / ENTRIES_IN_FAT_SECTOR < volume->fat_sectors;
}

static uint32_t sector_of(const struct volume *volume, const struct place *place)
{
	return volume->data + (place->cluster - FIRST_CLUSTER) * volume->cluster_sectors + place->sector;
}

static int go_to_next_sector(const struct volume *volume, struct place *place)
{
	uint32_t words[SECTOR_WORDS];

	if (++place->sector < volume->cluster_sectors)
		return DUMP_COMPLETE;
	if (!stick_read(volume->fat + place->cluster / ENTRIES_IN_FAT_SECTOR, words))
		return DUMP_NO_SECTOR;
	place->cluster = words[place->cluster % ENTRIES_IN_FAT_SECTOR] & CLUSTER_BITS;
	place->sector = 0;
	return has_cluster(volume, place->cluster) ? DUMP_COMPLETE : DUMP_NO_FILE;
}

/* The entry of a long name and the name of the volume have the bit VOLUME. */
static bool is_entry(const uint8_t *entry, const char *name, uint32_t kind)
{
	return !(entry[KIND] & VOLUME) && (entry[KIND] & FOLDER) == kind
	       && bytes_are_equal(entry, name, NAME_SIZE);
}

/* Changes the cluster of the folder to the cluster of the entry, and gives its size. */
static int find_entry(const struct volume *volume, uint32_t *cluster, const char *name,
		      uint32_t kind, uint32_t *size)
{
	uint32_t words[SECTOR_WORDS];
	struct place place = {*cluster, 0};
	int error = has_cluster(volume, *cluster) ? DUMP_COMPLETE : DUMP_NO_FILE;

	for (int i = 0; !error && i < MOST_FOLDER_SECTORS; i++) {
		if (!stick_read(sector_of(volume, &place), words))
			return DUMP_NO_SECTOR;
		for (int at = 0; at < SECTOR_SIZE; at += ENTRY_SIZE) {
			const uint8_t *entry = (const uint8_t *)words + at;

			if (!entry[0])
				return DUMP_NO_FILE;
			if (!is_entry(entry, name, kind))
				continue;
			*cluster = bytes_16(entry + CLUSTER_HIGH) << 16 | bytes_16(entry + CLUSTER_LOW);
			*size = bytes_32(entry + FILE_SIZE);
			return DUMP_COMPLETE;
		}
		error = go_to_next_sector(volume, &place);
	}
	return error ? error : DUMP_NO_FILE;
}

static int list_sectors(const struct volume *volume, uint32_t cluster, uint32_t *sectors,
			uint32_t count)
{
	struct place place = {cluster, 0};

	if (!has_cluster(volume, cluster))
		return DUMP_NO_FILE;
	sectors[0] = sector_of(volume, &place);
	for (uint32_t i = 1; i < count; i++) {
		int error = go_to_next_sector(volume, &place);

		if (error)
			return error;
		sectors[i] = sector_of(volume, &place);
	}
	return DUMP_COMPLETE;
}

int file_find(uint32_t *sectors, uint32_t count)
{
	struct volume volume;
	uint32_t cluster, size;
	int error = read_volume(&volume);

	if (error)
		return error;
	cluster = volume.root;
	error = find_entry(&volume, &cluster, "TM         ", FOLDER, &size);
	if (!error)
		error = find_entry(&volume, &cluster, "ROMDUMP    ", FOLDER, &size);
	if (!error)
		error = find_entry(&volume, &cluster, "DUMP    BIN", 0, &size);
	if (!error && size != count * SECTOR_SIZE)
		return DUMP_NO_FILE;
	return error ? error : list_sectors(&volume, cluster, sectors, count);
}
