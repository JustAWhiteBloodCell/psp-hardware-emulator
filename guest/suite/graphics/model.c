#include "draw.h"

enum { CENTER = 2048 };

/* The matrix has `rows` values in each of four columns, and it moves X by `move`. */
static void set_matrix(enum command select, enum command value, int rows, float move)
{
	command(select, 0);
	for (int column = 0; column < 4; column++)
		for (int row = 0; row < rows; row++)
			command_float(value, column == 3 && row == 0 ? move : column == row);
}

/* All numbers are powers of 2 or their multiples, so the division by W has no error. */
void set_model(float move)
{
	static const float viewport[] = {SIZE / 2, -SIZE / 2, 0, CENTER, CENTER, NEW_DEPTH};

	set_matrix(WORLD_SELECT, WORLD_VALUE, 3, move);
	set_matrix(VIEW_SELECT, VIEW_VALUE, 3, 0);
	set_matrix(PROJECTION_SELECT, PROJECTION_VALUE, 4, 0);
	for (int i = 0; i < 6; i++)
		command_float(VIEWPORT + i, viewport[i]);
	command(SCREEN_X, (CENTER - SIZE / 2) * 16);
	command(SCREEN_Y, (CENTER - SIZE / 2) * 16);
}
