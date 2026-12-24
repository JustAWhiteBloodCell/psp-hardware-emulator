//! Runs the calculations of a recording and counts the differences.

use crate::{
    reader::Section,
    vfpu_program::{CONDITION, get, run, set, set_control, single, vpfxd, vpfxs, vpfxt},
};
use psp_core::vfpu::{Action, Vfpu};
use std::fmt;

/// The recorder writes these numbers to each column of M200 before a calculation: 100 to 400.
const BEFORE: [u32; 4] = [0x42C8_0000, 0x4348_0000, 0x4396_0000, 0x43C8_0000];
const RESULT_MATRIX: u32 = 2;

/// One line for each section.
pub struct Table(Vec<Line>);

struct Line {
    name: String,
    instruction: u32,
    prefixes: [u32; 3],
    counts: Counts,
    example: Option<Example>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Counts {
    equal: usize,
    different: usize,
    /// Our machine stops, because it does not emulate the instruction.
    stopped: usize,
}

/// The first difference of a section.
struct Example {
    operands: Vec<u32>,
    console: Vec<u32>,
    ours: Vec<u32>,
}

impl Table {
    pub fn differences(&self) -> usize {
        self.0.iter().map(|line| line.counts.different).sum()
    }
}

impl fmt::Display for Table {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for line in &self.0 {
            let Counts {
                equal,
                different,
                stopped,
            } = line.counts;
            writeln!(
                f,
                "{:12} {:08x} prefixes {:05x?}: {equal} equal, {different} different, {stopped} stopped",
                line.name, line.instruction, line.prefixes
            )?;
            if let Some(example) = &line.example {
                writeln!(
                    f,
                    "    operands {}, console {}, we {}",
                    list(&example.operands),
                    list(&example.console),
                    list(&example.ours)
                )?;
            }
        }
        Ok(())
    }
}

fn list(words: &[u32]) -> String {
    let words: Vec<_> = words.iter().map(|word| format!("{word:08x}")).collect();
    words.join(" ")
}

pub fn compare(sections: &[Section]) -> Table {
    Table(sections.iter().map(compare_section).collect())
}

fn compare_section(section: &Section) -> Line {
    let mut counts = Counts::default();
    let mut example = None;
    for index in 0..section.count {
        let console = section.results(index);
        match calculate(section, index) {
            None => counts.stopped += 1,
            Some(ours) if ours == console => counts.equal += 1,
            Some(ours) => {
                counts.different += 1;
                example.get_or_insert_with(|| Example {
                    operands: section.operands(index)[..section.input_count].to_vec(),
                    console: console.to_vec(),
                    ours,
                });
            }
        }
    }
    Line {
        name: section.name.clone(),
        instruction: section.instruction,
        prefixes: section.prefixes,
        counts,
        example,
    }
}

/// Does the same steps as the recorder. Gives nothing if our machine stops.
fn calculate(section: &Section, index: usize) -> Option<Vec<u32>> {
    let mut vfpu = Vfpu::new();
    for (number, value) in (0..).zip(section.operands(index)) {
        set(&mut vfpu, register(number), value);
    }
    for column in 0..4 {
        for (row, value) in (0..).zip(BEFORE) {
            set(&mut vfpu, single(RESULT_MATRIX, column, row), value);
        }
    }
    set_control(&mut vfpu, CONDITION, section.condition);
    let [s, t, d] = section.prefixes;
    run(&mut vfpu, &[vpfxs(s), vpfxt(t), vpfxd(d)]);
    match vfpu.execute(section.instruction, 0) {
        Ok(Action::Continue) => {}
        Ok(action) => panic!("{} gave {action:?}", section.name),
        Err(_) => return None,
    }
    let first = RESULT_MATRIX * 16;
    let results = first..first + section.output_count as u32;
    Some(results.map(|n| get(&mut vfpu, register(n))).collect())
}

/// Each matrix has 16 registers, one column after the other.
fn register(number: u32) -> u32 {
    single(number / 16, number / 4 % 4, number % 4)
}

/// `vabs.s S200, S000` with the operands -1, 1 and -2.
#[cfg(test)]
fn absolute_values(instruction: u32, results: [u32; 3]) -> Section {
    Section {
        name: "vabs.s".to_owned(),
        instruction,
        operands: crate::reader::Operands::Stored(vec![0xBF80_0000, 0x3F80_0000, 0xC000_0000]),
        count: 3,
        input_count: 1,
        output_count: 1,
        prefixes: [0xE4, 0xE4, 0],
        condition: 0,
        results: results.to_vec(),
    }
}

#[test]
fn the_table_counts_equal_different_and_stopped_calculations() {
    const VABS: u32 = 0xD001_0008;
    // The number 11 in this group is not an instruction.
    const UNKNOWN: u32 = 0xD00B_0008;
    let table = compare(&[
        absolute_values(VABS, [0x3F80_0000, 0x3F80_0000, 0x4000_0000]),
        absolute_values(VABS, [0x3F80_0000, 7, 8]),
        absolute_values(UNKNOWN, [0; 3]),
    ]);
    let counts: Vec<_> = table.0.iter().map(|line| line.counts).collect();
    let counts_of = |equal, different, stopped| Counts {
        equal,
        different,
        stopped,
    };
    assert_eq!(
        counts,
        [counts_of(3, 0, 0), counts_of(1, 2, 0), counts_of(0, 0, 3)]
    );
    assert_eq!(table.differences(), 2);
    let text = table.to_string();
    assert!(
        text.contains("operands 3f800000, console 00000007, we 3f800000"),
        "{text}"
    );
}
