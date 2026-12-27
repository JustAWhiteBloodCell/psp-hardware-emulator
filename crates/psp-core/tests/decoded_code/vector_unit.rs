//! The calculations of the VFPU on the fast path. See docs/design.md#decoded-code

use crate::{
    coprocessors::{BOTH_ON, LV_Q, SV_Q, compare, data, pair},
    encode::{NOP, immediate},
    pair::{CODE, Pair},
};
use psp_core::address::{PhysAddr, VirtAddr};

/// The place of the instruction that a test examines.
const TRIAL: u32 = CODE + 0x100;
/// Loads all registers of the VFPU from `VALUES`.
const LOAD: u32 = 0x8803_0000;
/// Stores all registers and the control registers to `RESULTS`.
const STORE: u32 = 0x8804_0000;
const VALUES: u32 = 0x8811_0000;
const RESULTS: u32 = 0x8812_0000;
const REGISTERS: usize = 128;
const PREFIXES: [u32; 3] = [0xDC00_0000, 0xDD00_0000, 0xDE00_0000];
const VADD_Q: u32 = 0x6001_8280;

/// A simple generator, so each run of the test has the same values.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as u32
    }

    fn one_of<const N: usize>(&mut self, values: [u32; N]) -> u32 {
        values[self.next() as usize % N]
    }

    /// Each second value is special for the rules of the calculations.
    fn number(&mut self) -> u32 {
        const NUMBERS: [u32; 12] = [
            0,
            0x8000_0000,
            1,
            0x8000_0001,
            0x3F80_0000,
            0xBF80_0000,
            0x7F80_0000,
            0xFF80_0000,
            0x7FC0_0000,
            0x7F80_0001,
            0x7F7F_FFFF,
            0x0080_0000,
        ];
        let usual = self.next() & 0x83FF_FFFF | 0x3C00_0000;
        let special = self.one_of(NUMBERS);
        self.one_of([usual, special])
    }

    /// An instruction of the VFPU without an access to the memory. Not all of them are known.
    fn instruction(&mut self) -> u32 {
        const OPCODES: [u32; 9] = [0x12, 0x18, 0x19, 0x1B, 0x34, 0x34, 0x37, 0x3C, 0x3F];
        let mut fields = self.next() & 0x03FF_FFFF;
        // In half of them, the first source is also the target.
        if self.next() & 1 == 0 {
            fields = fields & !0x7F00 | (fields & 0x7F) << 8;
        }
        let opcode = self.one_of(OPCODES);
        // The rare types of these two groups are almost always unknown.
        match opcode {
            0x12 => {
                let group = self.one_of([3 << 21, 7 << 21, 8 << 21]);
                opcode << 26 | group | fields & 0x001F_00FF
            }
            0x3F => self.one_of([0xFFFF_0000, 0xFFFF_0320, 0xFFFF_040D, 0xFFFF_0001]),
            _ => opcode << 26 | fields,
        }
    }

    fn prefix(&mut self, kind: usize) -> u32 {
        const BITS: [u32; 3] = [0xF_FFFF, 0xF_FFFF, 0xFFF];
        const NO_EFFECT: [u32; 3] = [0xE4, 0xE4, 0];
        let changed = self.next() & BITS[kind];
        PREFIXES[kind] | self.one_of([NO_EFFECT[kind], changed])
    }
}

/// `lv.q` or `sv.q` for each column, with the address in register 10.
fn each_column(opcode: u32) -> impl Iterator<Item = u32> {
    (0..REGISTERS as u32 / 4).map(move |column| immediate(opcode, column, 10, column as u16 * 16))
}

fn trial_pair() -> Pair {
    const MFVC: u32 = 0x4860_0080;
    let mut pair = pair(BOTH_ON, &[]);
    pair.run(4);
    pair.put(LOAD, &each_column(LV_Q).collect::<Vec<_>>());
    let controls = (0..16).flat_map(|number| {
        let store = immediate(0x2B, 11, 10, 0x200 + number as u16 * 4);
        [MFVC | 11 << 16 | number, store]
    });
    let store: Vec<_> = controls.chain(each_column(SV_Q)).collect();
    pair.put(STORE, &store);
    pair
}

/// Runs the program at `TRIAL` until its end or until a stop, and compares all registers.
/// Tells if the machines stopped.
fn compare_trial(pair: &mut Pair, program: &[u32]) -> bool {
    let steps = program.len() as u64;
    pair.put(TRIAL, program);
    pair.set(&[(10, VALUES), (5, 0x3FC0_0000)]);
    pair.run_from(LOAD, 32);
    pair.each(|machine| machine.cpu.set_pc(VirtAddr(TRIAL)));
    let [fast, slow] = &mut pair.machines;
    let mut done = 0;
    let fast_stop = fast.run(&mut done, steps).err();
    let slow_stop = (0..steps).find_map(|step| slow.step().err().map(|stop| (step, stop)));
    let name = format!("{program:08x?}");
    assert_eq!(fast_stop.map(|stop| (done, stop)), slow_stop, "{name}");
    assert_eq!(fast.cpu.pc(), slow.cpu.pc(), "{name}");
    pair.set(&[(10, RESULTS)]);
    pair.run_from(STORE, 64);
    let [fast, slow] = pair.machines.each_ref().map(|machine| {
        let at = PhysAddr(RESULTS & 0x1FFF_FFFF);
        machine.bus.memory.slice(at, 0x240).unwrap()
    });
    assert_eq!(fast, slow, "{name}");
    slow_stop.is_some()
}

