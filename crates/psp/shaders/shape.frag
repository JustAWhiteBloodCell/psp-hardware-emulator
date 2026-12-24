#version 450
// Gives a pixel the color between the vertices. See docs/design.md#renderer

layout(location = 0) in vec4 in_color;

layout(location = 0) out vec4 out_color;

void main() {
    out_color = in_color;
}
