//! Compares our CPU with the recorded cases and counts the differences.

use crate::{
    console::{Outcome, run},
    reader::{Case, Group},
    state::name,
};
use std::fmt;

/// One line for each group.
pub struct Table(Vec<Line>);

struct Line {
    name: String,
    counts: Counts,
    examples: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Counts {
    equal: usize,
    different: usize,
    /// Our machine stops, because it does not emulate the instruction.
    stopped: usize,
}

impl Table {
    pub fn differences(&self) -> usize {
        self.0.iter().map(|line| line.counts.different).sum()
    }
}

impl fmt::Display for Table {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for Line {
            name,
            counts,
            examples,
        } in &self.0
        {
            let Counts {
                equal,
                different,
                stopped,
            } = counts;
            writeln!(
                f,
                "{name:16} {equal} equal, {different} different, {stopped} stopped"
            )?;
            for example in examples {
                writeln!(f, "    {example}")?;
            }
        }
        Ok(())
    }
}

pub fn compare(groups: &[Group]) -> Table {
    Table(groups.iter().map(compare_group).collect())
}

/// Each case with a difference has an example.
fn compare_group(group: &Group) -> Line {
    let mut counts = Counts::default();
    let mut examples = Vec::new();
    for (number, case) in group.cases.iter().enumerate() {
        let ours = match run(case) {
            Outcome::Stopped => {
                counts.stopped += 1;
                continue;
            }
            Outcome::Complete(ours) if ours == case.after => {
                counts.equal += 1;
                continue;
            }
            Outcome::Complete(ours) => differences(case, &ours),
            Outcome::Lost => "we did not get to the end".to_owned(),
        };
        counts.different += 1;
        examples.push(format!("case {number}, code {}: {ours}", code(case)));
    }
    Line {
        name: group.name.clone(),
        counts,
        examples,
    }
}

/// The instructions, without the empty words at the end.
fn code(case: &Case) -> String {
    let used = case.code.iter().rposition(|&word| word != 0);
    let words = &case.code[..used.map_or(0, |last| last + 1)];
    let words: Vec<_> = words.iter().map(|word| format!("{word:08x}")).collect();
    words.join(" ")
}

fn differences(case: &Case, ours: &[u32]) -> String {
    let places = (0..).zip(case.after.iter().zip(ours));
    let different = places.filter(|(_, (console, ours))| console != ours);
    let texts = different.map(|(place, (console, ours))| {
        format!("{} console {console:08x}, we {ours:08x}", name(place))
    });
    texts.collect::<Vec<_>>().join("; ")
}

#[test]
fn the_table_counts_equal_different_and_stopped_cases() {
    use crate::{
        console::case,
        state::{GENERAL, Kind},
    };
    // ori $2, $0, 7
    const LOAD_7: u32 = 0x3402_0007;
    let load = |result| case(Kind::Scalar, &[LOAD_7], &[(GENERAL.start, result)]);
    let table = compare(&[Group {
        name: "ori".to_owned(),
        kind: Kind::Scalar,
        cases: vec![
            load(7),
            load(8),
            case(Kind::Scalar, &[0x7000_003F], &[]),
            case(Kind::Scalar, &[0x0000_000C], &[]),
        ],
    }]);
    assert_eq!(table.differences(), 2);
    let expected = "\
ori              1 equal, 2 different, 1 stopped
    case 1, code 34020007: $2 console 00000008, we 00000007
    case 3, code 0000000c: we did not get to the end
";
    assert_eq!(table.to_string(), expected);
}
