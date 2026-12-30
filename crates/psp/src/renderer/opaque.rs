//! Finds the draws that cover the old colors, so they need no copy. See docs/design.md#old-colors

use super::switches;
use psp_core::graphics_engine::{
    renderer::{Draw, Shape},
    state::{Blend, State, Texture},
};

const SOURCE_ALPHA: u32 = 2;
const INVERSE_SOURCE_ALPHA: u32 = 3;
/// The bit of the material for the ambient color.
const AMBIENT: u32 = 1;
/// The effect of a texture that keeps the alpha of the vertices.
const DECAL: u32 = 1;

/// Tells if the shader needs the present pixels. Only the back knows the texels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OldColors {
    NotNecessary,
    /// Necessary if a texel has an alpha below 255.
    WithTransparentTexel,
    Necessary,
}

impl OldColors {
    pub fn new(draw: &Draw<'_>, state: &State) -> Self {
        if !switches::reads_old_colors(state) {
            Self::NotNecessary
        } else if !has_usual_blending(state) || !has_opaque_vertices(draw, state) {
            Self::Necessary
        } else if state.texture().is_some_and(uses_alpha) {
            Self::WithTransparentTexel
        } else {
            Self::NotNecessary
        }
    }

    pub fn are_necessary(self, has_opaque_texture: bool) -> bool {
        match self {
            Self::NotNecessary => false,
            Self::WithTransparentTexel => !has_opaque_texture,
            Self::Necessary => true,
        }
    }
}

/// With an alpha of 255, this blending gives exactly the new color, and nothing else needs the old
/// one.
fn has_usual_blending(state: &State) -> bool {
    let is_usual = |blend: Blend| {
        blend.operation == 0
            && blend.source == SOURCE_ALPHA
            && blend.destination == INVERSE_SOURCE_ALPHA
    };
    state.blend().is_some_and(is_usual)
        && !switches::has_stencil_test(state)
        && !switches::keeps_single_bits(state)
        && state.logic_operation().is_none()
        && !switches::has_smooth_lines(state)
}

/// The alpha after the light. Only the ambient color of the material has an alpha.
fn has_opaque_vertices(draw: &Draw<'_>, state: &State) -> bool {
    let is_opaque = |color: u32| color >> 24 == 0xFF;
    // We did not examine the colors between the points of a surface.
    if matches!(draw.shape, Shape::Surface(_)) {
        return false;
    }
    let is_model = matches!(draw.shape, Shape::Primitive(_)) && !state.vertex_type().is_through;
    if is_model && state.is_lighting_on() {
        let material = state.material();
        if !is_opaque(state.ambient_light()) {
            return false;
        }
        if material.vertex_colors & AMBIENT == 0 {
            return is_opaque(material.ambient);
        }
    }
    draw.vertices.iter().all(|vertex| vertex.color[3] == 0xFF)
}

fn uses_alpha(texture: Texture) -> bool {
    texture.uses_alpha && texture.effect != DECAL
}
