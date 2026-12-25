//! The run of a configuration. See docs/hardware/vme.md#run

use super::{
    addresses::Generator,
    arithmetic::Accumulator,
    fields::DEVICE,
    memory::{BUFFER, GROUP, VmeMemory},
    program::{ELEMENTS, Element, Program},
};
use crate::fault::Fault;

/// The indexes of the inner, the middle and the outer loop.
type Turn = [u32; 3];

/// Runs all elements at the same time, one turn after the other.
pub(super) fn run(program: &Program, memory: &mut VmeMemory) -> Result<(), Fault> {
    let mut lanes = Vec::with_capacity(ELEMENTS);
    for index in 0..ELEMENTS {
        lanes.extend(Lane::new(program, index)?);
    }
    let first = lanes.first().ok_or(unsupported("a run with outputs", 0))?;
    let shape = first.output.generator.shape();
    if !lanes.iter().all(|lane| lane.has_shape(shape)) {
        let what = "different loops and an inner count of";
        return Err(unsupported(what, shape[0]));
    }
    let mut written = Written::default();
    for turn in turns(shape) {
        let mut results = [(0, 0); ELEMENTS];
        for (lane, result) in lanes.iter_mut().zip(&mut results) {
            *result = lane.turn(turn, memory, &written)?;
        }
        for &(address, value) in &results[..lanes.len()] {
            memory.set_word(address, value).ok_or(absent(address))?;
            written.add(address);
        }
    }
    Ok(())
}

fn turns([inner, middle, outer]: [u32; 3]) -> impl Iterator<Item = Turn> {
    let turns = (0..outer).flat_map(move |outer| (0..middle).map(move |middle| (middle, outer)));
    turns.flat_map(move |(middle, outer)| (0..inner).map(move |inner| [inner, middle, outer]))
}

/// One element with its inputs and its output.
struct Lane {
    element: Element,
    front: Option<Port>,
    back: Port,
    output: Port,
    accumulator: Accumulator,
}

impl Lane {
    /// Returns nothing for an element without an output.
    fn new(program: &Program, index: usize) -> Result<Option<Self>, Fault> {
        let element = program.elements[index];
        let Some(generator) = program.outputs[index] else {
            return Ok(None);
        };
        let output = Port::new(0, index, generator);
        let absent = |kind| unsupported(kind, index as u32);
        let back = program.backs[element.back].ok_or(absent("no back input for the element"))?;
        let front = if element.operation.has_front() {
            let front = program.fronts[element.front];
            Some(front.ok_or(absent("no front input for the element"))?)
        } else {
            None
        };
        if element.operation.accumulates() && !back.restarts {
            return Err(absent("an accumulator without a start in the element"));
        }
        Ok(Some(Self {
            element,
            front: front.map(|generator| Port::new(GROUP, element.front, generator)),
            back: Port::new(0, element.back, back),
            output,
            accumulator: Accumulator::default(),
        }))
    }

    fn has_shape(&self, shape: [u32; 3]) -> bool {
        let ports = [Some(&self.back), Some(&self.output), self.front.as_ref()];
        let mut ports = ports.into_iter().flatten();
        ports.all(|port| port.generator.shape() == shape)
    }

    /// The address and the value of the result.
    fn turn(
        &mut self,
        turn: Turn,
        memory: &VmeMemory,
        written: &Written,
    ) -> Result<(u32, u32), Fault> {
        let read = |port: &Port| {
            let address = port.address(turn)?;
            written.check(address)?;
            let word = memory.word(address).ok_or(absent(address))??;
            Ok(word.cast_signed())
        };
        let front = self.front.as_ref().map_or(Ok(0), read)?;
        let back = read(&self.back)?;
        if turn[0] == 0 {
            self.accumulator.clear();
        }
        let value = self.accumulator.turn(&self.element, front, back);
        Ok((self.output.address(turn)?, value.cast_unsigned()))
    }
}

/// A generator, and the address of the first word of its buffer.
struct Port {
    base: u32,
    generator: Generator,
}

impl Port {
    fn new(group: u32, buffer: usize, generator: Generator) -> Self {
        Self {
            base: group + BUFFER * buffer as u32,
            generator,
        }
    }

    fn address(&self, turn: Turn) -> Result<u32, Fault> {
        let address = self.generator.address(turn);
        if address < BUFFER {
            Ok(self.base + address)
        } else {
            Err(unsupported("an address after the buffer", address))
        }
    }
}

/// The words of the first group that this run already wrote. A read of such a word depends on
/// the delays of the VME, which we do not know.
struct Written(Vec<bool>);

impl Default for Written {
    fn default() -> Self {
        Self(vec![false; ELEMENTS * BUFFER as usize])
    }
}

impl Written {
    fn add(&mut self, address: u32) {
        if let Some(word) = self.0.get_mut(address as usize) {
            *word = true;
        }
    }

    fn check(&self, address: u32) -> Result<(), Fault> {
        match self.0.get(address as usize) {
            Some(true) => Err(unsupported("a read after a write of the word", address)),
            Some(false) | None => Ok(()),
        }
    }
}

fn absent(address: u32) -> Fault {
    unsupported("a word at the address", address)
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}
