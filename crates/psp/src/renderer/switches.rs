//! Finds the settings of a draw. A setting that we do not know is a fault.

use super::pipeline::{DepthRule, Direction};
use psp_core::{
    fault::Fault,
    graphics_engine::{
        renderer::{Draw, Primitive, Shape},
        state::{Area, Blend, Comparison, State},
    },
    screen::PixelFormat,
};

/// This factor and all higher ones are the fixed color.
const FIXED_FACTOR: u32 = 10;

pub fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: "renderer",
        what,
        value,
    }
}

/// Clear mode ignores most of the switches. See docs/hardware/graphics-engine.md#clear-mode.
pub fn examine(draw: &Draw<'_>, state: &State) -> Result<(), Fault> {
    let is_line = matches!(
        primitive(draw, state),
        Primitive::Lines | Primitive::LineStrip
    );
    let is_smooth = has_smooth_lines(state);
    let unknown = [
        (
            is_smooth && !is_line,
            "smooth edges of a shape that is not a line",
        ),
        (
            is_smooth && state.texture().is_some(),
            "a smooth line with a texture",
        ),
    ];
    first_fault(&unknown)
}

pub fn has_smooth_lines(state: &State) -> bool {
    state.clear().is_none() && state.has_smooth_edges()
}

fn first_fault(unknown: &[(bool, &'static str)]) -> Result<(), Fault> {
    match unknown.iter().find(|(is_on, _)| *is_on) {
        Some((_, what)) => Err(unsupported(what, 1)),
        None => Ok(()),
    }
}

/// The parts of a surface that we do not know.
pub fn examine_surface(draw: &Draw<'_>, state: &State) -> Result<(), Fault> {
    let is_surface = matches!(draw.shape, Shape::Surface(_));
    let kind = state.vertex_type();
    let makes_coordinates = kind.is_through && kind.texture == 0 && state.texture().is_some();
    let patch = state.patch();
    let uses_old_colors = reads_old_colors(state) || adds_to_old_color(state);
    let unknown = [
        (
            is_surface && primitive(draw, state) == Primitive::Points && uses_old_colors,
            "the points of a surface with the old colors",
        ),
        (is_surface && patch.is_culled, "the culling of a surface"),
        (
            is_surface && makes_coordinates,
            "a surface in through mode that makes its texture coordinates",
        ),
    ];
    first_fault(&unknown)
}

/// See docs/hardware/graphics-engine.md#lines-and-points-of-a-surface
pub fn primitive(draw: &Draw<'_>, state: &State) -> Primitive {
    match draw.shape {
        Shape::Primitive(primitive) | Shape::Screen(primitive) => primitive,
        Shape::Surface(_) => match state.patch().primitive {
            0 => Primitive::Triangles,
            1 => Primitive::Lines,
            _ => Primitive::Points,
        },
    }
}

/// The parts of a pixel that the draw changes: red, green, blue and alpha.
pub fn writes(state: &State) -> [bool; 4] {
    let (color, alpha) = match state.clear() {
        Some(clear) => (clear.color, clear.alpha),
        // Only the stencil test changes alpha.
        None => (true, has_stencil_test(state)),
    };
    let mut writes = [color, color, color, alpha];
    for (write, kept) in writes.iter_mut().zip(state.write_mask().to_le_bytes()) {
        *write &= kept != 0xFF;
    }
    writes
}

pub fn has_stencil_test(state: &State) -> bool {
    state.clear().is_none() && state.stencil_test().is_some()
}

/// The shader needs the present pixel.
pub fn reads_old_colors(state: &State) -> bool {
    has_stencil_test(state)
        || keeps_single_bits(state)
        || state.clear().is_none()
            && (state.blend().is_some_and(|blend| blends_old_color(&blend))
                && !adds_to_old_color(state)
                || state.logic_operation().is_some_and(uses_old_bits))
}

/// The result is the new color + the full old color, so the GPU can add them without the shader.
/// See docs/design.md#old-colors
pub fn adds_to_old_color(state: &State) -> bool {
    let is_addition = |blend: Blend| {
        blend.operation == 0
            && !is_source_from_old(&blend)
            && blend.destination >= FIXED_FACTOR
            && blend.fixed_destination == 0xFF_FFFF
    };
    state.color_buffer().format == PixelFormat::Rgba8888
        && state.clear().is_none()
        && state.blend().is_some_and(is_addition)
        && state.logic_operation().is_none()
        && state.dither().is_none()
        && !has_stencil_test(state)
        && !keeps_single_bits(state)
}

pub fn keeps_single_bits(state: &State) -> bool {
    let is_part = |kept: u8| kept != 0 && kept != 0xFF;
    state.write_mask().to_le_bytes().into_iter().any(is_part)
}

fn is_source_from_old(blend: &Blend) -> bool {
    matches!(blend.source, 0 | 1 | 4 | 5 | 8 | 9)
}

/// The factors have no effect on the operations 3 to 5, and there are no operations 6 and 7.
fn blends_old_color(blend: &Blend) -> bool {
    let drops_old = blend.destination >= FIXED_FACTOR && blend.fixed_destination == 0;
    match blend.operation {
        0..=2 => is_source_from_old(blend) || !drops_old,
        operation => operation <= 5,
    }
}

/// All bits 0, the new color, its inverse and all bits 1 do not need the old color.
fn uses_old_bits(operation: u32) -> bool {
    !matches!(operation, 0 | 3 | 12 | 15)
}

/// The direction that the GE does not draw.
pub fn culling(primitive: Primitive, state: &State) -> Option<Direction> {
    let is_triangle = matches!(
        primitive,
        Primitive::Triangles | Primitive::TriangleStrip | Primitive::TriangleFan
    );
    if !is_triangle || state.clear().is_some() {
        return None;
    }
    state.culling().map(|order| match order {
        0 => Direction::Clockwise,
        _ => Direction::CounterClockwise,
    })
}

/// Returns nothing if the draw does not use the depth buffer.
pub fn depth(state: &State) -> Option<DepthRule> {
    let rule = |comparison, is_written| DepthRule {
        comparison,
        is_written,
    };
    if let Some(clear) = state.clear() {
        return clear.depth.then(|| rule(Comparison::Always, true));
    }
    let test = state.depth_test();
    test.map(|comparison| rule(comparison, state.writes_depth()))
}

/// Returns nothing if the area has no pixels.
pub fn drawing_area(state: &State) -> Result<Option<Area>, Fault> {
    let (scissor, region) = (state.scissor(), state.region());
    let area = Area {
        start: scissor.start,
        end: (
            scissor.end.0.min(region.end.0),
            scissor.end.1.min(region.end.1),
        ),
    };
    if area.start.0 > area.end.0 || area.start.1 > area.end.1 {
        return Ok(None);
    }
    let stride = state.color_buffer().stride;
    if stride == 0 {
        return Err(unsupported("the stride of the color buffer", stride));
    }
    // In the image, a color and its depth have the same place.
    let depth_stride = state.depth_buffer().stride;
    if area.end.0 >= stride && depth(state).is_some() && depth_stride != stride {
        let what = "a drawing area that is wider than the stride, with a different depth stride";
        return Err(unsupported(what, depth_stride));
    }
    Ok(Some(area))
}
