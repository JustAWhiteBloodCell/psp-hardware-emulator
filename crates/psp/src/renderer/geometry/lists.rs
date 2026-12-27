//! The lists that divide the work of the compute shaders into groups.

use super::{GROUP_SIZE, NO_DRAW, bytes::add_words};

/// Divides the vertices of all draws into groups. A group has only one draw, so one call of the
/// shader is sufficient. Also gives the number of the groups.
pub fn groups(counts: impl Iterator<Item = u32>) -> (Vec<u8>, u32) {
    let mut bytes = Vec::new();
    let mut groups = 0;
    for (draw, count) in (0..).zip(counts) {
        for first in (0..count).step_by(GROUP_SIZE as usize) {
            add_words(&mut bytes, [draw, first]);
            groups += 1;
        }
    }
    (bytes, groups)
}

/// The three vertices and the draw of each shape, so one call of the shader is sufficient. The last
/// group is full. Also gives the number of the groups. Each draw has its first vertex and its shapes.
pub fn shapes<'a>(draws: impl Iterator<Item = (u32, &'a [[u32; 3]])>) -> (Vec<u8>, u32) {
    let mut bytes = Vec::new();
    let mut shapes = 0;
    for (draw, (vertex, corners)) in (0..).zip(draws) {
        for corners in corners {
            let [first, second, third] = corners.map(|corner| vertex + corner);
            add_words(&mut bytes, [first, second, third, draw]);
        }
        shapes += corners.len() as u32;
    }
    let groups = shapes.div_ceil(GROUP_SIZE);
    for _ in shapes..groups * GROUP_SIZE {
        add_words(&mut bytes, [NO_DRAW; 4]);
    }
    (bytes, groups)
}

#[cfg(test)]
mod tests {
    use super::{super::bytes::tests::words, *};

    #[test]
    fn a_draw_with_65_vertices_needs_two_groups() {
        let (bytes, count) = groups([65, 0, 64, 1].into_iter());
        assert_eq!(words(&bytes), [0, 0, 0, 64, 2, 0, 3, 0]);
        assert_eq!(count, 4);
    }

    #[test]
    fn the_last_group_of_shapes_is_full() {
        let first = [[0, 1, 2], [2, 1, 3]];
        let draws = [(10, &first[..]), (14, &[]), (20, &[[5, 6, 7]])];
        let (bytes, count) = shapes(draws.into_iter());
        let (shapes, unused) = bytes.split_at(3 * 16);
        assert_eq!(words(shapes), [10, 11, 12, 0, 12, 11, 13, 0, 25, 26, 27, 2]);
        assert_eq!(unused, [0xFF; 61 * 16]);
        assert_eq!(count, 1);
    }

    #[test]
    fn shape_65_starts_a_new_group() {
        let corners = [[0; 3]; 65];
        let (bytes, count) = shapes([(0, &corners[..])].into_iter());
        assert_eq!((bytes.len(), count), (2 * 64 * 16, 2));
    }

    #[test]
    fn no_shapes_need_no_group() {
        assert_eq!(shapes([].into_iter()), (Vec::new(), 0));
        assert_eq!(groups([].into_iter()), (Vec::new(), 0));
    }
}
