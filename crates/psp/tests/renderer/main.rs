//! All lists and pictures in these tests are invented.

mod bench;
mod blending;
mod bones;
mod compute_calls;
mod decoded_textures;
mod depth;
mod diamond;
mod dithering;
mod fog;
#[path = "../reference/geometry/mod.rs"]
mod geometry;
mod kept_buffers;
mod kept_targets;
mod light;
mod limits;
mod lines;
mod memory_ranges;
mod model;
mod model_shapes;
mod pass_settings;
mod pipelines;
mod pixel_tests;
mod position_copies;
mod read_back;
mod render_passes;
mod screen_image;
mod shapes;
mod short_depth_lines;
mod single_vertex;
mod smooth_colors;
mod smooth_lines;
#[path = "../../../gpu/tests/images/software_gpu.rs"]
mod software_gpu;
mod stride;
mod surfaces;
mod switches;
mod target;
mod target_list;
mod texture;
mod texture_coordinates;
mod texture_levels;
mod texture_matrix;
mod textured_shapes;
mod transformation;
mod two_threads;
