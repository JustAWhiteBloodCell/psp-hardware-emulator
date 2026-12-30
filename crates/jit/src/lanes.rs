//! Calculates all lanes of a VFPU vector at the same time. A vector with one lane uses the usual
//! numbers of the host. Lanes that the vector does not have contain any value.

use crate::emitter::{Emitter, NOT_ALIGNED};
use cranelift_codegen::ir::{
    InstBuilder, MemFlagsData, Type, Value,
    condcodes::IntCC,
    types::{F32, F32X4, I32, I32X4},
};
use psp_core::vfpu::{Destination, Limit, Origin, Size, Source, Vector, Vfpu};

const SIGN: u32 = 1 << 31;
const ONE: u32 = 0x3F80_0000;
const INFINITY: u32 = 0x7F80_0000;
const SMALLEST_NORMAL: u32 = 0x0080_0000;
/// The number of registers.
const REGISTERS: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Number {
    Add,
    Subtract,
    Multiply,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Number(Number),
    Minimum,
    Maximum,
}

/// One lane of an operand.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lane {
    Constant(u32),
    Register { place: usize, mask: u32, sign: u32 },
}

type Operand = Vec<Lane>;

pub struct Calculation {
    pub to: Vector,
    s: Operand,
    /// A move has no second operand.
    other: Option<(Operation, Operand)>,
}

pub struct Write {
    pub to: Vector,
    pub d: Destination,
    pub result: Value,
}

impl Calculation {
    pub fn immediate(to: Vector, value: u32) -> Self {
        Self {
            to,
            s: vec![Lane::Constant(value)],
            other: None,
        }
    }

    /// Gives nothing if a lane has no value.
    pub fn new_move(to: Vector, s: (Vector, Source)) -> Option<Self> {
        let s = operand(s, to.size())?;
        Some(Self { to, s, other: None })
    }

    pub fn new(
        operation: Operation,
        to: Vector,
        s: (Vector, Source),
        t: (Vector, Source),
    ) -> Option<Self> {
        let (s, t) = (operand(s, to.size())?, operand(t, to.size())?);
        let other = Some((operation, t));
        Some(Self { to, s, other })
    }
}

fn operand((from, source): (Vector, Source), size: Size) -> Option<Operand> {
    let places: Vec<_> = from.places().collect();
    let lane = |lane| match source.origin(lane) {
        Origin::Constant(value) => Some(Lane::Constant(value)),
        Origin::Register { lane, mask, sign } => {
            let place = *places.get(lane)?;
            Some(Lane::Register { place, mask, sign })
        }
    };
    (0..size.lanes()).map(lane).collect()
}

/// The first register, if one load of four registers gives all lanes.
fn column(operand: &Operand) -> Option<usize> {
    let Lane::Register { place: first, .. } = *operand.first()? else {
        return None;
    };
    let usual = |lane| Lane::Register {
        place: first + lane,
        mask: !0,
        sign: 0,
    };
    let is_column = operand
        .iter()
        .enumerate()
        .all(|(lane, is)| *is == usual(lane));
    (is_column && operand.len() > 1 && first + 4 <= REGISTERS).then_some(first)
}

fn offset(place: usize) -> i32 {
    (Vfpu::REGISTERS + 4 * place) as i32
}

impl Emitter<'_, '_> {
    /// Gives the bits of the result. The second value is not zero if the present function must
    /// calculate, because a number is rare.
    pub fn emit_calculation(&mut self, calculation: &Calculation) -> (Value, Option<Value>) {
        let s = self.read_operand(&calculation.s);
        let Some((operation, t)) = &calculation.other else {
            return (s, None);
        };
        let t = self.read_operand(t);
        match operation {
            Operation::Minimum | Operation::Maximum => {
                let (a, b) = (self.order(s), self.order(t));
                let code = if *operation == Operation::Minimum {
                    IntCC::SignedLessThan
                } else {
                    IntCC::SignedGreaterThan
                };
                let is_s = self.builder.ins().icmp(code, a, b);
                (self.choose(is_s, s, t), None)
            }
            Operation::Number(operation) => {
                let result = self.calculate_numbers(*operation, s, t);
                let is_rare = self.has_rare_number([s, t], result, calculation.to.size());
                (result, Some(is_rare))
            }
        }
    }

