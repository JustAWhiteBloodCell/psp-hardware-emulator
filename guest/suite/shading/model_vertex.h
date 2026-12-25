/* A vertex with a normal, in model coordinates. 0x4000 is 0.5. */
#ifndef MODEL_VERTEX_H
#define MODEL_VERTEX_H

#include <psptypes.h>

/* Color with 32 bits, normal and position with 16 bits. */
#define TYPE_NORMAL (7u << 2 | 2u << 5 | 2u << 7)

enum { HALF = 0x4000, ONE = 0x7FFF };

struct model_vertex {
	u32 color;
	s16 normal[3], position[3];
};

#endif
