#include "volume.h"

#include "blocks.h"
#include "bytes.h"

enum { RECORDS = 0x1BE, RECORD_TYPE = 4, RECORD_START = 8, MARK = 0x1FE, MARK_VALUE = 0xAA55 };
enum { EXTENDED = 0x05, EXTENDED_LBA = 0x0F, FIRST_CLUSTER = 2, FAT16_CLUSTERS = 4085 };
/* The places in the boot sector of a volume. */
enum {
	BYTES_IN_SECTOR = 11, SECTORS_IN_CLUSTER = 13, RESERVED = 14, TABLES = 16, ROOT_ENTRIES = 17,
	SECTORS = 19, TABLE_SECTORS = 22, LARGE_SECTORS = 32, ENTRY_SIZE = 32,
};

static uint8_t sector_data[SECTOR_SIZE];

static bool read_record(uint32_t sector, uint32_t *type, uint32_t *start)
{
	if (!blocks_read_sector(sector, sector_data) || bytes_16(sector_data + MARK) != MARK_VALUE)
		return false;
	*type = sector_data[RECORDS + RECORD_TYPE];
	*start = sector + bytes_32(sector_data + RECORDS + RECORD_START);
	return true;
}

/* The start in a record is relative to the sector of this record. */
static bool find_partition(uint32_t *start)
{
	uint32_t type;

	if (!read_record(0, &type, start))
		return false;
	if (type == EXTENDED || type == EXTENDED_LBA)
		return read_record(*start, &type, start) && type != 0;
	return type != 0;
}

bool volume_open(struct volume *volume)
{
	uint32_t start, sectors, tables;

	if (!find_partition(&start) || !blocks_read_sector(start, sector_data))
		return false;
	if (bytes_16(sector_data + BYTES_IN_SECTOR) != SECTOR_SIZE || !sector_data[SECTORS_IN_CLUSTER])
		return false;
	sectors = bytes_16(sector_data + SECTORS);
	if (!sectors)
		sectors = bytes_32(sector_data + LARGE_SECTORS);
	tables = sector_data[TABLES] * bytes_16(sector_data + TABLE_SECTORS);
	volume->cluster_sectors = sector_data[SECTORS_IN_CLUSTER];
	volume->root_sectors = bytes_16(sector_data + ROOT_ENTRIES) * ENTRY_SIZE / SECTOR_SIZE;
	volume->first_table = start + bytes_16(sector_data + RESERVED);
	volume->first_root = volume->first_table + tables;
	volume->first_data = volume->first_root + volume->root_sectors;
	volume->clusters = (start + sectors - volume->first_data) / volume->cluster_sectors;
	return true;
}

static bool is_cluster(const struct volume *volume, uint32_t cluster)
{
	return cluster >= FIRST_CLUSTER && cluster < volume->clusters + FIRST_CLUSTER;
}

/* An entry of 12 bits can be in two sectors. */
static uint32_t read_table_byte(const struct volume *volume, uint32_t at)
{
	if (!blocks_read_sector(volume->first_table + at / SECTOR_SIZE, sector_data))
		return 0;
	return sector_data[at % SECTOR_SIZE];
}

uint32_t volume_next_cluster(const struct volume *volume, uint32_t cluster)
{
	bool is_16_bits = volume->clusters >= FAT16_CLUSTERS;
	uint32_t at = is_16_bits ? cluster * 2 : cluster * 3 / 2, next;

	next = read_table_byte(volume, at) | read_table_byte(volume, at + 1) << 8;
	if (!is_16_bits)
		next = cluster % 2 ? next >> 4 : next & 0xFFF;
	return is_cluster(volume, next) ? next : 0;
}

bool volume_read(const struct volume *volume, uint32_t cluster, uint32_t sector, void *data)
{
	if (!cluster)
		return sector < volume->root_sectors
		       && blocks_read_sector(volume->first_root + sector, data);
	if (!is_cluster(volume, cluster) || sector >= volume->cluster_sectors)
		return false;
	return blocks_read_sector(volume->first_data + (cluster - FIRST_CLUSTER) * volume->cluster_sectors
	                          + sector, data);
}
