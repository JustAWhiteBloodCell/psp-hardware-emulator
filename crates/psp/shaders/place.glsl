// The place of a pixel on the screen of the PSP.
// See docs/hardware/graphics-engine.md#buffers

layout(set = 3, binding = 2) uniform Place {
    // From the pixel in the image. It is not 0 for a pixel after the stride of the buffer.
    ivec2 to_screen;
};

ivec2 screen_pixel() {
    return ivec2(gl_FragCoord.xy) + to_screen;
}
