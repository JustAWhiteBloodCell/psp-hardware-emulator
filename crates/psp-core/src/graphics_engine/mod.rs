//! The graphics engine (GE). See docs/hardware/graphics-engine.md.

mod changes;
mod command;
mod copy;
mod drawing;
mod list;
mod morph;
mod number;
mod open_shape;
mod pixels;
pub mod renderer;
mod single_vertex;
pub mod state;
pub mod texture_memory;
mod vertex_layout;
mod vertex_number;
mod vertices;

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
    warning::Warning,
};
use drawing::Drawing;
use list::List;
use renderer::Renderer;
use state::State;

const SECTION: SectionId = SectionId {
    name: DEVICE,
    version: 3,
};

/// An old state does not have it.
const MATRIX_REGISTERS: SectionId = SectionId {
    name: "graphics engine matrix registers",
    version: 1,
};

const DEVICE: &str = "graphics engine";

const RESET: u32 = 0x000;
const UNKNOWN_004: u32 = 0x004;
const MEMORY_SIZE: u32 = 0x008;
const RUN: u32 = 0x100;
const LIST: u32 = 0x108;
const STALL: u32 = 0x10C;
const RETURN_1: u32 = 0x110;
const RETURN_2: u32 = 0x114;
const VERTICES: u32 = 0x118;
const INDICES: u32 = 0x11C;
const OFFSET: u32 = 0x120;
const OFFSET_1: u32 = 0x124;
const OFFSET_2: u32 = 0x128;
const GEOMETRY_CLOCK: u32 = 0x200;
const CAUSES_COPY: u32 = 0x300;
const CAUSES: u32 = 0x304;
const ENABLE: u32 = 0x308;
const DISABLE: u32 = 0x30C;
const ACKNOWLEDGE: u32 = 0x310;
const MEMORY_MODE: u32 = 0x400;

const MEMORY_KIB: u32 = 2048;
const MEMORY_MODE_2_MIB: u32 = 4;
const ALL_CAUSES: u32 = 0xF;
const INTERRUPT: u64 = 1 << 25;

/// What the engine does with new pixels while a list waits at the stall address.
/// See docs/hardware/graphics-engine.md#fast-stalls
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stalls {
    /// The memory gets the pixels at each stall.
    #[default]
    Exact,
    /// The renderer keeps the pixels until the list ends, stops or gives an interrupt.
    Fast,
}

#[derive(Default)]
pub struct GraphicsEngine {
    list: List,
    state: State,
    drawing: Drawing,
    stalls: Stalls,
    causes: u32,
    enabled: u32,
    geometry_clock: u32,
    memory_mode: u32,
}

