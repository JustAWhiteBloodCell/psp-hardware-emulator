//! The elements of a run, and the chains that they make. See docs/hardware/vme.md#chains

use super::{
    arithmetic::Accumulator,
    element::{Element, Operation, Source},
    fields::ALL_ELEMENTS,
    memory::VmeMemory,
    port::{Port, Written, unsupported},
    program::Loops,
};
use crate::fault::Fault;

/// The number of cycles from the inputs of an element to its result.
const CYCLES: u32 = 3;

/// The elements that the outputs need. Each one comes after the elements whose results it reads.
#[derive(Default)]
pub(super) struct Lanes {
    list: Vec<(usize, Lane)>,
    visits: [Visit; ALL_ELEMENTS],
}

#[derive(Clone, Copy, Default)]
enum Visit {
    #[default]
    New,
    Open,
    /// The cycle in which the element reads its inputs.
    Done(u32),
}

impl Lanes {
    /// Adds the element and all elements that it needs. Returns the cycle of its inputs.
    pub(super) fn add(&mut self, loops: &Loops, index: usize) -> Result<u32, Fault> {
        match self.visits[index] {
            Visit::Done(start) => return Ok(start),
            Visit::Open => {
                let what = "a chain that needs the result of its own element";
                return Err(unsupported(what, index as u32));
            }
            Visit::New => self.visits[index] = Visit::Open,
        }
        let start = self.start(loops, index)?;
        self.list.push((index, Lane::new(loops, index, start)?));
        self.visits[index] = Visit::Done(start);
        Ok(start)
    }

    /// The first element of a chain starts in cycle 0.
    fn start(&mut self, loops: &Loops, index: usize) -> Result<u32, Fault> {
        let element = &loops.elements[index];
        let mut start = None;
        for source in [Some(element.back), element.front].into_iter().flatten() {
            let Source::Element(other) = source else {
                continue;
            };
            let ready = self.add(loops, other)? + CYCLES;
            if start.is_some_and(|start| start != ready) {
                let what = "two results from different cycles for the element";
                return Err(unsupported(what, index as u32));
            }
            start = Some(ready);
        }
        Ok(start.unwrap_or(0))
    }

    pub(super) fn latest_start(&self) -> u32 {
        let starts = self.visits.iter().map(|visit| match visit {
            Visit::Done(start) => *start,
            Visit::New | Visit::Open => 0,
        });
        starts.max().unwrap_or(0)
    }

    pub(super) fn ports(&self) -> impl Iterator<Item = &Port> {
        self.list.iter().flat_map(|(_, lane)| lane.ports())
    }

    /// The results of all elements in one turn.
    pub(super) fn turn(
        &mut self,
        turn: u32,
        memory: &VmeMemory,
        written: &Written,
    ) -> Result<[i32; ALL_ELEMENTS], Fault> {
        let mut results = [0; ALL_ELEMENTS];
        for (index, lane) in &mut self.list {
            let read = |input: &Input| match input {
                Input::Result(index) => Ok(results[*index]),
                Input::Port(port) => {
                    let address = port.address(turn)?;
                    written.check(address, turn)?;
                    memory.number(address)
                }
            };
            let front = lane.front.as_ref().map_or(Ok(0), read)?;
            let back = read(&lane.back)?;
            results[*index] = lane.turn(turn, front, back)?;
        }
        Ok(results)
    }
}

enum Input {
    Port(Port),
    /// The number of the element.
    Result(usize),
}

impl Input {
    fn port(&self) -> Option<&Port> {
        match self {
            Self::Port(port) => Some(port),
            Self::Result(_) => None,
        }
    }
}

/// One element with its inputs.
struct Lane {
    element: Element,
    front: Option<Input>,
    back: Input,
    accumulator: Accumulator,
}

impl Lane {
    fn new(loops: &Loops, index: usize, start: u32) -> Result<Self, Fault> {
        let element = loops.elements[index];
        let absent = |kind| unsupported(kind, index as u32);
        if element.operation == Operation::Nothing {
            return Err(absent("an output of an element without an operation"));
        }
        let input = |source, what| {
            if let Source::Element(other) = source {
                return Ok(Input::Result(other));
            }
            let port = Port::input(loops, source).ok_or(absent(what))?;
            port.generator.check_data(start)?;
            Ok(Input::Port(port))
        };
        let lane = Self {
            element,
            front: element
                .front
                .map(|source| input(source, "no front input for the element"))
                .transpose()?,
            back: input(element.back, "no back input for the element")?,
            accumulator: Accumulator::default(),
        };
        if element.operation.accumulates() && lane.sum().is_none() {
            return Err(absent("an accumulator without a start in the element"));
        }
        Ok(lane)
    }

    fn ports(&self) -> impl Iterator<Item = &Port> {
        let inputs = self.front.iter().chain([&self.back]);
        inputs.filter_map(Input::port)
    }

    /// The number of turns in one sum.
    fn sum(&self) -> Option<u32> {
        self.back.port()?.generator.sum
    }

    fn turn(&mut self, turn: u32, front: i32, back: i32) -> Result<i32, Fault> {
        if self.sum().is_none_or(|sum| turn.is_multiple_of(sum)) {
            self.accumulator.clear();
        }
        self.accumulator.turn(&self.element, front, back)
    }
}