    fn calculate_numbers(&mut self, operation: Number, s: Value, t: Value) -> Value {
        let bits = self.type_of(s);
        let numbers = if bits == I32 { F32 } else { F32X4 };
        let flags = MemFlagsData::new();
        let s = self.builder.ins().bitcast(numbers, flags, s);
        let t = self.builder.ins().bitcast(numbers, flags, t);
        let result = match operation {
            Number::Subtract => self.builder.ins().fsub(s, t),
            Number::Multiply => self.builder.ins().fmul(s, t),
            Number::Add => self.builder.ins().fadd(s, t),
        };
        self.builder.ins().bitcast(bits, flags, result)
    }

    /// The VFPU uses zero for a denormal operand, and gives its own NaN. The host does not, so the
    /// present function does these. A result near the smallest number also goes there.
    fn has_rare_number(&mut self, operands: [Value; 2], result: Value, size: Size) -> Value {
        let kind = self.type_of(result);
        let [a, b] = operands.map(|value| self.is_small(value, SMALLEST_NORMAL));
        let small = self.is_small(result, 2 * SMALLEST_NORMAL);
        let magnitude = self.lanes_magnitude(result);
        let infinity = self.all(kind, INFINITY);
        let code = IntCC::SignedGreaterThan;
        let is_nan = self.builder.ins().icmp(code, magnitude, infinity);
        let operands = self.builder.ins().bor(a, b);
        let results = self.builder.ins().bor(small, is_nan);
        let is_rare = self.builder.ins().bor(operands, results);
        match size {
            Size::Single => is_rare,
            Size::Quad => self.builder.ins().vany_true(is_rare),
            Size::Pair | Size::Triple => {
                let used = self.first_lanes(size.lanes());
                let is_rare = self.builder.ins().band(is_rare, used);
                self.builder.ins().vany_true(is_rare)
            }
        }
    }

    /// Finds a magnitude from 1 to `end` - 1. A zero is usual.
    fn is_small(&mut self, bits: Value, end: u32) -> Value {
        let kind = self.type_of(bits);
        let magnitude = self.lanes_magnitude(bits);
        let one = self.all(kind, 1);
        let below = self.builder.ins().isub(magnitude, one);
        let end = self.all(kind, end - 1);
        let code = IntCC::UnsignedLessThan;
        self.builder.ins().icmp(code, below, end)
    }

    fn lanes_magnitude(&mut self, bits: Value) -> Value {
        let mask = self.all(self.type_of(bits), !SIGN);
        self.builder.ins().band(bits, mask)
    }

    /// An integer for each number, in the sequence of the VFPU. See docs/hardware/vfpu.md
    fn order(&mut self, bits: Value) -> Value {
        let kind = self.type_of(bits);
        let magnitude = self.lanes_magnitude(bits);
        let (smallest, zero) = (self.all(kind, SMALLEST_NORMAL), self.all(kind, 0));
        let code = IntCC::SignedLessThan;
        let is_zero = self.builder.ins().icmp(code, magnitude, smallest);
        let magnitude = self.choose(is_zero, zero, magnitude);
        let opposite = self.builder.ins().ineg(magnitude);
        let is_negative = self.builder.ins().icmp(code, bits, zero);
        self.choose(is_negative, opposite, magnitude)
    }

    pub fn write_result(&mut self, write: &Write) {
        let Write { to, d, result } = *write;
        let result = self.limit(result, d.limit_number(0));
        let vfpu = self.vfpu_pointer();
        let flags = MemFlagsData::trusted();
        let places: Vec<_> = to.places().collect();
        let is_complete = (0..places.len()).all(|lane| !d.is_kept(lane));
        let is_column = places.windows(2).all(|pair| pair[1] == pair[0] + 1);
        if places.len() == 4 && is_complete && is_column {
            let first = offset(places[0]);
            self.builder.ins().store(NOT_ALIGNED, result, vfpu, first);
            return;
        }
        for (lane, place) in places.iter().enumerate() {
            if d.is_kept(lane) {
                continue;
            }
            let value = if places.len() == 1 {
                result
            } else {
                self.builder.ins().extractlane(result, lane as u8)
            };
            self.builder.ins().store(flags, value, vfpu, offset(*place));
        }
    }

