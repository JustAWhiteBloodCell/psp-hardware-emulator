//! The instructions of the VFPU, without its loads and stores. The frequent ones are machine code,
//! and the present function does the others. The registers of the VFPU stay in the memory between
//! two instructions. See docs/hardware/vfpu.md and docs/jit.md#vfpu

use crate::{
    context::{self, Context},
    emitter::Emitter,
    lanes::{Calculation, Write},
};
use cranelift_codegen::ir::{InstBuilder, MemFlagsData, Value, condcodes::IntCC, types::I64};
use psp_core::{
    cpu::Decoded,
    vfpu::{ALL_LANES, Constant, Destination, Limit, Prefixes, Size, Source, Vector, Vfpu},
};
use std::mem::offset_of;

/// Bits 26 to 31 of the instructions.
mod opcode {
    pub const COPROCESSOR: u32 = 0x12;
    pub const VECTORS_1: u32 = 0x18;
    pub const VECTORS_2: u32 = 0x19;
    pub const VECTORS_3: u32 = 0x1B;
    pub const VECTOR: u32 = 0x34;
    pub const PREFIX: u32 = 0x37;
    pub const MATRIX: u32 = 0x3C;
}

/// The bits of `rs` in a coprocessor instruction.
mod coprocessor {
    pub const FROM_VFPU: u32 = 3;
    pub const TO_VFPU: u32 = 7;
    pub const BRANCH: u32 = 8;
}

/// The interpreter does a branch.
pub fn is_known(instruction: u32) -> bool {
    kind(instruction) != Some(coprocessor::BRANCH)
}

/// The bits of `rs`, if the instruction uses the CPU.
fn kind(instruction: u32) -> Option<u32> {
    (instruction >> 26 == opcode::COPROCESSOR).then_some(instruction >> 21 & 0x1F)
}

/// What the machine code does for an instruction that uses the prefixes.
struct Plan {
    calculation: Calculation,
    d: Destination,
}

impl Emitter<'_, '_> {
    pub fn vector(&mut self, instruction: Decoded) {
        let word = instruction.value;
        match word >> 26 {
            opcode::COPROCESSOR => self.move_or_call(instruction),
            opcode::PREFIX if word >> 24 & 3 != 3 => self.set_prefix(word),
            opcode::PREFIX
            | opcode::VECTORS_1
            | opcode::VECTORS_2
            | opcode::VECTORS_3
            | opcode::VECTOR => {
                let prefixes = self.known_prefixes();
                if let Some(plan) = Plan::new(word, prefixes) {
                    self.calculate(word, &plan, prefixes);
                } else {
                    self.call_vfpu(instruction);
                }
                self.prefixes = Some(Prefixes::default());
            }
            opcode::MATRIX => {
                self.call_vfpu(instruction);
                self.prefixes = Some(Prefixes::default());
            }
            _ => {
                self.call_vfpu(instruction);
            }
        }
    }

    fn call_vfpu(&mut self, instruction: Decoded) -> Value {
        let rt = self.register(instruction.rt.into());
        let function = context::vfpu as *const () as usize;
        self.checked_call(function, instruction.value, rt)
    }

    /// `mfv`, `mtv`, `mfvc` and `mtvc`. The last two use the control registers, so they are calls.
    fn move_or_call(&mut self, instruction: Decoded) {
        const NOT_A_REGISTER: u32 = 0xFF80;
        let word = instruction.value;
        let is_register = word & NOT_A_REGISTER == 0;
        let register = instruction.value as u8 & 0x7F;
        let rt = instruction.rt.into();
        match kind(word) {
            Some(coprocessor::FROM_VFPU) if is_register => {
                let value = self.read_vfpu(register, Size::Single)[0];
                self.set(rt, value);
            }
            Some(coprocessor::TO_VFPU) if is_register => {
                let value = self.register(rt);
                self.write_vfpu(register, Size::Single, &[value]);
            }
            Some(coprocessor::FROM_VFPU) => {
                let value = self.call_vfpu(instruction);
                self.set(rt, value);
            }
            _ => {
                self.call_vfpu(instruction);
                // It can write a prefix.
                self.prefixes = None;
            }
        }
    }

