//! Finds the settings of a draw. A setting that we do not know is a fault.

use super::pipeline::{DepthRule, Direction};
use psp_core::{
    fault::Fault,
    graphics_engine::{
        renderer::Primitive,
        state::{Area, Comparison, State, Test},
    },
};

pub fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: "renderer",
        what,
        value,
    }
}

/// Clear mode ignores most of the switches. See docs/hardware/graphics-engine.md#clear-mode.
pub fn examine(state: &State) -> Result<(), Fault> {
    let is_active = |test: Option<Test>| {
        test.is_some_and(|test| !matches!(test.comparison, Comparison::Always))
    };
    let is_drawing = state.clear().is_none();
    let unknown = [
        (state.dither().is_some(), "dithering"),
        (is_drawing && state.blend().is_some(), "blending"),
        (
            is_drawing && is_active(state.alpha_test()),
            "the alpha test",
        ),
        (
            is_drawing && is_active(state.color_test()),
            "the color test",
        ),
        (
            is_drawing && state.stencil_test().is_some(),
            "the stencil test",
        ),
        (
            is_drawing && state.logic_operation().is_some(),
            "logic operations",
        ),
        (is_drawing && state.has_smooth_edges(), "smooth edges"),
    ];
    match unknown.into_iter().find(|(is_on, _)| *is_on) {
        Some((_, what)) => Err(unsupported(what, 1)),
        None => Ok(()),
    }
}

/// The parts of a pixel that the draw changes: red, green, blue and alpha.
pub fn writes(state: &State) -> Result<[bool; 4], Fault> {
    let (color, alpha) = match state.clear() {
        Some(clear) => (clear.color, clear.alpha),
        // Only the stencil test changes alpha.
        None => (true, false),
    };
    let mut writes = [color, color, color, alpha];
    let mask = state.write_mask();
    for (write, mask_byte) in writes.iter_mut().zip(mask.to_le_bytes()) {
        match mask_byte {
            0 => {}
            0xFF => *write = false,
            _ => return Err(unsupported("a part of a color in the write mask", mask)),
        }
    }
    Ok(writes)
}

/// The direction that the GE does not draw.
pub fn culling(primitive: Primitive, state: &State) -> Option<Direction> {
    if primitive == Primitive::Rectangles || state.clear().is_some() {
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
    if area.end.0 >= stride {
        return Err(unsupported(
            "a drawing area that is wider than the stride",
            stride,
        ));
    }
    Ok(Some(area))
}
