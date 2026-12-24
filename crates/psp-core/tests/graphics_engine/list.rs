use super::*;

const RETURN_1: u32 = 0x110;
const RETURN_2: u32 = 0x114;
const VERTICES: u32 = 0x118;
const INDICES: u32 = 0x11C;
const OFFSET: u32 = 0x120;
const OFFSET_1: u32 = 0x124;
const OFFSET_2: u32 = 0x128;

const RETURN: u32 = 0x0B00_0000;
/// A command with an effect that we can see.
const MARK: u32 = 0x9B00_0000;
const MARK_REGISTER: u32 = 0x800 + 0x9B * 4;

#[test]
fn a_list_runs_to_its_end() {
    let mut bench = Bench::new();
    bench.run(&[MARK | 1, FINISH, END, MARK | 2]).unwrap();
    assert_eq!(bench.read(RUN), 0);
    assert_eq!(bench.read(LIST), START + 12);
    assert_eq!(bench.read(MARK_REGISTER), MARK | 1);
}

#[test]
fn a_list_waits_at_the_stall_address() {
    let mut bench = Bench::new();
    bench.store(START, &[MARK | 1, MARK | 2, END]);
    bench.write(LIST, START).unwrap();
    bench.write(STALL, START + 4).unwrap();
    bench.write(RUN, 1).unwrap();
    assert_eq!((bench.read(RUN), bench.read(LIST)), (1, START + 4));
    assert_eq!(bench.read(MARK_REGISTER), MARK | 1);

    bench.write(STALL, 0).unwrap();
    assert_eq!((bench.read(RUN), bench.read(LIST)), (0, START + 12));
    assert_eq!(bench.read(MARK_REGISTER), MARK | 2);
}

#[test]
fn the_cpu_can_stop_a_list() {
    let mut bench = Bench::new();
    bench.store(START, &[MARK | 1, END]);
    bench.write(LIST, START).unwrap();
    bench.write(STALL, START).unwrap();
    bench.write(RUN, 1).unwrap();
    bench.write(RUN, 0).unwrap();
    bench.write(STALL, 0).unwrap();
    assert_eq!((bench.read(RUN), bench.read(LIST)), (0, START));
}

#[test]
fn a_jump_adds_the_base_and_the_offset() {
    let mut bench = Bench::new();
    bench.store(START + 0x300, &[MARK | 1, END]);
    let list = [BASE, 0x1300_0001, 0x0800_1200, MARK | 2, END];
    bench.run(&list).unwrap();
    assert_eq!(bench.read(OFFSET), 0x100);
    assert_eq!(bench.read(MARK_REGISTER), MARK | 1);
}

#[test]
fn the_origin_is_the_address_of_its_command() {
    let mut bench = Bench::new();
    bench.run(&[MARK, 0x1400_0000, END]).unwrap();
    assert_eq!(bench.read(OFFSET), START + 4);
}

#[test]
fn vertices_and_indices_use_the_base_and_the_offset() {
    let mut bench = Bench::new();
    let list = [BASE, 0x1300_0001, 0x0123_4567, 0x0200_0010, END];
    bench.run(&list).unwrap();
    assert_eq!(bench.read(VERTICES), 0x0823_4667);
    assert_eq!(bench.read(INDICES), 0x0800_0110);
}

#[test]
fn a_call_keeps_the_address_and_the_offset() {
    let mut bench = Bench::new();
    bench.store(START + 0x100, &[0x1300_0002, RETURN]);
    bench.run(&[BASE, 0x0A00_1100, MARK | 1, END]).unwrap();
    assert_eq!(bench.read(RETURN_1), START + 8);
    assert_eq!((bench.read(OFFSET_1), bench.read(OFFSET)), (0, 0));
    assert_eq!(bench.read(MARK_REGISTER), MARK | 1);
    assert_eq!(bench.read(RUN), 0);
}

/// Two calls, and the second one ends.
fn nested() -> Bench {
    let mut bench = Bench::new();
    bench.store(START + 0x100, &[0x1300_0001, 0x0A00_1100, RETURN]);
    bench.store(START + 0x200, &[END, RETURN]);
    bench.run(&[BASE, 0x0A00_1100, END]).unwrap();
    bench
}

#[test]
fn the_run_register_shows_the_depth_of_the_calls() {
    let mut bench = nested();
    assert_eq!(bench.read(RUN), 0x200);
    assert_eq!(bench.read(RETURN_2), START + 0x108);
    assert_eq!(bench.read(OFFSET_2), 0x100);
    bench.write(RUN, 0x201).unwrap();
    assert_eq!((bench.read(RUN), bench.read(LIST)), (0, START + 12));
}

#[test]
fn a_write_to_the_run_register_replaces_the_depth() {
    let mut bench = nested();
    let fault = bench.write(RUN, 1).unwrap_err();
    assert!(fault.to_string().contains("return"), "{fault}");
}

#[test]
fn a_third_call_is_a_fault() {
    let mut bench = nested();
    bench.store(START + 0x204, &[0x0A00_1100]);
    let fault = bench.write(RUN, 0x201).unwrap_err();
    assert!(fault.to_string().contains("call"), "{fault}");
}

