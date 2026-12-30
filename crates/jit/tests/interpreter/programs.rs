//! Random programs that use all units together: branches with slots, unusual addresses, exceptions,
//! interrupts of the timer, user mode, and stores into their own code. See docs/jit.md#tests

mod code;

use crate::{
    coprocessors::{BOTH_ON, LV_Q, LWC1, SV_Q, SWC1},
    encode::{NOP, SYSCALL, immediate, jump, mfc0, mtc0},
    pair::{DATA, Pair},
    random::Random,
};
use code::{number, part, pick};
use psp_core::address::{PhysAddr, VirtAddr};

const PROGRAMS: u32 = 600;
/// The programs use the same places again, so new code replaces old code.
const PLACES: u32 = 48;
const FIRST: u32 = DATA + 0x10_0000;
const HANDLER: u32 = DATA + 0x2000;
const VALUES: u32 = DATA + 0x400;
/// The first bytes of the data, with all places that a program usually writes.
const DATA_SIZE: usize = 0x1000;
/// The instructions at the end that a program can change.
const TAIL_WORDS: u32 = 12;

const COUNT: u32 = 9;
const COMPARE: u32 = 11;
const STATUS: u32 = 12;
const CAUSE: u32 = 13;
const EPC: u32 = 14;
const EBASE: u32 = 25;
const USER: u32 = 1 << 4;
const TIMER_ON: u32 = 1 << 15 | 1;
const TIMER_CAUSE: u32 = 1 << 15;
const EXCEPTION_CODE: u32 = 0x1F << 2;

/// The registers with a fixed use. The random instructions use registers 2 to 9.
const START: [usize; 4] = [10, 11, 12, 13];
const PLACE: usize = 16;
const ODD: usize = 17;
const TAIL: usize = 18;
const WORD: usize = 19;
const HANDLED: usize = 20;
const LOADED: usize = 21;
const HANDLED_CAUSE: usize = 22;

/// Addresses with an incorrect alignment, of the kernel, of other memories, and at the end of the RAM.
const ODD_PLACES: [u32; 10] = [
    0x8800_0001,
    0x0800_0002,
    0x4810_0000,
    0xA810_0000,
    0x0400_0000,
    0x0400_0001,
    0x8810_0000,
    0x0001_0000,
    0x4001_0000,
    0x89FF_FF00,
];
/// The status of the FPU: usual, flush, the one of the kernel, two exceptions, and two rounding modes.
const FPU_STATUS: [u32; 8] = [0, 0, 1 << 24, 0x0100_0E00, 1 << 8, 1 << 7, 1, 3];

struct Program {
    at: u32,
    words: Vec<u32>,
    tail: u32,
    is_user: bool,
}

#[derive(Debug, Default)]
struct Events {
    exceptions: u32,
    interrupts: u32,
    user_programs: u32,
}

impl Program {
    fn new(random: &mut Random) -> Self {
        let is_user = random.below(3) == 0;
        let first = if is_user { FIRST & 0x1FFF_FFFF } else { FIRST };
        let at = first + random.below(PLACES) * 0x400;
        let [fpu_status, status, handler, compare] = START.map(|register| register as u32);
        let mut words = vec![
            mtc0(0, COUNT),
            mtc0(compare, COMPARE),
            mtc0(handler, EBASE),
            mtc0(status, STATUS),
            // `ctc1`
            0x11 << 26 | 6 << 21 | fpu_status << 16 | 31 << 11,
        ];
        let load = |opcode, register, offset| immediate(opcode, register, LOADED as u32, offset);
        words.extend((0..32).map(|line| load(LV_Q, line, 16 * line as u16)));
        words.extend((0..8).map(|register| load(LWC1, register, 0x40 + 4 * register as u16)));
        let size = words.len() + 4 + random.below(50) as usize;
        while words.len() < size {
            words.extend(part(random));
        }
        let tail = at + 4 * words.len() as u32;
        words.extend((0..TAIL_WORDS).map(|value| immediate(0x09, 2, 2, value as u16)));
        // The handler always runs, and the mode of the kernel is then on again.
        words.push(SYSCALL);
        Self {
            at,
            words,
            tail,
            is_user,
        }
    }

