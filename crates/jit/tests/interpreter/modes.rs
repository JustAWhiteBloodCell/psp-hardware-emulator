//! The same code in the mode of the kernel and in user mode.

use crate::{
    encode::{NOP, immediate, mfc0, mtc0},
    pair::{CODE, DATA, Pair},
};

const STATUS: u32 = 12;
const CAUSE: u32 = 13;
const EBASE: u32 = 25;
const USER: u32 = 0x10;
const LOAD_WORD: u32 = 0x23;
const STORE_WORD: u32 = 0x2B;

/// The kernel runs the access first, so its machine code exists. User mode then gets an exception.
#[test]
fn user_mode_does_not_use_the_code_of_the_kernel() {
    let code = CODE & 0x1FFF_FFFF;
    let handler = DATA + 0x1000;
    // User mode can run only the low segments.
    let start = (DATA & 0x1FFF_FFFF) + 0x2000;
    for opcode in [LOAD_WORD, STORE_WORD] {
        let mut pair = Pair::new(&[immediate(opcode, 2, 3, 0), NOP]);
        pair.put(DATA, &[0x1234_5678]);
        pair.put(handler, &[mfc0(8, CAUSE), NOP]);
        pair.put(start, &[mtc0(5, EBASE), mtc0(4, STATUS), NOP]);
        pair.set(&[(2, 1), (3, DATA), (4, 0), (5, handler)]);
        pair.run_from(start, 3);
        pair.run_from(code, 2);
        assert_eq!(pair.machines[0].cpu.register(8), 0);
        pair.set(&[(2, 1), (4, USER)]);
        pair.run_from(start, 3);
        pair.run_from(code, 3);
        assert_ne!(pair.machines[0].cpu.register(8), 0, "{opcode:#x}");
        assert_eq!(pair.machines[0].cpu.register(2), 1, "{opcode:#x}");
    }
}

/// The bits of the address select the main RAM, but this segment does not exist.
#[test]
fn an_unknown_segment_is_not_the_main_ram() {
    for opcode in [LOAD_WORD, STORE_WORD] {
        let mut pair = Pair::new(&[NOP, immediate(opcode, 2, 3, 0)]);
        pair.set(&[(2, 1), (3, DATA | 0x4000_0000)]);
        let [fast, slow] = &mut pair.machines;
        let stop = fast.run(&mut 0, 2).unwrap_err().to_string();
        slow.step().unwrap();
        assert_eq!(stop, slow.step().unwrap_err().to_string());
    }
}