#[test]
fn an_unknown_run_bit_is_a_fault() {
    let mut bench = Bench::new();
    for value in [0x4, 0x300, 0x1_0000] {
        assert!(bench.write(RUN, value).is_err(), "{value:#x}");
    }
}

#[test]
fn a_conditional_jump_uses_the_result_bit() {
    const JUMP: [u32; 4] = [BASE, 0x0900_100C, MARK | 1, END];
    let mut bench = Bench::new();
    bench.run(&JUMP).unwrap();
    assert_eq!(bench.read(MARK_REGISTER), MARK);

    bench.write(LIST, START).unwrap();
    bench.write(RUN, 3).unwrap();
    assert_eq!(bench.read(MARK_REGISTER), MARK | 1);
    assert_eq!(bench.read(RUN), 0);
}

#[test]
fn a_draw_or_copy_command_stops_the_machine() {
    let commands = [
        0x0403_0004,
        0x0500_0404,
        0x0600_0404,
        0x0700_0008,
        0xF700_0001,
        0xF700_0700,
    ];
    for command in commands {
        let mut bench = Bench::new();
        let fault = bench.run(&[0, command, END]).unwrap_err();
        assert!(
            matches!(fault, Fault::Unsupported { value, .. } if value == command),
            "{fault}"
        );
        assert_eq!(bench.read(LIST), START + 4);
    }
}

#[test]
fn a_command_that_draws_nothing_does_not_stop_the_machine() {
    let mut bench = Bench::new();
    let list = [0x0403_0000, 0x0700_0000, 0xC400_0000, END];
    bench.run(&list).unwrap();
}

/// The first list of a program can set all commands to 0.
#[test]
fn an_empty_single_vertex_gives_a_warning() {
    let mut bench = Bench::new();
    let zeros: Vec<u32> = (0xF0..=0xF9).map(|number| number << 24).collect();
    bench.run(&[&zeros[..], &zeros, &[END]].concat()).unwrap();
    let warnings = bench.engine.warnings();
    let texts: Vec<String> = warnings.iter().map(ToString::to_string).collect();
    assert_eq!(
        texts,
        ["graphics engine: did not draw the single vertex 0xf7000000 (2 times)"]
    );
}

#[test]
fn a_single_vertex_with_a_value_stops_the_machine() {
    for number in (0xF0..=0xF9).filter(|&number| number != 0xF7) {
        let mut bench = Bench::new();
        let fault = bench.run(&[number << 24 | 1, 0xF700_0000, END]);
        assert!(fault.is_err(), "{number:#x}");
        assert_eq!(bench.engine.warnings(), []);
    }
}

#[test]
fn a_second_command_does_nothing() {
    let mut bench = Bench::new();
    bench
        .run(&[0xFF00_0000, 0xFFAB_CDEF, MARK | 1, END])
        .unwrap();
    assert_eq!(bench.read(MARK_REGISTER), MARK | 1);
    assert_eq!(bench.read(0x800 + 0xFF * 4), 0xFFAB_CDEF);
}

#[test]
fn an_unknown_command_is_a_fault() {
    for number in [
        0x03, 0x0D, 0x11, 0x29, 0x39, 0x5A, 0xB7, 0xD1, 0xEF, 0xFA, 0xFE,
    ] {
        let fault = Bench::new().run(&[number << 24, END]).unwrap_err();
        assert!(fault.to_string().contains("command"), "{fault}");
    }
}

#[test]
fn each_state_command_runs() {
    let states = (0x12..=0x28)
        .chain(0x2C..=0x33)
        .chain(0x36..=0x38)
        .chain(0x42..=0x4D)
        .chain([0x50, 0x51])
        .chain(0x53..=0x58)
        .chain(0x5B..=0xB5)
        .chain(0xB8..=0xC3)
        .chain(0xC5..=0xD0)
        .chain(0xD2..=0xE9)
        .chain([0xEB, 0xEC, 0xEE])
        .chain(0xF0..=0xF6)
        .chain([0xF8, 0xF9]);
    let mut list: Vec<u32> = states.map(|number: u32| number << 24 | 1).collect();
    list.push(END);
    let mut bench = Bench::new();
    bench.run(&list).unwrap();
    for command in list {
        let register = 0x800 + (command >> 24) * 4;
        assert_eq!(bench.read(register), command);
    }
}

#[test]
fn a_list_that_never_ends_is_a_fault() {
    let mut bench = Bench::new();
    assert!(bench.run(&[BASE, 0x0800_1000]).is_err());
}

#[test]
fn a_list_address_that_is_not_aligned_is_a_fault() {
    let mut bench = Bench::new();
    assert!(bench.write(LIST, START + 1).is_err());
    assert!(bench.write(STALL, START + 2).is_err());
}

#[test]
fn a_list_outside_the_memory_is_a_fault() {
    let mut bench = Bench::new();
    bench.write(LIST, 0x0F00_0000).unwrap();
    let fault = bench.write(RUN, 1).unwrap_err();
    assert_eq!(fault, Fault::Unmapped(PhysAddr(0x0F00_0000)));
}
