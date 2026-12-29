//! The run of a configuration with loops. See docs/hardware/vme.md#run

use super::{
    arithmetic::join,
    fields::ELEMENTS,
    lanes::Lanes,
    memory::VmeMemory,
    port::{Port, Written, unsupported},
    program::Loops,
    sums::Terms,
};
use crate::fault::Fault;

/// Runs all elements at the same time, one turn after the other.
pub(super) fn run(loops: &Loops, memory: &mut VmeMemory) -> Result<(), Fault> {
    let mut lanes = Lanes::default();
    let outputs = Output::all(loops, &mut lanes)?;
    let mut written = Written::new(lanes.latest_start());
    for turn in 0..turns(&lanes, &outputs)? {
        let results = lanes.turn(turn, memory, &written)?;
        for output in &outputs {
            let address = output.port.address(turn)?;
            memory.set_number(address, join(output.terms, &results))?;
            written.add(address, turn);
        }
    }
    Ok(())
}

/// The number of turns, which must be the same for all inputs and outputs.
fn turns(lanes: &Lanes, outputs: &[Output]) -> Result<u32, Fault> {
    let first = outputs
        .first()
        .ok_or(unsupported("a run with outputs", 0))?;
    let turns = first.port.generator.turns();
    let mut ports = lanes
        .ports()
        .chain(outputs.iter().map(|output| &output.port));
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
    /// Also adds the elements that the outputs need.
    fn all(loops: &Loops, lanes: &mut Lanes) -> Result<Vec<Self>, Fault> {
        let mut outputs = Vec::with_capacity(ELEMENTS);
        for (buffer, generator) in loops.outputs.iter().enumerate() {
            let Some(generator) = *generator else {
                continue;
            };
            let terms = loops.sums.terms[buffer];
            let mut start = 0;
            for (index, _) in terms.iter().enumerate().filter(|(_, term)| **term != 0) {
                start = lanes.add(loops, index)?;
                generator.check_data(start.saturating_add(loops.sums.data[buffer]))?;
            }
            // This is also the check of an output without an element.
            generator.check_data(start.saturating_add(loops.sums.data[buffer]))?;
            outputs.push(Self {
                port: Port::output(buffer, generator),
                terms,
            });
        }
        Ok(outputs)
    }
}
