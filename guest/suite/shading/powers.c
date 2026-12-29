/* The power of an angle with the cosine 0.8. See docs/hardware/graphics-engine.md#light
 *
 * The bits of a number are its logarithm: 0.8 is 1.6 / 2, so its logarithm is 0.6 - 1 = -0.4.
 * The power 2 gives -0.8 = 0.2 - 1, and thus 1.2 / 2 = 0.6. An exact power gives 0.64. */
#include "../common/report.h"
#include "areas.h"
#include "scene.h"

enum { ONCE = FULL * 4 / 5, SQUARED = FULL * 3 / 5 };

/* The GE keeps 5 bits of the power, so 2.2 becomes 2.125. The logarithm is -0.85 = 0.15 - 1, and
 * the strength is 1.15 / 2 = 0.575. */
#define LONG_POWER 2.2f
enum { SHORTENED = FULL * 575 / 1000 };

/* The half of the way between the light and the viewer has the cosine 0.8. */
static u32 draw_specular(float power)
{
	begin_light(DIRECTIONAL | WITH_SPECULAR);
	command(SPECULAR, MATERIAL);
	command(LIGHT_SPECULAR, LAMP);
	command_vector(POSITION, 0, 24, 7);
	command_float(SPECULAR_POWER, power);
	return draw_lit();
}

/* The light is directly in front of the last corner, and the direction of the spot is not. */
static u32 draw_spot(float power)
{
	begin_light(SPOT);
	command(AMBIENT, MATERIAL);
	command(LIGHT_AMBIENT, LAMP);
	command_vector(POSITION, 0.5f, -0.5f, 1);
	command_vector(DIRECTION, 0, 3, 4);
	command_float(EXPONENT, power);
	return draw_lit();
}

static u32 draw_powered_diffuse(float power)
{
	begin_diffuse(0, 3, 4);
	command(LIGHT_TYPE, DIRECTIONAL | WITH_POWER);
	command_float(SPECULAR_POWER, power);
	return draw_lit();
}

void examine_powers(void)
{
	check("power-specular-one", lit(MATERIAL, LAMP, ONCE), draw_specular(1));
	check("power-specular", lit(MATERIAL, LAMP, SQUARED), draw_specular(2));
	check("power-specular-bits", lit(MATERIAL, LAMP, SHORTENED), draw_specular(LONG_POWER));
	check("power-specular-zero", lit(MATERIAL, LAMP, FULL), draw_specular(0));
	check("power-spot", lit(MATERIAL, LAMP, SQUARED), draw_spot(2));
	check("power-spot-bits", lit(MATERIAL, LAMP, SHORTENED), draw_spot(LONG_POWER));
	check("power-diffuse", lit(MATERIAL, LAMP, SQUARED), draw_powered_diffuse(2));
}