    /// The same as `limit` of the prefix D. A NaN stays.
    fn limit(&mut self, bits: Value, limit: u32) -> Value {
        const FROM_0: u32 = Limit::From0 as u32;
        const FROM_MINUS_1: u32 = Limit::FromMinus1 as u32;
        if !matches!(limit, FROM_0 | FROM_MINUS_1) {
            return bits;
        }
        let kind = self.type_of(bits);
        let magnitude = self.lanes_magnitude(bits);
        let (one, sign) = (self.all(kind, ONE), self.all(kind, SIGN));
        let smaller = self.builder.ins().umin(magnitude, one);
        let sign = self.builder.ins().band(bits, sign);
        let mut result = self.builder.ins().bor(sign, smaller);
        if limit == FROM_0 {
            let zero = self.all(kind, 0);
            let code = IntCC::SignedLessThan;
            let is_negative = self.builder.ins().icmp(code, bits, zero);
            result = self.choose(is_negative, zero, result);
        }
        let infinity = self.all(kind, INFINITY);
        let code = IntCC::SignedGreaterThan;
        let is_nan = self.builder.ins().icmp(code, magnitude, infinity);
        self.choose(is_nan, bits, result)
    }

    fn read_operand(&mut self, operand: &Operand) -> Value {
        if let Some(first) = column(operand) {
            let vfpu = self.vfpu_pointer();
            let first = offset(first);
            return self.builder.ins().load(I32X4, NOT_ALIGNED, vfpu, first);
        }
        let first = self.read_lane(operand[0]);
        if operand.len() == 1 {
            return first;
        }
        let mut all = self.builder.ins().splat(I32X4, first);
        for (lane, value) in operand.iter().enumerate().skip(1) {
            if *value != operand[0] {
                let value = self.read_lane(*value);
                all = self.builder.ins().insertlane(all, value, lane as u8);
            }
        }
        all
    }

    fn read_lane(&mut self, lane: Lane) -> Value {
        let (place, mask, sign) = match lane {
            Lane::Constant(value) => return self.number(value),
            Lane::Register { place, mask, sign } => (place, mask, sign),
        };
        let vfpu = self.vfpu_pointer();
        let flags = MemFlagsData::trusted();
        let mut value = self.builder.ins().load(I32, flags, vfpu, offset(place));
        if mask != !0 {
            let mask = self.number(mask);
            value = self.builder.ins().band(value, mask);
        }
        if sign != 0 {
            let sign = self.number(sign);
            value = self.builder.ins().bxor(value, sign);
        }
        value
    }

    fn type_of(&self, value: Value) -> Type {
        self.builder.func.dfg.value_type(value)
    }

    /// The same number in each lane.
    fn all(&mut self, kind: Type, value: u32) -> Value {
        if kind == I32 {
            return self.number(value);
        }
        self.constant([value; 4])
    }

    fn first_lanes(&mut self, lanes: usize) -> Value {
        self.constant(std::array::from_fn(
            |lane| {
                if lane < lanes { !0 } else { 0 }
            },
        ))
    }

    fn constant(&mut self, lanes: [u32; 4]) -> Value {
        let bytes: Vec<u8> = lanes.into_iter().flat_map(u32::to_le_bytes).collect();
        let constant = self.builder.func.dfg.constants.insert(bytes.into());
        self.builder.ins().vconst(I32X4, constant)
    }

    /// `condition` is the result of a comparison with the same number of lanes.
    fn choose(&mut self, condition: Value, yes: Value, no: Value) -> Value {
        if self.type_of(yes) == I32 {
            self.builder.ins().select(condition, yes, no)
        } else {
            self.builder.ins().bitselect(condition, yes, no)
        }
    }
}
