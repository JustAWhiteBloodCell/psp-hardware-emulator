//! Without AVX, some instructions of the host need an address that is a multiple of 16. The
//! registers of the VFPU are not always at such an address. See docs/jit.md#alignment

use crate::{pair::Pair, vectors};
use jit::Runner;
use psp_core::vfpu::Vfpu;

const ROUNDS: u32 = 300;

/// `space` moves the pair by the smallest possible distance.
#[repr(C, align(16))]
struct Placed<const WORDS: usize> {
    space: [u64; WORDS],
    pair: Pair,
}

impl<const WORDS: usize> Placed<WORDS> {
    fn new() -> Box<Self> {
        let runner = Runner::without_avx(0).unwrap();
        let pair = Pair::with_runner(runner, &[]);
        let space = [0; WORDS];
        Box::new(Self { space, pair })
    }

    /// Only the first machine has machine code.
    fn is_aligned(&self) -> bool {
        let vfpu = &raw const self.pair.machines[0].cpu.vfpu;
        (vfpu.addr() + Vfpu::REGISTERS).is_multiple_of(16)
    }
}

#[test]
fn the_registers_of_the_vfpu_can_be_at_each_place() {
    let (mut near, mut far) = (Placed::<0>::new(), Placed::<1>::new());
    assert!(!near.is_aligned() || !far.is_aligned());
    vectors::calculate(&mut near.pair, ROUNDS);
    vectors::calculate(&mut far.pair, ROUNDS);
}
