//! Finds the operation and the fields of an instruction one time. See docs/design.md#decoded-code

use super::{
    Instruction,
    names::{function, opcode},
    vector::{SECOND_TYPE, quad_number, single_number},
};

/// The bit of the opcode that makes a branch likely.
const LIKELY_OPCODE: u32 = 0x10;
/// The bits of `rt` for opcode 1.
const NOT_NEGATIVE: usize = 1;
const LIKELY: usize = 2;
/// `ctc1`, in the bits of `rs`. It is rare, and it can start an exception by itself.
const WRITE_CONTROL: usize = 6;

/// What the fast part of the CPU does. The names are those of the instructions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Operation {
    #[default]
    NotDecoded,
    /// `Cpu::step` does it.
    Other,
    Multiplier,
    Addu,
    Subu,
    And,
    Or,
    Xor,
    Nor,
    Slt,
    Sltu,
    Movz,
    Movn,
    Max,
    Min,
    Sllv,
    Srlv,
    Srav,
    Sll,
    Srl,
    Rotr,
    Sra,
    Addiu,
    Slti,
    Sltiu,
    Andi,
    Ori,
    Xori,
    Lui,
    Lb,
    Lbu,
    Lh,
    Lhu,
    Lw,
    Sb,
    Sh,
    Sw,
    /// `lwl`, `lwr`, `swl` and `swr`, which use a part of a word.
    Part,
    /// Opcode `SPECIAL3`: the operations with bits and bytes.
    Bits,
    Fpu,
    Lwc1,
    Swc1,
    LvS,
    SvS,
    LvQ,
    SvQ,
    Vfpu,
    Beq,
    Bne,
    Blez,
    Bgtz,
    Bltz,
    Bgez,
    J,
    Jal,
    Jr,
    Jalr,
}

/// One instruction in 8 bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Decoded {
    pub(super) operation: Operation,
    pub(super) rs: u8,
    pub(super) rt: u8,
    /// The register `rd`. For a branch, it is 1 if the branch is likely. For a load or store of the
    /// VFPU, it is the number of the vector.
    pub(super) rd: u8,
    /// The shift, the operand, the distance from `pc` or the instruction, as the operation needs.
    pub(super) value: u32,
}

impl Decoded {
    pub(crate) fn is_empty(self) -> bool {
        self.operation == Operation::NotDecoded
    }

    pub(super) fn is_jump(self) -> bool {
        matches!(
            self.operation,
            Operation::J | Operation::Jal | Operation::Jr | Operation::Jalr
        )
    }

    pub(crate) fn new(instruction: Instruction) -> Self {
        let operation = operation(instruction);
        let (rd, value) = match operation {
            Operation::Sll | Operation::Srl | Operation::Rotr | Operation::Sra => {
                (instruction.rd(), instruction.shift())
            }
            Operation::Andi | Operation::Ori | Operation::Xori | Operation::Lui => {
                (0, instruction.immediate())
            }
            Operation::Addiu
            | Operation::Slti
            | Operation::Sltiu
            | Operation::Lb
            | Operation::Lbu
            | Operation::Lh
            | Operation::Lhu
            | Operation::Lw
            | Operation::Sb
            | Operation::Sh
            | Operation::Sw
            | Operation::Lwc1
            | Operation::Swc1 => (0, instruction.signed_immediate()),
            Operation::LvS | Operation::SvS => (
                single_number(instruction) as usize,
                vector_offset(instruction),
            ),
            Operation::LvQ | Operation::SvQ => (
                quad_number(instruction) as usize,
                vector_offset(instruction),
            ),
            Operation::Beq
            | Operation::Bne
            | Operation::Blez
            | Operation::Bgtz
            | Operation::Bltz
            | Operation::Bgez => {
                let distance = instruction.signed_immediate() << 2;
                (is_likely(instruction).into(), distance.wrapping_add(4))
            }
            Operation::J | Operation::Jal => (0, instruction.0 << 6 >> 4),
            Operation::NotDecoded
            | Operation::Other
            | Operation::Multiplier
            | Operation::Part
            | Operation::Bits
            | Operation::Fpu
            | Operation::Vfpu
            | Operation::Addu
            | Operation::Subu
            | Operation::And
            | Operation::Or
            | Operation::Xor
            | Operation::Nor
            | Operation::Slt
            | Operation::Sltu
            | Operation::Movz
            | Operation::Movn
            | Operation::Max
            | Operation::Min
            | Operation::Sllv
            | Operation::Srlv
            | Operation::Srav
            | Operation::Jr
            | Operation::Jalr => (instruction.rd(), instruction.0),
        };
        Self {
            operation,
            rs: instruction.rs() as u8,
            rt: instruction.rt() as u8,
            rd: rd as u8,
            value,
        }
    }
}

