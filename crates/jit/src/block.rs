//! A sequence of instructions with one start. It ends after a branch and its slot.

#![expect(
    clippy::wildcard_enum_match_arm,
    reason = "each module does one group of the operations, and `block.rs` refuses unknown ones"
)]

use psp_core::cpu::{Decoded, Instruction, Operation};

/// The largest number of instructions before the branch.
const LONGEST: usize = 64;
const PAGE_MASK: u32 = 0xFFF;

/// How a block without a branch ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Branch,
    /// The code continues with the next instruction.
    Limit,
    /// The interpreter must do the next instruction.
    Interpreter,
}

pub struct Block {
    pub pc: u32,
    /// The slot is the last one, if there is a branch.
    pub instructions: Vec<Decoded>,
    pub end: End,
}

impl Block {
    /// `word` gives the instruction at an address of the guest. All instructions are in one page.
    pub fn new(pc: u32, word: impl Fn(u32) -> Option<u32>) -> Self {
        let decoded = |at| word(at).map(|word| Decoded::new(Instruction(word)));
        let known = |at| decoded(at).filter(|next| is_known(*next));
        let mut instructions = Vec::new();
        let mut at = pc;
        let end = loop {
            if instructions.len() == LONGEST || (at & PAGE_MASK == 0 && at != pc) {
                break End::Limit;
            }
            let Some(next) = known(at) else {
                break End::Interpreter;
            };
            at = at.wrapping_add(4);
            if is_branch(next) {
                let slot = known(at).filter(|slot| at & PAGE_MASK != 0 && !is_branch(*slot));
                let Some(slot) = slot else {
                    break End::Interpreter;
                };
                instructions.extend([next, slot]);
                break End::Branch;
            }
            instructions.push(next);
        };
        Self {
            pc,
            instructions,
            end,
        }
    }

    pub fn size(&self) -> u32 {
        self.instructions.len() as u32
    }

    pub fn has(&self, is_wanted: impl Fn(Operation) -> bool) -> bool {
        let mut operations = self.instructions.iter().map(|next| next.operation);
        operations.any(is_wanted)
    }
}

fn is_known(instruction: Decoded) -> bool {
    match instruction.operation {
        Operation::NotDecoded
        | Operation::Other
        | Operation::Bits
        | Operation::Multiplier
        | Operation::Fpu
        | Operation::Vfpu
        | Operation::Lb
        | Operation::Lbu
        | Operation::Lh
        | Operation::Lhu
        | Operation::LvQ
        | Operation::LvS
        | Operation::Lw
        | Operation::Lwc1
        | Operation::Part
        | Operation::Sb
        | Operation::Sh
        | Operation::SvQ
        | Operation::SvS
        | Operation::Sw
        | Operation::Swc1 => false,
        _ => true,
    }
}

pub fn is_branch(instruction: Decoded) -> bool {
    use Operation::{Beq, Bgez, Bgtz, Blez, Bltz, Bne, J, Jal, Jalr, Jr};
    matches!(
        instruction.operation,
        Beq | Bne | Blez | Bgtz | Bltz | Bgez | J | Jal | Jr | Jalr
    )
}