    fn set_registers(&self, pair: &mut Pair, random: &mut Random) {
        for register in 2..10 {
            pair.set(&[(register, random.value())]);
        }
        let mut status = BOTH_ON | if self.is_user { USER } else { 0 };
        let mut compare = u32::MAX;
        if random.below(3) == 0 {
            status |= TIMER_ON;
            compare = 8 + random.below(self.words.len() as u32);
        }
        let values = [pick(random, &FPU_STATUS), status, HANDLER, compare];
        pair.set(&std::array::from_fn::<_, 4, _>(|number| {
            (START[number], values[number])
        }));
        // User mode can use only the low addresses.
        let segment = if self.is_user { 0x1FFF_FFFF } else { u32::MAX };
        pair.set(&[
            (PLACE, DATA & segment),
            (LOADED, VALUES & segment),
            (ODD, pick(random, &ODD_PLACES)),
            (TAIL, self.tail),
            (WORD, immediate(0x09, 3, 3, 7)),
            (HANDLED, 0),
        ]);
    }

    /// Also a stop must be the same. An example is an instruction that is not known with a prefix
    /// from an earlier instruction.
    fn compare(&self, pair: &mut Pair, round: u32) {
        // The handler has less than 50 instructions.
        let steps = self.words.len() as u32 + 50;
        pair.each(|machine| machine.cpu.set_pc(VirtAddr(self.at)));
        let [fast, slow] = &mut pair.machines;
        let stops = [
            fast.run(&mut 0, steps.into()).err(),
            (0..steps).find_map(|_| slow.step().err()),
        ];
        let [first, second] = stops.map(|stop| format!("{stop:?}"));
        assert_eq!(first, second, "program {round}");
        assert_eq!(fast.cpu.pc(), slow.cpu.pc(), "program {round}");
        for register in 0..32 {
            let values = [&*fast, &*slow].map(|machine| machine.cpu.register(register));
            assert_eq!(values[0], values[1], "program {round}, register {register}");
        }
        let data = [fast, slow].map(|machine| {
            let at = PhysAddr(DATA & 0x1FFF_FFFF);
            machine.bus.memory.slice(at, DATA_SIZE).unwrap()
        });
        assert!(data[0] == data[1], "program {round}, the data");
    }
}

impl Events {
    fn count(&mut self, pair: &Pair, is_user: bool) {
        let cpu = &pair.machines[0].cpu;
        let cause = cpu.register(HANDLED_CAUSE);
        self.exceptions += cpu.register(HANDLED);
        let is_interrupt = cause & TIMER_CAUSE != 0 && cause & EXCEPTION_CODE == 0;
        self.interrupts += u32::from(is_interrupt && cpu.register(HANDLED) != 0);
        self.user_programs += u32::from(is_user);
    }
}

/// Reads the cause, the address and the status of the FPU, and stores all registers of the FPU and
/// the VFPU into the data. Then it waits.
fn handler() -> Vec<u32> {
    let store = |opcode, register, offset| immediate(opcode, register, LOADED as u32, offset);
    let mut words = vec![
        immediate(0x09, HANDLED as u32, HANDLED as u32, 1),
        mfc0(HANDLED_CAUSE as u32, CAUSE),
        mfc0(23, EPC),
        // `cfc1`
        0x11 << 26 | 2 << 21 | 24 << 16 | 31 << 11,
    ];
    words.extend((0..32).map(|line| store(SV_Q, line, 0x200 + 16 * line as u16)));
    words.extend((0..8).map(|register| store(SWC1, register, 0x400 + 4 * register as u16)));
    let end = HANDLER + 4 * words.len() as u32;
    words.extend([jump(2, end), NOP]);
    words
}

#[test]
fn random_programs_with_all_units_give_the_same_result() {
    let mut random = Random(0x9E37_79B8_7F4A_7C15);
    let mut pair = Pair::new(&[]);
    pair.put(HANDLER, &handler());
    let mut events = Events::default();
    for round in 1..=PROGRAMS {
        let program = Program::new(&mut random);
        pair.put(program.at, &program.words);
        // The second run uses the blocks of the first one.
        for _ in 0..2 {
            let values: Vec<u32> = (0..128).map(|_| number(&mut random)).collect();
            pair.put(VALUES, &values);
            program.set_registers(&mut pair, &mut random);
            program.compare(&mut pair, round);
            events.count(&pair, program.is_user);
        }
        // This compares all parts of the machine, but it needs much time.
        if round % 100 == 0 {
            pair.compare_saved_states();
        }
    }
    let Events {
        exceptions,
        interrupts,
        user_programs,
    } = events;
    assert!(
        exceptions > 1000 && interrupts > 200 && user_programs > 300,
        "{events:?}"
    );
}
