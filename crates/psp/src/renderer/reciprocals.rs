//! The table of 1 / Q for the pixel shader. A constant in the shader needs more time for each pixel.
//! See docs/hardware/graphics-engine.md#division-by-w

/// The only copy of the numbers.
const SOURCE: &str = include_str!("../../shaders/reciprocal.glsl");
const LINES: usize = 64;

/// Each line has two of the 128 pairs, because the shader starts each line at a multiple of 16 bytes.
pub type Table = [[i32; 4]; LINES];

pub fn table() -> Table {
    let mut table = [[0; 4]; LINES];
    let pairs = SOURCE.split("ivec2(").skip(1);
    let numbers = pairs.flat_map(|pair| pair.split([',', ')']).take(2));
    for (place, number) in table.as_flattened_mut().iter_mut().zip(numbers) {
        *place = number.trim().parse().expect("the table has only numbers");
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_has_all_pairs_of_the_shader() {
        assert_eq!(SOURCE.matches("ivec2(").count(), LINES * 2);
        let table = table();
        let pairs: Vec<_> = table.as_flattened().as_chunks::<2>().0.to_vec();
        for [start, change] in &pairs {
            assert!((65_536..=131_072).contains(start), "{start}");
            assert!((-254..=-64).contains(change), "{change}");
        }
        assert!(pairs.is_sorted_by(|first, second| first[0] > second[0]));
    }
}
