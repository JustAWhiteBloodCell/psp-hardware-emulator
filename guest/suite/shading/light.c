/* See docs/hardware/graphics-engine.md#light */
#include "../common/report.h"
#include "areas.h"
#include "scene.h"

static void examine_ambient(void)
{
	begin_light(DIRECTIONAL);
	command(LIGHT_0, 0);
	check("light-emissive", GLOW, draw_lit());
	begin_light(DIRECTIONAL);
	command(AMBIENT, MATERIAL);
	command(AMBIENT_LIGHT, LAMP);
	check("light-ambient", lit(MATERIAL, LAMP, FULL), draw_lit());
	/* No light is on, so only the ambient light of the scene has an effect. */
	begin_light(DIRECTIONAL);
	command(LIGHT_0, 0);
	command(AMBIENT, MATERIAL);
	command(AMBIENT_LIGHT, LAMP);
	command(VERTEX_COLORS, MATERIAL_AMBIENT);
	check("light-vertex-ambient", lit(VERTEX_COLOR, LAMP, FULL), draw_lit());
}

static void examine_diffuse(void)
{
	begin_diffuse(0, 0, 8);
	check("light-diffuse", lit(MATERIAL, LAMP, FULL), draw_lit());
	begin_diffuse(0, 0, -8);
	check("light-behind", GLOW, draw_lit());
	/* The angle has the cosine 0.8. */
	begin_diffuse(0, 3, 4);
	check("light-angle", lit(MATERIAL, LAMP, FULL * 4 / 5), draw_lit());
	begin_diffuse(0, 0, 8);
	command(VERTEX_COLORS, MATERIAL_DIFFUSE);
	check("light-vertex-color", lit(VERTEX_COLOR, LAMP, FULL), draw_lit());
}

/* With the light and the viewer in the direction of the normal, the strength is 1. */
static void examine_specular(void)
{
	begin_light(DIRECTIONAL | WITH_SPECULAR);
	command(SPECULAR, MATERIAL);
	command(LIGHT_SPECULAR, LAMP);
	check("light-specular", lit(MATERIAL, LAMP, FULL), draw_lit());
	begin_light(DIRECTIONAL);
	command(SPECULAR, MATERIAL);
	command(LIGHT_SPECULAR, LAMP);
	check("light-no-specular", GLOW, draw_lit());
}

/* The ambient part of a light has no angle, so it shows only the distance and the spot. */
static void begin_near_light(int type)
{
	begin_light(type);
	command(AMBIENT, MATERIAL);
	command(LIGHT_AMBIENT, LAMP);
}

static void examine_distance_and_spot(void)
{
	begin_near_light(POINT);
	command_vector(ATTENUATION, 2, 0, 0);
	check("light-distance", lit(MATERIAL, LAMP, FULL / 2), draw_lit());
	begin_near_light(SPOT);
	command_vector(POSITION, 0, 0, 64);
	command_float(LIMIT, 0.5f);
	check("light-spot", lit(MATERIAL, LAMP, FULL), draw_lit());
	begin_near_light(SPOT);
	command_vector(POSITION, 0, 0, 64);
	command_vector(DIRECTION, 1, 0, 0);
	command_float(LIMIT, 0.5f);
	check("light-outside-spot", GLOW, draw_lit());
}

void examine_light(void)
{
	examine_ambient();
	examine_diffuse();
	examine_specular();
	examine_distance_and_spot();
}
