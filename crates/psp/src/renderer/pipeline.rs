//! The programs and fixed settings of the GPU for a draw.

use super::Error;
use psp_core::graphics_engine::state::Comparison;
use sdl3::{
    gpu::{
        BlendFactor, BlendOp, ColorComponentFlags, ColorTargetBlendState, ColorTargetDescription,
        CompareOp, CullMode, DepthStencilState, Device, FrontFace, GraphicsPipeline,
        GraphicsPipelineTargetInfo, PrimitiveType, RasterizerState, Shader, ShaderFormat,
        ShaderStage, TextureFormat,
    },
    sys::gpu::SDL_GPUColorComponentFlags,
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

/// The settings that need a different pipeline.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    /// Red, green, blue and alpha.
    pub writes: [bool; 4],
    pub culling: Option<Direction>,
    /// Nothing if the draw does not use the depth buffer.
    pub depth: Option<DepthRule>,
    /// The GPU adds the color of the shader to the present color.
    pub adds_colors: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct DepthRule {
    pub comparison: Comparison,
    pub is_written: bool,
}

/// The direction of the corners on the screen.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Clockwise,
    CounterClockwise,
}

/// Renderers of one device can share them: a clone uses the same pipelines. The last owner releases
/// them. See docs/design.md#shared-pipelines
#[derive(Clone)]
pub struct Pipelines {
    vertex: Shader,
    pixel: Shader,
    made: Rc<RefCell<HashMap<Key, GraphicsPipeline>>>,
}

impl Pipelines {
    pub fn new(device: &Device) -> Result<Self, Error> {
        let vertex = include_bytes!("../../shaders/shape.vert.spv");
        let pixel = include_bytes!("../../shaders/pixel.frag.spv");
        Ok(Self {
            vertex: shader(device, vertex, ShaderStage::Vertex)?,
            pixel: shader(device, pixel, ShaderStage::Fragment)?,
            made: Rc::default(),
        })
    }

    /// The number of pipelines of all renderers that share them.
    pub fn count(&self) -> usize {
        self.made.borrow().len()
    }

    /// Makes the pipeline at its first use.
    pub fn get(&self, device: &Device, key: Key) -> Result<GraphicsPipeline, Error> {
        if let Some(pipeline) = self.made.borrow().get(&key) {
            return Ok(pipeline.clone());
        }
        let pipeline = self.make(device, key)?;
        self.made.borrow_mut().insert(key, pipeline.clone());
        Ok(pipeline)
    }

    fn make(&self, device: &Device, key: Key) -> Result<GraphicsPipeline, Error> {
        let target = ColorTargetDescription::new()
            .with_format(TextureFormat::R8g8b8a8Unorm)
            .with_blend_state(blend_state(key));
        let pipeline = device
            .create_graphics_pipeline()
            .with_vertex_shader(&self.vertex)
            .with_fragment_shader(&self.pixel)
            .with_primitive_type(PrimitiveType::TriangleList)
            .with_rasterizer_state(
                RasterizerState::new()
                    .with_front_face(FrontFace::Clockwise)
                    .with_cull_mode(cull_mode(key.culling)),
            )
            .with_depth_stencil_state(depth_state(key.depth))
            .with_target_info(target_info(&[target], key.depth))
            .build()?;
        Ok(pipeline)
    }
}

/// The vertex shader reads the vertices from a buffer. The pixel shader has two images and four blocks
/// of settings.
fn shader(device: &Device, code: &[u8], stage: ShaderStage) -> Result<Shader, Error> {
    let (buffers, images, settings) = match stage {
        ShaderStage::Vertex => (1, 0, 0),
        ShaderStage::Fragment => (0, 2, 4),
    };
    let shader = device
        .create_shader()
        .with_code(ShaderFormat::SPIRV, code, stage)
        .with_entrypoint(c"main")
        .with_storage_buffers(buffers)
        .with_samplers(images)
        .with_uniform_buffers(settings)
        .build()?;
    Ok(shader)
}

/// Alpha does not change, because `writes` does not have it when the GPU adds the colors.
fn blend_state(key: Key) -> ColorTargetBlendState {
    ColorTargetBlendState::new()
        .with_enable_color_write_mask(true)
        .with_color_write_mask(components(key.writes))
        .with_enable_blend(key.adds_colors)
        .with_color_blend_op(BlendOp::Add)
        .with_src_color_blendfactor(BlendFactor::One)
        .with_dst_color_blendfactor(BlendFactor::One)
        .with_alpha_blend_op(BlendOp::Add)
        .with_src_alpha_blendfactor(BlendFactor::One)
        .with_dst_alpha_blendfactor(BlendFactor::Zero)
}

fn components(writes: [bool; 4]) -> ColorComponentFlags {
    let all = [
        ColorComponentFlags::R,
        ColorComponentFlags::G,
        ColorComponentFlags::B,
        ColorComponentFlags::A,
    ];
    let none = ColorComponentFlags(SDL_GPUColorComponentFlags(0));
    let selected = all.into_iter().zip(writes).filter(|(_, write)| *write);
    selected.fold(none, |flags, (flag, _)| flags | flag)
}

fn depth_state(rule: Option<DepthRule>) -> DepthStencilState {
    match rule {
        None => DepthStencilState::new(),
        Some(rule) => DepthStencilState::new()
            .with_enable_depth_test(true)
            .with_compare_op(compare_op(rule.comparison))
            .with_enable_depth_write(rule.is_written),
    }
}

fn compare_op(comparison: Comparison) -> CompareOp {
    match comparison {
        Comparison::Never => CompareOp::Never,
        Comparison::Always => CompareOp::Always,
        Comparison::Equal => CompareOp::Equal,
        Comparison::NotEqual => CompareOp::NotEqual,
        Comparison::Less => CompareOp::Less,
        Comparison::LessOrEqual => CompareOp::LessOrEqual,
        Comparison::Greater => CompareOp::Greater,
        Comparison::GreaterOrEqual => CompareOp::GreaterOrEqual,
    }
}

fn target_info(
    colors: &[ColorTargetDescription],
    depth: Option<DepthRule>,
) -> GraphicsPipelineTargetInfo<'_> {
    let info = GraphicsPipelineTargetInfo::new().with_color_target_descriptions(colors);
    match depth {
        None => info,
        Some(_) => info
            .with_has_depth_stencil_target(true)
            .with_depth_stencil_format(TextureFormat::D16Unorm),
    }
}

/// The front of a triangle is clockwise.
fn cull_mode(culling: Option<Direction>) -> CullMode {
    match culling {
        None => CullMode::None,
        Some(Direction::Clockwise) => CullMode::Front,
        Some(Direction::CounterClockwise) => CullMode::Back,
    }
}