/// The two paths must agree on all bits, also for the instructions that are not known.
#[test]
fn random_instructions_with_random_prefixes() {
    const TRIALS: usize = 6000;
    let mut random = Random(0x1234_5678_9ABC_DEF1);
    let mut pair = trial_pair();
    let mut stops = 0;
    for trial in 0..TRIALS {
        if trial % 16 == 0 {
            let values: Vec<_> = (0..REGISTERS).map(|_| random.number()).collect();
            pair.put(VALUES, &values);
        }
        let prefixes = [0, 1, 2].map(|kind| random.prefix(kind));
        let instruction = random.instruction();
        // The second one shows the prefixes that the first one kept.
        let program = [&prefixes[..], &[instruction, VADD_Q, NOP]].concat();
        stops += usize::from(compare_trial(&mut pair, &program));
    }
    assert!((TRIALS / 10..TRIALS * 9 / 10).contains(&stops), "{stops}");
    pair.compare_saved_states();
}

/// Without this rule, the second attempt has no prefix and does not stop.
#[test]
fn an_unknown_instruction_keeps_its_prefixes_for_the_stop() {
    const VMFVC: u32 = 0xD050_8000;
    let mut pair = trial_pair();
    for prefix in [PREFIXES[0] | 0x1B, PREFIXES[1] | 0x1B, PREFIXES[2] | 1] {
        assert!(compare_trial(&mut pair, &[prefix, VMFVC]), "{prefix:#x}");
    }
}

/// The two paths write each warning one time. `vcrsp` ignores this prefix T.
#[test]
fn an_unknown_instruction_gives_no_warning() {
    const VCRSP_T: u32 = 0xF280_8000;
    let mut pair = trial_pair();
    let vector = |d: u32, s: u32, t: u32| VCRSP_T | t << 16 | s << 8 | d;
    // The target of the second one is also its source T.
    assert!(!compare_trial(
        &mut pair,
        &[PREFIXES[1] | 0xB4, vector(0, 1, 2)]
    ));
    assert!(compare_trial(
        &mut pair,
        &[PREFIXES[1] | 0xB4, vector(2, 1, 2)]
    ));
    for machine in &pair.machines {
        let counts: Vec<_> = machine
            .warnings()
            .iter()
            .map(|warning| warning.count)
            .collect();
        assert_eq!(counts, [1]);
    }
}

/// `bvf`, `bvt`, `bvfl` and `bvtl`, with a calculation or `mfv` in the slot.
#[test]
fn each_branch_of_the_vfpu() {
    const BRANCH: u32 = 0x4900_0000;
    const MFV: u32 = 0x4860_0000;
    const COMPARE_Q: u32 = 0x6C01_8080;
    let add = |value| immediate(0x09, 2, 2, value);
    for branch_type in 0..4 {
        let mut program = vec![data(LV_Q, 0, 0), data(LV_Q, 1, 16)];
        for condition in 0..8 {
            for slot in [add(2), VADD_Q, MFV | 3 << 16 | 0x21] {
                let branch = BRANCH | condition << 18 | branch_type << 16 | 2;
                program.extend([COMPARE_Q | 2, branch, slot, add(4), add(8)]);
            }
        }
        compare(BOTH_ON, &program);
    }
}

/// Each type of instruction starts the exception, and has no other effect.
#[test]
fn each_type_starts_an_exception_if_the_vfpu_is_off() {
    const FPU_ON: u32 = 1 << 29;
    let types = [
        VADD_Q,
        0xD006_0000,
        0xF380_8080,
        PREFIXES[0],
        0x4860_0000,
        0x4900_0002,
    ];
    for instruction in types.into_iter().chain([0xFFFF_0000]) {
        let mut pair = pair(FPU_ON, &[instruction, instruction]);
        pair.run(4 + 2 * 7);
        assert_eq!(pair.machines[0].cpu.register(20), 2, "{instruction:#x}");
        pair.compare_saved_states();
    }
}

/// The interrupt comes before each instruction of the loop one time, also between a prefix and
/// its instruction.
#[test]
fn the_timer_signal_is_at_the_same_place() {
    use crate::encode::mtc0;
    const COUNT: u32 = 9;
    const COMPARE: u32 = 11;
    const TIMER_ON: u32 = 1 << 15 | 1;
    let program = [
        PREFIXES[0] | 0x1B,
        VADD_Q,
        0xF180_8488,
        PREFIXES[2] | 1,
        VADD_Q | 0x100,
    ];
    for (distance, steps) in (4..18).flat_map(|distance| [1, 5, 30].map(|steps| (distance, steps)))
    {
        let start = [
            mtc0(0, COUNT),
            mtc0(6, COMPARE),
            data(LV_Q, 0, 0),
            data(LV_Q, 1, 16),
        ];
        let mut pair = pair(BOTH_ON | TIMER_ON, &[&start[..], &program].concat());
        pair.set(&[(6, distance)]);
        (0..30 / steps).for_each(|_| _ = pair.run(steps));
        assert_ne!(pair.machines[0].cpu.register(20), 0, "{distance}");
        pair.compare_saved_states();
    }
}
