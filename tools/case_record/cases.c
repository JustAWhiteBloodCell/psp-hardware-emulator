#include "cases.h"
#include "instructions.h"

#define CODE(...) {__VA_ARGS__}
/* The registers $2 to $5, and $f0 to $f3 */
#define WORD(number, value) {GENERAL + (number) - 2 + 1, value}
#define FLOAT(number, value) {FLOATS + (number) + 1, value}
#define HI_LO(hi, lo) {HI + 1, hi}, {LO + 1, lo}
#define STATUS(value) {FPU_STATUS + 1, value}
/* The column 0 of a matrix */
#define LANE(matrix, row, value) {VECTORS + (matrix) * 16 + (row) + 1, value}
#define LANES(...) FOUR_LANES(__VA_ARGS__)
#define FOUR_LANES(matrix, x, y, z, w) \
    LANE(matrix, 0, x), LANE(matrix, 1, y), LANE(matrix, 2, z), LANE(matrix, 3, w)
/* The same, with the four values in parentheses. Thus a macro can have them as one argument. */
#define COLUMN_0(matrix, values) LANES(matrix, WITHOUT_PARENTHESES values)
#define WITHOUT_PARENTHESES(x, y, z, w) x, y, z, w
/* The prefixes S, T and D and the condition bits are 0 to 3. */
#define CONTROL(index, value) {CONTROLS + (index) + 1, value}
#define CASE(code, ...) {code, {__VA_ARGS__}}

#define GROUP(id, name, kind, ...) static const struct one_case cases_##id[] = {__VA_ARGS__};
#include "cases.def"
#undef GROUP

#define GROUP(id, name, kind, ...) \
    {name, kind, sizeof cases_##id / sizeof cases_##id[0], cases_##id},
const struct group groups[] = {
#include "cases.def"
};

const int group_count = sizeof groups / sizeof groups[0];
