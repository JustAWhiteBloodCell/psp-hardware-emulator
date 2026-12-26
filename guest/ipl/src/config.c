#include "config.h"

#include <stdbool.h>

static bool is_end(char character)
{
	return character == '\0' || character == '\n' || character == '\r';
}

static bool is_space(char character)
{
	return character == ' ' || character == '\t';
}

static char *skip_line(char *at)
{
	while (!is_end(*at))
		at++;
	return at;
}

/* Goes to the first character of a line that is not empty and not a comment. */
static char *find_line(char *at)
{
	for (;;) {
		while (is_space(*at) || *at == '\n' || *at == '\r')
			at++;
		if (*at != '#')
			return at;
		at = skip_line(at);
	}
}

static char *end_name(char *at)
{
	char *end = at;

	while (!is_end(*end) && !is_space(*end))
		end++;
	at = skip_line(end);
	if (*at)
		at++;
	*end = '\0';
	return at;
}

enum config_line config_next(char **text, const char **name, uint32_t *kind)
{
	char *at = find_line(*text);

	if (!*at)
		return CONFIG_END;
	*kind = FILE_IS_FOR_KERNEL;
	if (*at == '%') {
		*kind = at[1] == '%' ? FILE_IS_LAST : FILE_IS_FOR_USER;
		at += *kind == FILE_IS_LAST ? 2 : 1;
	}
	if (*at != '/')
		return CONFIG_UNKNOWN;
	*name = at + 1;
	*text = end_name(at);
	return CONFIG_FILE;
}
