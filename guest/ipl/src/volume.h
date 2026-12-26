/* A FAT volume. See docs/formats/nand-image.md#fat-parameters */
#ifndef VOLUME_H
#define VOLUME_H

#include <stdbool.h>
#include <stdint.h>

struct volume {
	uint32_t first_table, first_root, first_data;
	uint32_t root_sectors, cluster_sectors, clusters;
};

/* Opens the first partition, which is flash0. */
bool volume_open(struct volume *volume);
/* Gives 0 after the last cluster, and also after an error. */
uint32_t volume_next_cluster(const struct volume *volume, uint32_t cluster);
/* A cluster of 0 is the root folder. */
bool volume_read(const struct volume *volume, uint32_t cluster, uint32_t sector, void *data);

#endif
