//! The run of a configuration with loops. See docs/hardware/vme.md#run

use super::{
    addresses::Generator,
    arithmetic::{Accumulator, join},
    element::{Element, Operation, Source},
    fields::{DEVICE, ELEMENTS},
    memory::{BUFFER, GROUP, VmeMemory},
    program::Loops,
    sums::Terms,
};
use crate::fault::Fault;

/// Runs all elements at the same time, one turn after the other.
pub(super) fn run(loops: &Loops, memory: &mut VmeMemory) -> Result<(), Fault> {
    let outputs = Output::all(loops);
    let mut lanes = Vec::with_capacity(ELEMENTS);
    for index in 0..ELEMENTS {
        if outputs.iter().any(|output| output.terms[index] != 0) {
            lanes.push((index, Lane::new(loops, index)?));
        }
    }
    let mut written = Written::default();
    for turn in 0..turns(&lanes, &outputs)? {
        let mut results = [0; ELEMENTS];
        for (index, lane) in &mut lanes {
            results[*index] = lane.turn(turn, memory, &written)?;
        }
        for output in &outputs {
            let address = output.port.address(turn)?;
            memory.set_number(address, join(output.terms, results))?;
            written.add(address, turn);
        }
    }
    Ok(())
}

/// The number of turns, which must be the same for all inputs and outputs.
fn turns(lanes: &[(usize, Lane)], outputs: &[Output]) -> Result<u32, Fault> {
    let first = outputs
        .first()
        .ok_or(unsupported("a run with outputs", 0))?;
    let turns = first.port.generator.turns();
    let inputs = lanes.iter().flat_map(|(_, lane)| lane.ports());
    let mut ports = inputs.chain(outputs.iter().map(|output| &output.port));
    if ports.all(|port| port.generator.turns() == turns) {
        Ok(turns)
    } else {
        Err(unsupported("a different number of turns than", turns))
    }
}

struct Output {
    port: Port,
    terms: Terms,
}

impl Output {
    fn all(loops: &Loops) -> Vec<Self> {
        let outputs = loops.outputs.iter().enumerate();
        let outputs = outputs.filter_map(|(buffer, generator)| {
            Some(Self {
                port: Port::new(0, buffer, (*generator)?),
                terms: loops.sums.terms[buffer],
            })
        });
        outputs.collect()
    }
}

/// One element with its inputs.
struct Lane {
    element: Element,
    front: Option<Port>,
    back: Port,
    accumulator: Accumulator,
}

impl Lane {
    fn new(loops: &Loops, index: usize) -> Result<Self, Fault> {
        let element = loops.elements[index];
        let absent = |kind| unsupported(kind, index as u32);
        if element.operation == Operation::Nothing {
            return Err(absent("an output of an element without an operation"));
        }
        let port = |source, what| Port::of(loops, source).ok_or(absent(what));
        let back = port(Source::Back(element.back), "no back input for the element")?;
        let front = element.front;
        let front = front.map(|source| port(source, "no front input for the element"));
        if element.operation.accumulates() && back.generator.sum.is_none() {
            return Err(absent("an accumulator without a start in the element"));
        }
        Ok(Self {
            element,
            front: front.transpose()?,
            back,
            accumulator: Accumulator::default(),
        })
    }

    fn ports(&self) -> impl Iterator<Item = &Port> {
        self.front.iter().chain([&self.back])
    }

    fn turn(&mut self, turn: u32, memory: &VmeMemory, written: &Written) -> Result<i32, Fault> {
        let read = |port: &Port| {
            let address = port.address(turn)?;
            written.check(address, turn)?;
            memory.number(address)
        };
        let front = self.front.as_ref().map_or(Ok(0), read)?;
        let back = read(&self.back)?;
        let sum = self.back.generator.sum;
        if sum.is_none_or(|sum| turn.is_multiple_of(sum)) {
            self.accumulator.clear();
        }
        Ok(self.accumulator.turn(&self.element, front, back))
    }
}

/// A generator, and the address of the first word of its buffer.
struct Port {
    base: u32,
    generator: Generator,
}

impl Port {
    /// Returns nothing if the generator of the buffer has no work.
    fn of(loops: &Loops, source: Source) -> Option<Self> {
        let (group, buffer, generators) = match source {
            Source::Front(buffer) => (GROUP, buffer, &loops.fronts),
            Source::Back(buffer) => (0, buffer, &loops.backs),
        };
        Some(Self::new(group, buffer, generators[buffer]?))
    }

    fn new(group: u32, buffer: usize, generator: Generator) -> Self {
        Self {
            base: group + BUFFER * buffer as u32,
            generator,
        }
    }

    fn address(&self, turn: u32) -> Result<u32, Fault> {
        let address = self.generator.address(turn);
        if address < BUFFER {
            Ok(self.base + address)
        } else {
            Err(unsupported("an address after the buffer", address))
        }
    }
}

/// The smallest number of turns between a write and a read of the same word that the program uses.
/// We do not know the delays of the VME, so an earlier read is a fault.
const DELAY: u32 = 5;

/// The last turn, plus 1, that wrote each word of the first group.
struct Written(Vec<u32>);

impl Default for Written {
    fn default() -> Self {
        Self(vec![0; ELEMENTS * BUFFER as usize])
    }
}

impl Written {
    fn add(&mut self, address: u32, turn: u32) {
        if let Some(last) = self.0.get_mut(address as usize) {
            *last = turn + 1;
        }
    }

    fn check(&self, address: u32, turn: u32) -> Result<(), Fault> {
        match self.0.get(address as usize) {
            Some(&last @ 1..) if turn + 1 < last + DELAY => {
                let what = "an early read after a write of the word";
                Err(unsupported(what, address))
            }
            Some(_) | None => Ok(()),
        }
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}