    pub fn vfpu_pointer(&mut self) -> Value {
        self.read(I64, offset_of!(Context, vfpu))
    }

    /// `vpfxs`, `vpfxt` and `vpfxd`.
    fn set_prefix(&mut self, word: u32) {
        let Prefixes { s, t, d } = self.known_prefixes();
        let prefixes = match word >> 24 & 3 {
            0 => Prefixes {
                s: Source::new(word),
                t,
                d,
            },
            1 => Prefixes {
                s,
                t: Source::new(word),
                d,
            },
            _ => Prefixes {
                s,
                t,
                d: Destination::new(word),
            },
        };
        self.write_prefixes(prefixes);
        self.prefixes = Some(prefixes);
    }

    /// Writes only the parts that change.
    fn write_prefixes(&mut self, prefixes: Prefixes) {
        let old = self.known_prefixes();
        for ((old, new), offset) in bits(old)
            .into_iter()
            .zip(bits(prefixes))
            .zip(Vfpu::PREFIXES)
        {
            if old != new {
                let vfpu = self.vfpu_pointer();
                let new = self.number(new);
                let flags = MemFlagsData::trusted();
                self.builder.ins().store(flags, new, vfpu, offset as i32);
            }
        }
    }

    /// The block continues only if the prefixes at its start have no effect. The prefix instructions
    /// are almost always in the same block as the instruction that uses them.
    fn known_prefixes(&mut self) -> Prefixes {
        if let Some(prefixes) = self.prefixes {
            return prefixes;
        }
        let usual = Prefixes::default();
        let vfpu = self.vfpu_pointer();
        let mut differences = self.number(0);
        for (offset, usual) in Vfpu::PREFIXES.into_iter().zip(bits(usual)) {
            let flags = MemFlagsData::trusted();
            let kind = cranelift_codegen::ir::types::I32;
            let value = self.builder.ins().load(kind, flags, vfpu, offset as i32);
            let usual = self.number(usual);
            let difference = self.builder.ins().bxor(value, usual);
            differences = self.builder.ins().bor(differences, difference);
        }
        let zero = self.number(0);
        let is_usual = self.builder.ins().icmp(IntCC::Equal, differences, zero);
        self.continue_if(is_usual);
        self.prefixes = Some(usual);
        usual
    }

    fn calculate(&mut self, word: u32, plan: &Plan, prefixes: Prefixes) {
        let (result, is_rare) = self.emit_calculation(&plan.calculation);
        let after = is_rare.map(|is_rare| {
            let (usual, slow, after) = (
                self.builder.create_block(),
                self.cold(),
                self.builder.create_block(),
            );
            self.builder.ins().brif(is_rare, slow, &[], usual, &[]);
            self.builder.switch_to_block(slow);
            let zero = self.number(0);
            let function = context::vfpu as *const () as usize;
            self.checked_call(function, word, zero);
            self.builder.ins().jump(after, &[]);
            self.builder.switch_to_block(usual);
            after
        });
        self.write_result(&Write {
            to: plan.calculation.to,
            d: plan.d,
            result,
        });
        if prefixes != Prefixes::default() {
            self.write_prefixes(Prefixes::default());
        }
        if let Some(after) = after {
            self.builder.ins().jump(after, &[]);
            self.builder.switch_to_block(after);
        }
    }
}

fn bits(prefixes: Prefixes) -> [u32; 3] {
    let Prefixes { s, t, d } = prefixes;
    [s.bits(), t.bits(), d.bits()]
}

/// Bits 23 to 31 of the instructions with two operands.
mod two {
    pub const VADD: u32 = 0x0C0;
    pub const VSUB: u32 = 0x0C1;
    pub const VMUL: u32 = 0x0C8;
    pub const VSCL: u32 = 0x0CA;
    pub const VCRS: u32 = 0x0CD;
    pub const VMIN: u32 = 0x0DA;
    pub const VMAX: u32 = 0x0DB;
}

