//! The instructions of the FPU. The host calculates with the same format, so its result is exact for
//! usual operands. This code finds the inexact exception itself. A call of the present function does
//! each rare case: NaN, infinity, a denormal, and a result that is too large or too small.
//! See docs/jit.md#fpu

use crate::{
    context,
    emitter::{Emitter, Status},
};
use cranelift_codegen::ir::{
    self, BlockArg, InstBuilder, MemFlagsData, Value,
    condcodes::{FloatCC, IntCC},
    types::{F32, F64, I32},
};
use psp_core::cpu::Decoded;

const SIGN: u32 = 1 << 31;
const EXPONENT: u32 = 0x7F80_0000;
const ONE_EXPONENT: u32 = 1 << 23;
const CONDITION_BIT: u32 = 23;
/// The places of the inexact exception in the status register.
const INEXACT_CAUSE_BIT: u32 = 12;
const INEXACT_FLAG_BIT: u32 = 2;
/// 2^31 as a number.
const TOO_LARGE_FOR_INTEGER: u32 = 0x4F00_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    ToCpu,
    ControlToCpu,
    FromCpu,
    Branch {
        is_true: bool,
        is_likely: bool,
    },
    Add,
    Subtract,
    Multiply,
    Divide,
    SquareRoot,
    Absolute,
    Move,
    Negate,
    /// The rounding of the instruction.
    ToInteger(ToInteger),
    FromInteger,
    Compare(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToInteger {
    Nearest,
    Zero,
    Up,
    Down,
}

impl Kind {
    /// Gives nothing for an instruction that does not exist.
    pub fn new(instruction: u32) -> Option<Self> {
        let function = instruction & 0x3F;
        let kind = match (instruction >> 21 & 0x1F, function) {
            (0x00, _) => Self::ToCpu,
            (0x02, _) => Self::ControlToCpu,
            (0x04, _) => Self::FromCpu,
            (0x08, _) => return Self::branch(instruction >> 16 & 0x1F),
            (0x10, 0x00) => Self::Add,
            (0x10, 0x01) => Self::Subtract,
            (0x10, 0x02) => Self::Multiply,
            (0x10, 0x03) => Self::Divide,
            (0x10, 0x04) => Self::SquareRoot,
            (0x10, 0x05) => Self::Absolute,
            (0x10, 0x06) => Self::Move,
            (0x10, 0x07) => Self::Negate,
            // The usual status rounds to nearest, so `cvt.w` is the same as `round.w`.
            (0x10, 0x0C | 0x24) => Self::ToInteger(ToInteger::Nearest),
            (0x10, 0x0D) => Self::ToInteger(ToInteger::Zero),
            (0x10, 0x0E) => Self::ToInteger(ToInteger::Up),
            (0x10, 0x0F) => Self::ToInteger(ToInteger::Down),
            (0x10, 0x30..=0x3F) => Self::Compare(function & 0xF),
            (0x14, 0x20) => Self::FromInteger,
            _ => return None,
        };
        Some(kind)
    }

    fn branch(kind: u32) -> Option<Self> {
        (kind <= 3).then_some(Self::Branch {
            is_true: kind & 1 != 0,
            is_likely: kind & 2 != 0,
        })
    }
}

/// The registers of an instruction.
struct Fields {
    word: u32,
    fs: usize,
    ft: usize,
    fd: usize,
}

/// A result of the usual path, and if it is not exact.
struct Computed {
    number: Value,
    is_inexact: Value,
}

impl Emitter<'_, '_> {
    /// The condition of a branch, and if it is likely.
    pub fn fpu_condition(&mut self, instruction: u32) -> (Value, bool) {
        let status = self.status();
        let condition = self.number(1 << CONDITION_BIT);
        let bit = self.builder.ins().band(status.others, condition);
        let Some(Kind::Branch { is_true, is_likely }) = Kind::new(instruction) else {
            return (bit, false);
        };
        let wanted = if is_true {
            IntCC::NotEqual
        } else {
            IntCC::Equal
        };
        let zero = self.number(0);
        (self.builder.ins().icmp(wanted, bit, zero), is_likely)
    }

    pub fn floating(&mut self, instruction: Decoded) {
        let word = instruction.value;
        let field = |first: u32| (word >> first & 0x1F) as usize;
        let fields = Fields {
            word,
            fs: field(11),
            ft: field(16),
            fd: field(6),
        };
        let Some(kind) = Kind::new(word) else { return };
        match kind {
            Kind::ToCpu => {
                let value = self.fpu_bits(fields.fs);
                self.set(fields.ft, value);
            }
            Kind::FromCpu => {
                let value = self.register(fields.ft);
                self.set_fpu_bits(fields.fs, value);
            }
            Kind::ControlToCpu => {
                self.write_fpu();
                let zero = self.number(0);
                let function = context::fpu as *const () as usize;
                let value = self.checked_call(function, word, zero);
                self.set(fields.ft, value);
            }
            Kind::Move => {
                let value = self.fpu_number(fields.fs);
                self.set_fpu_number(fields.fd, value);
            }
            Kind::Absolute | Kind::Negate => self.change_sign(kind, &fields),
            Kind::Add | Kind::Subtract => self.add(kind, &fields),
            Kind::Multiply => self.multiply_numbers(&fields),
            Kind::Divide => self.divide_numbers(&fields),
            Kind::SquareRoot => self.square_root(&fields),
            Kind::ToInteger(rounding) => self.convert_to_integer(rounding, &fields),
            Kind::FromInteger => self.convert_from_integer(&fields),
            Kind::Compare(predicate) => self.compare_numbers(predicate, &fields),
            Kind::Branch { .. } => {}
        }
    }

    /// Ends the usual path with its result, and makes the path with the call.
    fn finish_number(&mut self, fields: &Fields, slow: ir::Block, computed: &Computed) {
        let status = self.status();
        let status = self.record(status, computed.is_inexact);
        let after = self.builder.create_block();
        let result = self.builder.append_block_param(after, F32);
        self.join(fields, slow, after, computed.number, status);
        self.set_fpu_number(fields.fd, result);
    }

    /// The call and the usual path come together in `after`. Its first parameter is the result.
    fn join(
        &mut self,
        fields: &Fields,
        slow: ir::Block,
        after: ir::Block,
        value: Value,
        status: Status,
    ) {
        let kind = self.builder.func.dfg.value_type(value);
        let [others, cause] = [(); 2].map(|()| self.builder.append_block_param(after, I32));
        let results = [value, status.others, status.cause].map(BlockArg::Value);
        self.builder.ins().jump(after, &results);

        self.builder.switch_to_block(slow);
        self.write_fpu();
        let zero = self.number(0);
        let function = context::fpu as *const () as usize;
        self.checked_call(function, fields.word, zero);
        let value = self.load_fpu(kind, fields.fd);
        let status = self.load_status();
        let results = [value, status.others, status.cause].map(BlockArg::Value);
        self.builder.ins().jump(after, &results);

        self.builder.switch_to_block(after);
        self.set_status(Status { others, cause });
    }

    /// The status after an instruction whose only possible exception is `inexact`.
    fn record(&mut self, status: Status, is_inexact: Value) -> Status {
        let bit = self.builder.ins().uextend(I32, is_inexact);
        let distance = self.number(INEXACT_FLAG_BIT);
        let flag = self.builder.ins().ishl(bit, distance);
        let distance = self.number(INEXACT_CAUSE_BIT);
        Status {
            others: self.builder.ins().bor(status.others, flag),
            cause: self.builder.ins().ishl(bit, distance),
        }
    }

    /// Goes to `usual` if the exponent is not one of the `lowest` ones, infinity or NaN.
    fn branch_if_usual(&mut self, number: Value, lowest: u32, usual: ir::Block, other: ir::Block) {
        let bits = self.builder.ins().bitcast(I32, MemFlagsData::new(), number);
        let exponent = self.number(EXPONENT);
        let exponent = self.builder.ins().band(bits, exponent);
        let first = self.number(lowest * ONE_EXPONENT);
        let above = self.builder.ins().isub(exponent, first);
        let end = self.number(EXPONENT - lowest * ONE_EXPONENT);
        let code = IntCC::UnsignedLessThan;
        let is_usual = self.builder.ins().icmp(code, above, end);
        self.builder.ins().brif(is_usual, usual, &[], other, &[]);
    }

    fn add(&mut self, kind: Kind, fields: &Fields) {
        self.status();
        let a = self.fpu_number(fields.fs);
        let b = self.fpu_number(fields.ft);
        let b = if kind == Kind::Subtract {
            self.builder.ins().fneg(b)
        } else {
            b
        };
        let sum = self.builder.ins().fadd(a, b);
        let (usual, zero, slow) = (self.builder.create_block(), self.cold(), self.cold());
        self.branch_if_usual(sum, 1, usual, zero);
        // A sum that is zero is always exact.
        self.builder.switch_to_block(zero);
        let nothing = self.builder.ins().f32const(0.0);
        let is_zero = self.builder.ins().fcmp(FloatCC::Equal, sum, nothing);
        self.builder.ins().brif(is_zero, usual, &[], slow, &[]);

        self.builder.switch_to_block(usual);
        // The difference with the larger operand is exact, so one of these finds each lost bit.
        let rest_b = self.builder.ins().fsub(sum, a);
        let rest_a = self.builder.ins().fsub(sum, b);
        let lost_b = self.builder.ins().fcmp(FloatCC::NotEqual, rest_b, b);
        let lost_a = self.builder.ins().fcmp(FloatCC::NotEqual, rest_a, a);
        let is_inexact = self.builder.ins().bor(lost_a, lost_b);
        let computed = Computed {
            number: sum,
            is_inexact,
        };
        self.finish_number(fields, slow, &computed);
    }

    fn double(&mut self, number: Value) -> Value {
        self.builder.ins().fpromote(F64, number)
    }

    fn multiply_numbers(&mut self, fields: &Fields) {
        self.status();
        let a = self.fpu_number(fields.fs);
        let b = self.fpu_number(fields.ft);
        // The product of two numbers is exact in this format.
        let (a, b) = (self.double(a), self.double(b));
        let product = self.builder.ins().fmul(a, b);
        let number = self.builder.ins().fdemote(F32, product);
        let (usual, zero, slow) = (self.builder.create_block(), self.cold(), self.cold());
        self.branch_if_usual(number, 2, usual, zero);
        self.builder.switch_to_block(zero);
        let nothing = self.builder.ins().f64const(0.0);
        let is_zero = self.builder.ins().fcmp(FloatCC::Equal, product, nothing);
        self.builder.ins().brif(is_zero, usual, &[], slow, &[]);

        self.builder.switch_to_block(usual);
        let rounded = self.double(number);
        let is_inexact = self.builder.ins().fcmp(FloatCC::NotEqual, rounded, product);
        let computed = Computed { number, is_inexact };
        self.finish_number(fields, slow, &computed);
    }

    fn divide_numbers(&mut self, fields: &Fields) {
        self.status();
        let a = self.fpu_number(fields.fs);
        let b = self.fpu_number(fields.ft);
        let number = self.builder.ins().fdiv(a, b);
        let (usual, slow) = (self.builder.create_block(), self.cold());
        self.branch_if_usual(number, 2, usual, slow);
        self.builder.switch_to_block(usual);
        let [a, b, quotient] = [a, b, number].map(|value| self.double(value));
        let product = self.builder.ins().fmul(quotient, b);
        let is_inexact = self.builder.ins().fcmp(FloatCC::NotEqual, product, a);
        let computed = Computed { number, is_inexact };
        self.finish_number(fields, slow, &computed);
    }

    fn square_root(&mut self, fields: &Fields) {
        self.status();
        let a = self.fpu_number(fields.fs);
        let number = self.builder.ins().sqrt(a);
        let (usual, slow) = (self.builder.create_block(), self.cold());
        self.branch_if_usual(number, 2, usual, slow);
        self.builder.switch_to_block(usual);
        let [a, root] = [a, number].map(|value| self.double(value));
        let square = self.builder.ins().fmul(root, root);
        let is_inexact = self.builder.ins().fcmp(FloatCC::NotEqual, square, a);
        let computed = Computed { number, is_inexact };
        self.finish_number(fields, slow, &computed);
    }

    fn magnitude(&mut self, bits: Value) -> Value {
        let mask = self.number(!SIGN);
        self.builder.ins().band(bits, mask)
    }

    /// `abs.s` and `neg.s`. Only a NaN can have an exception.
    fn change_sign(&mut self, kind: Kind, fields: &Fields) {
        self.status();
        let bits = self.fpu_bits(fields.fs);
        let magnitude = self.magnitude(bits);
        let infinity = self.number(EXPONENT);
        let code = IntCC::UnsignedLessThanOrEqual;
        let is_number = self.builder.ins().icmp(code, magnitude, infinity);
        let (usual, slow) = (self.builder.create_block(), self.cold());
        self.builder.ins().brif(is_number, usual, &[], slow, &[]);
        self.builder.switch_to_block(usual);
        let result = if kind == Kind::Absolute {
            magnitude
        } else {
            let sign = self.number(SIGN);
            self.builder.ins().bxor(bits, sign)
        };
        self.finish_bits(fields, slow, result, None);
    }

    fn finish_bits(
        &mut self,
        fields: &Fields,
        slow: ir::Block,
        bits: Value,
        is_inexact: Option<Value>,
    ) {
        let status = self.status();
        let status = if let Some(is_inexact) = is_inexact {
            self.record(status, is_inexact)
        } else {
            let cause = self.number(0);
            Status { cause, ..status }
        };
        let after = self.builder.create_block();
        let result = self.builder.append_block_param(after, I32);
        self.join(fields, slow, after, bits, status);
        self.set_fpu_bits(fields.fd, result);
    }

    fn convert_to_integer(&mut self, rounding: ToInteger, fields: &Fields) {
        self.status();
        let bits = self.fpu_bits(fields.fs);
        let number = self.fpu_number(fields.fs);
        let magnitude = self.magnitude(bits);
        let end = self.number(TOO_LARGE_FOR_INTEGER);
        let code = IntCC::UnsignedLessThan;
        let is_small = self.builder.ins().icmp(code, magnitude, end);
        let (usual, slow) = (self.builder.create_block(), self.cold());
        self.builder.ins().brif(is_small, usual, &[], slow, &[]);
        self.builder.switch_to_block(usual);
        let rounded = match rounding {
            ToInteger::Nearest => self.builder.ins().nearest(number),
            ToInteger::Zero => self.builder.ins().trunc(number),
            ToInteger::Up => self.builder.ins().ceil(number),
            ToInteger::Down => self.builder.ins().floor(number),
        };
        let integer = self.builder.ins().fcvt_to_sint_sat(I32, rounded);
        let is_inexact = self.builder.ins().fcmp(FloatCC::NotEqual, rounded, number);
        self.finish_bits(fields, slow, integer, Some(is_inexact));
    }

    fn convert_from_integer(&mut self, fields: &Fields) {
        let integer = self.fpu_bits(fields.fs);
        let number = self.builder.ins().fcvt_from_sint(F32, integer);
        let exact = self.builder.ins().fcvt_from_sint(F64, integer);
        let rounded = self.double(number);
        let is_inexact = self.builder.ins().fcmp(FloatCC::NotEqual, rounded, exact);
        let status = self.status();
        let status = self.record(status, is_inexact);
        self.set_status(status);
        self.set_fpu_number(fields.fd, number);
    }

    fn compare_numbers(&mut self, predicate: u32, fields: &Fields) {
        self.status();
        let a = self.fpu_number(fields.fs);
        let b = self.fpu_number(fields.ft);
        let is_ordered = self.builder.ins().fcmp(FloatCC::Ordered, a, b);
        let (usual, slow) = (self.builder.create_block(), self.cold());
        let after = self.builder.create_block();
        self.builder.ins().brif(is_ordered, usual, &[], slow, &[]);

        self.builder.switch_to_block(usual);
        let condition = match predicate >> 1 & 3 {
            0 => self.number(0),
            relation => {
                let code = match relation {
                    1 => FloatCC::Equal,
                    2 => FloatCC::LessThan,
                    _ => FloatCC::LessThanOrEqual,
                };
                let result = self.builder.ins().fcmp(code, a, b);
                self.builder.ins().uextend(I32, result)
            }
        };
        let status = self.status();
        let mask = self.number(!(1 << CONDITION_BIT));
        let others = self.builder.ins().band(status.others, mask);
        let distance = self.number(CONDITION_BIT);
        let bit = self.builder.ins().ishl(condition, distance);
        let status = Status {
            others: self.builder.ins().bor(others, bit),
            cause: self.number(0),
        };
        // The first parameter has no use, because a comparison changes only the status.
        self.builder.append_block_param(after, I32);
        self.join(fields, slow, after, bit, status);
    }
}
