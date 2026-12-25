/* The start and the end of the export table and of the import table. The module information
 * points to them. The linker puts the tables of the libraries between them. */
	.macro start name, section
	.section \section, "a", @progbits
	.word 0
	.global \name
\name:
	.endm

	.macro end name, section
	.section \section, "a", @progbits
	.global \name
\name:
	.word 0
	.endm

	start __lib_ent_top, .lib.ent.top
	end __lib_ent_bottom, .lib.ent.btm
	start __lib_stub_top, .lib.stub.top
	end __lib_stub_bottom, .lib.stub.btm
