//! The rules for the buffers on the GPU, without a GPU. See docs/design.md#kept-targets

use psp::renderer::{
    depth_target::Depths,
    target::{ColorPlace, Part},
    target_list::{Number, Step, TargetList, Wanted},
};
use psp_core::{
    address::PhysAddr,
    graphics_engine::state::{ColorBuffer, DepthBuffer},
    screen::PixelFormat,
};

const COLORS: u32 = 0x0400_0000;
const DEPTHS: u32 = 0x0410_0000;
/// The bytes of a color buffer.
const SIZE: u32 = 16 * 16 * 4;
const PART: Part = Part {
    lines: 16,
    last_line: 16,
};

fn color(address: u32) -> ColorBuffer {
    ColorBuffer {
        address: PhysAddr(address),
        stride: 16,
        format: PixelFormat::Rgba8888,
    }
}

fn wanted(address: u32, depths: Option<u32>) -> Wanted {
    Wanted {
        color: color(address),
        depth: depths.map(|address| Depths {
            buffer: DepthBuffer {
                address: PhysAddr(address),
                stride: 16,
            },
            first: 0,
        }),
        part: PART,
    }
}

/// Short names for the steps.
fn names(steps: &[Step]) -> Vec<(&'static str, u64)> {
    let name = |step: &Step| match step {
        Step::Write(Number(number), _) => vec![("write", *number)],
        Step::Read(Number(number), _) => vec![("read", *number)],
        Step::Select(Number(color), depth) => {
            let depth = depth.map(|Number(number)| ("with depths", number));
            [("select", *color)].into_iter().chain(depth).collect()
        }
    };
    steps.iter().flat_map(name).collect()
}

#[test]
fn only_a_new_buffer_needs_the_memory() {
    let mut list = TargetList::default();
    let first = wanted(COLORS, Some(DEPTHS));
    let steps = names(&list.select(first));
    let new = [("read", 1), ("read", 2), ("select", 1), ("with depths", 2)];
    assert_eq!(steps, new);
    assert_eq!(names(&list.select(first)), []);

    let second = wanted(COLORS + SIZE, Some(DEPTHS));
    let steps = names(&list.select(second));
    assert_eq!(steps, [("read", 3), ("select", 3), ("with depths", 2)]);
    let steps = names(&list.select(first));
    assert_eq!(steps, [("select", 1), ("with depths", 2)]);
}

#[test]
fn a_buffer_with_a_common_byte_first_goes_to_the_memory() {
    let mut list = TargetList::default();
    list.select(wanted(COLORS, None));
    let steps = names(&list.select(wanted(COLORS + SIZE - 4, None)));
    assert_eq!(steps, [("write", 1), ("read", 2), ("select", 2)]);
}

#[test]
fn the_oldest_buffer_goes_to_the_memory_at_the_limit() {
    let mut list = TargetList::default();
    for number in 0..8 {
        list.select(wanted(COLORS + number * SIZE, None));
    }
    list.select(wanted(COLORS, None));
    let steps = names(&list.select(wanted(COLORS + 8 * SIZE, None)));
    assert_eq!(steps, [("write", 2), ("read", 9), ("select", 9)]);
}

#[test]
fn an_access_forgets_only_the_buffers_of_its_area() {
    let mut list = TargetList::default();
    let first = wanted(COLORS, Some(DEPTHS));
    list.select(first);
    let start = u64::from(DEPTHS);
    assert_eq!(names(&list.write(&(start - 1..start))), []);
    assert_eq!(names(&list.write(&(start..start + 1))), [("write", 2)]);
    let steps = names(&list.select(first));
    assert_eq!(steps, [("read", 3), ("select", 1), ("with depths", 3)]);
}

/// The lines of a depth buffer can start at a different pixel. The two images have common bytes in the
/// memory, but at different pixels.
#[test]
fn depths_with_a_different_first_pixel_do_not_share_an_image() {
    let with_first = |first| {
        let mut wanted = wanted(COLORS, Some(DEPTHS));
        wanted.depth.as_mut().unwrap().first = first;
        wanted
    };
    let mut list = TargetList::default();
    list.select(with_first(4));
    assert_eq!(names(&list.select(with_first(4))), []);
    for (first, old, new) in [(8, 2, 3), (4, 3, 4)] {
        let steps = names(&list.select(with_first(first)));
        let expected = [
            ("write", old),
            ("read", new),
            ("select", 1),
            ("with depths", new),
        ];
        assert_eq!(steps, expected, "{first}");
    }
}

/// The image before the last one is not selected, because the GPU still has the number of the last one.
#[test]
fn a_draw_selects_its_buffer_again_after_a_write_of_the_last_one() {
    let mut list = TargetList::default();
    let first = wanted(COLORS, Some(DEPTHS));
    list.select(first);
    list.select(wanted(COLORS + SIZE, Some(DEPTHS + SIZE)));
    let start = u64::from(COLORS + SIZE);
    assert_eq!(names(&list.write(&(start..start + 1))), [("write", 3)]);
    let start = u64::from(DEPTHS + SIZE);
    assert_eq!(names(&list.write(&(start..start + 1))), [("write", 4)]);
    let steps = names(&list.select(first));
    assert_eq!(steps, [("select", 1), ("with depths", 2)]);
}

#[test]
fn the_display_finds_only_complete_colors_without_newer_depths() {
    let place = |lines| ColorPlace {
        buffer: color(COLORS),
        part: Part { lines, ..PART },
    };
    let mut list = TargetList::default();
    assert_eq!(list.displayed(place(16)), None);
    list.select(wanted(COLORS, None));
    assert_eq!(list.displayed(place(16)), Some(Number(1)));
    assert_eq!(list.displayed(place(17)), None);
    list.select(wanted(COLORS, Some(COLORS + 0x100)));
    assert_eq!(list.displayed(place(16)), None);
}