impl GraphicsEngine {
    /// Without a renderer, a draw command is a fault.
    pub fn with_renderer(renderer: Box<dyn Renderer>) -> Self {
        Self {
            drawing: Drawing::new(renderer),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn with_stalls(self, stalls: Stalls) -> Self {
        Self { stalls, ..self }
    }

    /// The renderer must have no pixels that the memory does not have.
    pub(crate) fn lose_power(&mut self) {
        self.drawing.lose_power();
        *self = Self {
            drawing: std::mem::take(&mut self.drawing),
            stalls: self.stalls,
            ..Self::default()
        };
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    fn reset(&mut self, memory: &mut Memory) -> Result<(), Fault> {
        self.list.stop();
        self.causes = 0;
        self.enabled = 0;
        memory.uncover()?;
        self.release(memory)
    }

    /// A list takes no time. See docs/hardware/graphics-engine.md#emulation
    fn run(&mut self, memory: &mut Memory) -> Result<(), Fault> {
        memory.uncover()?;
        let result = self.list.run(&mut self.state, &mut self.drawing, memory);
        if self.stalls == Stalls::Fast && self.list.is_running() && result == Ok(0) {
            return Ok(());
        }
        // After a fault, a user can look at the pixels from before it.
        let released = self.release(memory);
        self.causes |= result?;
        released
    }

    /// With fast stalls, a list that waits can leave the memory open. Thus the memory must have the
    /// pixels of the lists before it.
    fn release(&mut self, memory: &mut Memory) -> Result<(), Fault> {
        match self.stalls {
            Stalls::Exact => self.drawing.pixels.release(memory),
            Stalls::Fast => self.drawing.pixels.write_back(memory)?,
        }
        Ok(())
    }

    /// The list registers that a program can read and write.
    fn list_register(&mut self, offset: u32) -> Option<&mut u32> {
        let [first, second] = &mut self.list.callers;
        Some(match offset {
            LIST => &mut self.list.address,
            STALL => &mut self.list.stall,
            RETURN_1 => &mut first.address,
            RETURN_2 => &mut second.address,
            VERTICES => &mut self.list.addresses.vertices,
            INDICES => &mut self.list.addresses.indices,
            OFFSET => &mut self.list.offset,
            OFFSET_1 => &mut first.offset,
            OFFSET_2 => &mut second.offset,
            _ => return None,
        })
    }

    fn write_list_register(
        &mut self,
        offset: u32,
        value: u32,
        memory: &mut Memory,
    ) -> Result<(), Fault> {
        let register = self
            .list_register(offset)
            .ok_or_else(|| unknown_register(offset))?;
        if matches!(offset, LIST | STALL) && !value.is_multiple_of(4) {
            return Err(unsupported("the list address", value));
        }
        *register = value;
        self.run(memory)
    }
}

impl Device for GraphicsEngine {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            RESET | UNKNOWN_004 => Ok(0),
            MEMORY_SIZE => Ok(MEMORY_KIB),
            RUN => Ok(self.list.control()),
            GEOMETRY_CLOCK => Ok(self.geometry_clock),
            CAUSES_COPY | CAUSES => Ok(self.causes),
            ENABLE => Ok(self.enabled),
            MEMORY_MODE => Ok(self.memory_mode),
            _ => self
                .list_register(offset)
                .copied()
                .or_else(|| self.state.register(offset))
                .ok_or_else(|| unknown_register(offset)),
        }
    }

    fn write(&mut self, offset: u32, value: u32, memory: &mut Memory) -> Result<(), Fault> {
        match (offset, value) {
            (RESET, 1) => self.reset(memory)?,
            (RESET, _) => return Err(unsupported("the reset value", value)),
            (RUN, _) => {
                self.list.set_control(value)?;
                self.run(memory)?;
            }
            (GEOMETRY_CLOCK, 0 | 1) => self.geometry_clock = value,
            (GEOMETRY_CLOCK, _) => return Err(unsupported("the geometry clock", value)),
            (ENABLE, 0..=ALL_CAUSES) => self.enabled |= value,
            (DISABLE, 0..=ALL_CAUSES) => self.enabled &= !value,
            (ACKNOWLEDGE, 0..=ALL_CAUSES) => self.causes &= !value,
            (ENABLE | DISABLE | ACKNOWLEDGE, _) => {
                return Err(unsupported("the interrupt cause", value));
            }
            (MEMORY_MODE, MEMORY_MODE_2_MIB) => self.memory_mode = value,
            (MEMORY_MODE, _) => return Err(unsupported("the memory mode", value)),
            _ => return self.write_list_register(offset, value, memory),
        }
        Ok(())
    }

    fn warnings(&self) -> Vec<Warning> {
        self.drawing.warnings().to_vec()
    }

    fn interrupts(&self) -> u64 {
        if self.causes & self.enabled != 0 {
            INTERRUPT
        } else {
            0
        }
    }

    fn write_back(&mut self, memory: &mut Memory) -> Result<(), Fault> {
        memory.uncover()?;
        self.drawing.pixels.write_back(memory)
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let Self {
            list,
            state,
            drawing,
            // An option of the program.
            stalls: _,
            causes,
            enabled,
            geometry_clock,
            memory_mode,
        } = self;
        file.section(SECTION, |section| {
            section.value(list)?;
            section.value(state)?;
            section.value(drawing)?;
            section.value(causes)?;
            section.value(enabled)?;
            section.value(geometry_clock)?;
            section.value(memory_mode)
        })?;
        if file.is_without(MATRIX_REGISTERS) {
            state.show_matrices();
            return Ok(());
        }
        file.section(MATRIX_REGISTERS, |section| {
            state.state_of_matrix_registers(section)
        })
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}
