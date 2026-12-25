//! The run of a configuration with loops. See docs/hardware/vme.md#run

use super::{
    addresses::Generator,
    arithmetic::{Accumulator, join},
    element::{Element, Operation},
    fields::{DEVICE, ELEMENTS},
    memory::{BUFFER, GROUP, VmeMemory},
    program::Loops,
    sums::Terms,
};
use crate::fault::Fault;

/// The indexes of the inner, the middle and the outer loop.
type Turn = [u32; 3];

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
    for turn in turns(shape(&lanes, &outputs)?) {
        let mut results = [0; ELEMENTS];
        for (index, lane) in &mut lanes {
            results[*index] = lane.turn(turn, memory, &written)?;
        }
        for output in &outputs {
            let address = output.port.address(turn)?;
            memory.set_number(address, join(output.terms, results))?;
            written.add(address);
        }
    }
    Ok(())
}

/// The counts of the loops, which must be the same for all inputs and outputs.
fn shape(lanes: &[(usize, Lane)], outputs: &[Output]) -> Result<[u32; 3], Fault> {
    let first = outputs
        .first()
        .ok_or(unsupported("a run with outputs", 0))?;
    let shape = first.port.generator.shape();
    let inputs = lanes.iter().flat_map(|(_, lane)| lane.ports());
    let mut ports = inputs.chain(outputs.iter().map(|output| &output.port));
    if ports.all(|port| port.generator.shape() == shape) {
        Ok(shape)
    } else {
        let what = "different loops and an inner count of";
        Err(unsupported(what, shape[0]))
    }
}

fn turns([inner, middle, outer]: [u32; 3]) -> impl Iterator<Item = Turn> {
    let turns = (0..outer).flat_map(move |outer| (0..middle).map(move |middle| (middle, outer)));
    turns.flat_map(move |(middle, outer)| (0..inner).map(move |inner| [inner, middle, outer]))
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
                terms: loops.sums.terms(buffer),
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
        let back = loops.backs[element.back].ok_or(absent("no back input for the element"))?;
        let front = if element.operation.has_front() {
            let front = loops.fronts[element.front];
            Some(front.ok_or(absent("no front input for the element"))?)
        } else {
            None
        };
        if element.operation.accumulates() && !back.restarts {
            return Err(absent("an accumulator without a start in the element"));
        }
        Ok(Self {
            element,
            front: front.map(|generator| Port::new(GROUP, element.front, generator)),
            back: Port::new(0, element.back, back),
            accumulator: Accumulator::default(),
        })
    }

    fn ports(&self) -> impl Iterator<Item = &Port> {
        self.front.iter().chain([&self.back])
    }

    fn turn(&mut self, turn: Turn, memory: &VmeMemory, written: &Written) -> Result<i32, Fault> {
        let read = |port: &Port| {
            let address = port.address(turn)?;
            written.check(address)?;
            memory.number(address)
        };
        let front = self.front.as_ref().map_or(Ok(0), read)?;
        let back = read(&self.back)?;
        if turn[0] == 0 {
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

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}
