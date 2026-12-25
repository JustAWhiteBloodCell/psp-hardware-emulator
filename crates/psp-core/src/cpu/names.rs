//! The numbers of the instructions. See docs/hardware/cpu.md#instructions

/// Bits 26 to 31 of each instruction.
pub mod opcode {
    pub const SPECIAL: u32 = 0x00;
    pub const COMPARE_ZERO: u32 = 0x01;
    pub const J: u32 = 0x02;
    pub const JAL: u32 = 0x03;
    pub const BEQ: u32 = 0x04;
    pub const BNE: u32 = 0x05;
    pub const BLEZ: u32 = 0x06;
    pub const BGTZ: u32 = 0x07;
    pub const ADDI: u32 = 0x08;
    pub const ADDIU: u32 = 0x09;
    pub const SLTI: u32 = 0x0A;
    pub const SLTIU: u32 = 0x0B;
    pub const ANDI: u32 = 0x0C;
    pub const ORI: u32 = 0x0D;
    pub const XORI: u32 = 0x0E;
    pub const LUI: u32 = 0x0F;
    pub const COP0: u32 = 0x10;
    pub const COP1: u32 = 0x11;
    pub const COP2: u32 = 0x12;
    pub const BEQL: u32 = 0x14;
    pub const BNEL: u32 = 0x15;
    pub const BLEZL: u32 = 0x16;
    pub const BGTZL: u32 = 0x17;
    pub const VFPU0: u32 = 0x18;
    pub const VFPU1: u32 = 0x19;
    pub const MFVME: u32 = 0x1A;
    pub const VFPU3: u32 = 0x1B;
    pub const SPECIAL2: u32 = 0x1C;
    pub const SPECIAL3: u32 = 0x1F;
    pub const LB: u32 = 0x20;
    pub const LH: u32 = 0x21;
    pub const LWL: u32 = 0x22;
    pub const LW: u32 = 0x23;
    pub const LBU: u32 = 0x24;
    pub const LHU: u32 = 0x25;
    pub const LWR: u32 = 0x26;
    pub const SB: u32 = 0x28;
    pub const SH: u32 = 0x29;
    pub const SWL: u32 = 0x2A;
    pub const SW: u32 = 0x2B;
    pub const MTVME: u32 = 0x2C;
    pub const SWR: u32 = 0x2E;
    pub const CACHE: u32 = 0x2F;
    pub const LL: u32 = 0x30;
    pub const LWC1: u32 = 0x31;
    pub const LV_S: u32 = 0x32;
    pub const VFPU4: u32 = 0x34;
    pub const LVL_Q: u32 = 0x35;
    pub const LV_Q: u32 = 0x36;
    pub const VFPU5: u32 = 0x37;
    pub const SC: u32 = 0x38;
    pub const SWC1: u32 = 0x39;
    pub const SV_S: u32 = 0x3A;
    pub const VFPU6: u32 = 0x3C;
    pub const SVL_Q: u32 = 0x3D;
    pub const SV_Q: u32 = 0x3E;
    pub const VFPU7: u32 = 0x3F;
}

/// Bits 0 to 5 of an instruction with opcode `SPECIAL`.
pub mod function {
    pub const SLL: u32 = 0x00;
    pub const SRL: u32 = 0x02;
    pub const SRA: u32 = 0x03;
    pub const SLLV: u32 = 0x04;
    pub const SRLV: u32 = 0x06;
    pub const SRAV: u32 = 0x07;
    pub const JR: u32 = 0x08;
    pub const JALR: u32 = 0x09;
    pub const MOVZ: u32 = 0x0A;
    pub const MOVN: u32 = 0x0B;
    pub const SYSCALL: u32 = 0x0C;
    pub const BREAK: u32 = 0x0D;
    pub const SYNC: u32 = 0x0F;
    pub const MFHI: u32 = 0x10;
    pub const MTHI: u32 = 0x11;
    pub const MFLO: u32 = 0x12;
    pub const MTLO: u32 = 0x13;
    pub const CLZ: u32 = 0x16;
    pub const CLO: u32 = 0x17;
    pub const MULT: u32 = 0x18;
    pub const MULTU: u32 = 0x19;
    pub const DIV: u32 = 0x1A;
    pub const DIVU: u32 = 0x1B;
    pub const MADD: u32 = 0x1C;
    pub const MADDU: u32 = 0x1D;
    pub const ADD: u32 = 0x20;
    pub const ADDU: u32 = 0x21;
    pub const SUB: u32 = 0x22;
    pub const SUBU: u32 = 0x23;
    pub const AND: u32 = 0x24;
    pub const OR: u32 = 0x25;
    pub const XOR: u32 = 0x26;
    pub const NOR: u32 = 0x27;
    pub const SLT: u32 = 0x2A;
    pub const SLTU: u32 = 0x2B;
    pub const MAX: u32 = 0x2C;
    pub const MIN: u32 = 0x2D;
    pub const MSUB: u32 = 0x2E;
    pub const MSUBU: u32 = 0x2F;
}

/// Bits 0 to 5 of an instruction with opcode `SPECIAL3`.
pub mod function3 {
    pub const EXT: u32 = 0x00;
    pub const INS: u32 = 0x04;
    pub const NO_EFFECT: u32 = 0x18;
    pub const REORDER: u32 = 0x20;
}

/// Bits 0 to 5 of an instruction with opcode `SPECIAL2`.
pub mod special2 {
    pub const HALT: u32 = 0x00;
    pub const MFIC: u32 = 0x24;
    pub const MTIC: u32 = 0x26;
}

/// Bits 21 to 25 of an instruction with opcode `COP0`.
pub mod move0 {
    pub const MFC0: u32 = 0;
    pub const CFC0: u32 = 2;
    pub const MTC0: u32 = 4;
    pub const CTC0: u32 = 6;
}

/// Bits 16 to 20 of `cache`. I is the instruction cache, and D is the data cache.
pub mod cache {
    pub const LOAD_TAG_I0: u32 = 0x00;
    pub const STORE_TAG_I0: u32 = 0x01;
    pub const LOAD_TAG_I1: u32 = 0x02;
    pub const STORE_TAG_I1: u32 = 0x03;
    pub const INVALIDATE_I: u32 = 0x04;
    pub const HIT_INVALIDATE_I: u32 = 0x08;
    pub const FILL_I: u32 = 0x0A;
    pub const LOAD_TAG_D0: u32 = 0x10;
    pub const STORE_TAG_D0: u32 = 0x11;
    pub const LOAD_TAG_D1: u32 = 0x12;
    pub const STORE_TAG_D1: u32 = 0x13;
    pub const WRITE_BACK_INVALIDATE_D: u32 = 0x14;
    pub const CREATE_DIRTY_D: u32 = 0x18;
    pub const HIT_WRITE_BACK_INVALIDATE_D: u32 = 0x1B;
    pub const FILL_D: u32 = 0x1E;
}
