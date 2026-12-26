/* Our own IPL. See docs/own-ipl.md */
#include "text.h"

void ipl_main(void)
{
	text_start();
	text_write("own IPL\n");
}
