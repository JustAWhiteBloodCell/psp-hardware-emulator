//! The vertex and the switches of the commands `0xF0` to `0xF9`.

use super::State;
use crate::graphics_engine::{
    command,
    renderer::{Effects, Vertex},
};

/// The bits of command `0xF7`, and the commands that they replace.
const SWITCHES: [(u32, u8); 6] = [
    (18, command::SMOOTH_SHADING),
    (19, command::CULLING_ON),
    (20, command::CULLING_ORDER),
    (21, command::TEXTURE_ON),
    (22, command::FOG_ON),
    (23, command::DITHER_ON),
];
/// Through mode subtracts this number from X and Y.
const THROUGH_OFFSET: f32 = 2048.0;

impl State {
    /// All parts of the single vertex are 0.
    pub fn has_empty_single_vertex(&self) -> bool {
        (command::VERTEX_X..=command::VERTEX_SECOND_COLOR).all(|number| self.argument(number) == 0)
    }

    /// The position has screen coordinates, and U and V are 1 at the end of the texture.
    pub(in crate::graphics_engine) fn single_vertex(&self) -> Vertex {
        let is_through = self.vertex_type().is_through;
        let (left, top) = if is_through {
            (THROUGH_OFFSET, THROUGH_OFFSET)
        } else {
            self.screen_offset()
        };
        let number = |command| f32::from(self.argument(command) as u16);
        let color = |command| self.argument(command).to_le_bytes();
        let [red, green, blue, _] = color(command::VERTEX_COLOR);
        let [alpha, ..] = color(command::DRAW_VERTEX);
        let [fog, ..] = color(command::VERTEX_FOG);
        let mut second_color = [0; 3];
        if self.has_separate_specular() && !is_through {
            second_color.copy_from_slice(&color(command::VERTEX_SECOND_COLOR)[..3]);
        }
        Vertex {
            position: [
                number(command::VERTEX_X) / 16.0 - left,
                number(command::VERTEX_X + 1) / 16.0 - top,
                number(command::VERTEX_X + 2),
            ],
            texture: self.floats(command::VERTEX_U),
            color: [red, green, blue, alpha],
            effects: Effects { second_color, fog },
            ..Vertex::default()
        }
    }

    /// The bits of a float.
    pub(in crate::graphics_engine) fn single_vertex_q(&self) -> u32 {
        self.argument(command::VERTEX_U + 2) << 8
    }

    /// The usual commands of these switches have no effect on a single vertex.
    pub(in crate::graphics_engine) fn with_switches(&self, switches: u32) -> Self {
        let mut state = self.clone();
        for (bit, number) in SWITCHES {
            state.commands[usize::from(number)] = u32::from(number) << 24 | switches >> bit & 1;
        }
        state.commands[usize::from(command::SMOOTH_EDGES_ON)] =
            u32::from(command::SMOOTH_EDGES_ON) << 24;
        state
    }
}
