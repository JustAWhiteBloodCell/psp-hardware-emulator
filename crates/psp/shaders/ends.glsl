// What the two ends in the data of a vertex are. renderer/shapes.rs has the same numbers.

const float NO_ENDS = 0.0;
const float LINE_ENDS = 1.0;
// Two opposite corners. The triangles can be a little larger.
const float RECTANGLE_ENDS = 2.0;

// The direction in which the GE draws the lines of a triangle.
const int NO_DIRECTION = 0;
const int TO_THE_RIGHT = 1;
const int TO_THE_LEFT = 2;