/// Bits 16 to 25 of the instructions with one operand.
mod one {
    pub const VMOV: u32 = 0x000;
    pub const VABS: u32 = 0x001;
    pub const VNEG: u32 = 0x002;
    pub const VIDT: u32 = 0x003;
    pub const VSAT0: u32 = 0x004;
    pub const VSAT1: u32 = 0x005;
    pub const VZERO: u32 = 0x006;
    pub const VONE: u32 = 0x007;
}

impl Plan {
    /// Gives nothing if the present function must do the instruction.
    fn new(word: u32, prefixes: Prefixes) -> Option<Self> {
        let plan = match word >> 26 {
            opcode::PREFIX => {
                let value = psp_core::vfpu::immediate(word);
                let to = Vector::new(word >> 16, Size::Single);
                Self {
                    calculation: Calculation::immediate(to, value),
                    d: prefixes.d,
                }
            }
            opcode::VECTOR => Self::with_one_operand(word, prefixes)?,
            _ => Self::with_two_operands(word, prefixes)?,
        };
        let lanes = 0..plan.calculation.to.size().lanes();
        let limit = plan.d.limit_number(0);
        let has_one_limit = lanes
            .into_iter()
            .all(|lane| plan.d.limit_number(lane) == limit);
        has_one_limit.then_some(plan)
    }

    fn with_one_operand(word: u32, prefixes: Prefixes) -> Option<Self> {
        let Prefixes { s, d, .. } = prefixes;
        let size = Size::of(word);
        let to = Vector::new(word, size);
        let zero = s.with_constant(ALL_LANES, Constant::Zero);
        let (s, d, has_operand) = match word >> 16 & 0x3FF {
            one::VMOV => (s, d, true),
            one::VABS => (s.with_absolute(ALL_LANES), d, true),
            one::VNEG => (s.with_negative(ALL_LANES), d, true),
            one::VSAT0 => (s, d.with_limit(Limit::From0), true),
            one::VSAT1 => (s, d.with_limit(Limit::FromMinus1), true),
            one::VZERO => (zero, d, false),
            one::VONE => (s.with_constant(ALL_LANES, Constant::One), d, false),
            one::VIDT if size == Size::Quad => {
                (zero.with_constant(1 << to.line(), Constant::One), d, false)
            }
            _ => return None,
        };
        if !has_operand && word & 0x7F00 != 0 {
            return None;
        }
        let from = Vector::new(word >> 8, size);
        let calculation = Calculation::new_move(to, (from, s))?;
        Some(Self { calculation, d })
    }

    fn with_two_operands(word: u32, prefixes: Prefixes) -> Option<Self> {
        use crate::lanes::{
            Number::{Add, Multiply, Subtract},
            Operation::{Maximum, Minimum, Number},
        };
        let Prefixes { s, t, d } = prefixes;
        let size = Size::of(word);
        let usual = (s, t, size);
        let (operation, (s, t, t_size)) = match word >> 23 {
            two::VADD => (Number(Add), usual),
            two::VSUB => (Number(Subtract), usual),
            two::VMUL => (Number(Multiply), usual),
            two::VMIN => (Minimum, usual),
            two::VMAX => (Maximum, usual),
            two::VSCL => (Number(Multiply), (s, t.with_lanes([0; 4]), Size::Single)),
            two::VCRS if size == Size::Triple => {
                let lanes = (s.with_lanes([1, 2, 0]), t.with_lanes([2, 0, 1]), size);
                (Number(Multiply), lanes)
            }
            _ => return None,
        };
        let s = (Vector::new(word >> 8, size), s);
        let t = (Vector::new(word >> 16, t_size), t);
        let calculation = Calculation::new(operation, Vector::new(word, size), s, t)?;
        Some(Self { calculation, d })
    }
}