/// The two low bits of the offset have a different function.
fn vector_offset(instruction: Instruction) -> u32 {
    instruction.signed_immediate() & !3
}

fn is_likely(instruction: Instruction) -> bool {
    if instruction.opcode() == opcode::COMPARE_ZERO {
        instruction.rt() & LIKELY != 0
    } else {
        instruction.opcode() & LIKELY_OPCODE != 0
    }
}

fn operation(instruction: Instruction) -> Operation {
    match instruction.opcode() {
        opcode::SPECIAL => special(instruction),
        // The forms with a link are rare.
        opcode::COMPARE_ZERO if instruction.rt() & !(LIKELY | NOT_NEGATIVE) == 0 => {
            if instruction.rt() & NOT_NEGATIVE == 0 {
                Operation::Bltz
            } else {
                Operation::Bgez
            }
        }
        opcode::J => Operation::J,
        opcode::JAL => Operation::Jal,
        opcode::BEQ | opcode::BEQL => Operation::Beq,
        opcode::BNE | opcode::BNEL => Operation::Bne,
        opcode::BLEZ | opcode::BLEZL => Operation::Blez,
        opcode::BGTZ | opcode::BGTZL => Operation::Bgtz,
        opcode::ADDIU => Operation::Addiu,
        opcode::SLTI => Operation::Slti,
        opcode::SLTIU => Operation::Sltiu,
        opcode::ANDI => Operation::Andi,
        opcode::ORI => Operation::Ori,
        opcode::XORI => Operation::Xori,
        opcode::LUI => Operation::Lui,
        opcode::LB => Operation::Lb,
        opcode::LBU => Operation::Lbu,
        opcode::LH => Operation::Lh,
        opcode::LHU => Operation::Lhu,
        opcode::LW => Operation::Lw,
        opcode::SB => Operation::Sb,
        opcode::SH => Operation::Sh,
        opcode::SW => Operation::Sw,
        opcode::COP1 if instruction.rs() != WRITE_CONTROL => Operation::Fpu,
        opcode::LWC1 => Operation::Lwc1,
        opcode::SWC1 => Operation::Swc1,
        opcode::LV_S => Operation::LvS,
        opcode::SV_S => Operation::SvS,
        opcode::LV_Q if instruction.0 & SECOND_TYPE == 0 => Operation::LvQ,
        opcode::SV_Q if instruction.0 & SECOND_TYPE == 0 => Operation::SvQ,
        opcode::LWL | opcode::LWR | opcode::SWL | opcode::SWR => Operation::Part,
        opcode::SPECIAL3 => Operation::Bits,
        opcode::COP2
        | opcode::VFPU0
        | opcode::VFPU1
        | opcode::VFPU3
        | opcode::VFPU4
        | opcode::VFPU5
        | opcode::VFPU6
        | opcode::VFPU7 => Operation::Vfpu,
        _ => Operation::Other,
    }
}

fn special(instruction: Instruction) -> Operation {
    match instruction.function() {
        function::MFHI..=function::MTLO | function::MULT..=function::MADDU => Operation::Multiplier,
        function::ADDU => Operation::Addu,
        function::SUBU => Operation::Subu,
        function::AND => Operation::And,
        function::OR => Operation::Or,
        function::XOR => Operation::Xor,
        function::NOR => Operation::Nor,
        function::SLT => Operation::Slt,
        function::SLTU => Operation::Sltu,
        function::MOVZ => Operation::Movz,
        function::MOVN => Operation::Movn,
        function::MAX => Operation::Max,
        function::MIN => Operation::Min,
        function::SLLV => Operation::Sllv,
        // Bit 0 of the shift selects a rotation.
        function::SRLV if instruction.shift() & 1 == 0 => Operation::Srlv,
        function::SRAV => Operation::Srav,
        function::SLL => Operation::Sll,
        // Bit 0 of `rs` selects a rotation.
        function::SRL if instruction.rs() & 1 == 0 => Operation::Srl,
        function::SRL => Operation::Rotr,
        function::SRA => Operation::Sra,
        function::JR => Operation::Jr,
        function::JALR => Operation::Jalr,
        _ => Operation::Other,
    }
}
