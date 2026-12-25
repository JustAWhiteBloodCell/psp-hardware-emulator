//! The sectors of an image that the guest read. See docs/design.md#sectors-that-the-guest-read

use std::fmt;

/// One bit for each sector.
#[derive(Clone)]
pub struct ReadMap(Vec<u64>);

impl ReadMap {
    pub(crate) fn new(sectors: u32) -> Self {
        Self(vec![0; sectors.div_ceil(u64::BITS) as usize])
    }

    /// The sector must be in the image.
    pub(crate) fn mark(&mut self, sector: u32) {
        self.0[(sector / u64::BITS) as usize] |= 1 << (sector % u64::BITS);
    }

    /// The first and the last sector of each range.
    fn ranges(&self) -> Vec<(usize, usize)> {
        let bits = u64::BITS as usize;
        let mut ranges: Vec<(usize, usize)> = Vec::new();
        for (word, first) in self.0.iter().zip((0..).step_by(bits)) {
            for sector in (0..bits)
                .filter(|bit| word >> bit & 1 != 0)
                .map(|bit| first + bit)
            {
                match ranges.last_mut() {
                    Some((_, last)) if *last + 1 == sector => *last = sector,
                    _ => ranges.push((sector, sector)),
                }
            }
        }
        ranges
    }
}

/// Shows the ranges in their sequence, and not in the sequence of the reads.
impl fmt::Display for ReadMap {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ranges = self.ranges();
        if ranges.is_empty() {
            return formatter.write_str("no sector");
        }
        let texts: Vec<_> = ranges.iter().map(range_text).collect();
        write!(formatter, "the sectors {}", texts.join(", "))
    }
}

fn range_text(&(first, last): &(usize, usize)) -> String {
    if first == last {
        first.to_string()
    } else {
        format!("{first}-{last}")
    }
}
