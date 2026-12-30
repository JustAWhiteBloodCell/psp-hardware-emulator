//! Loads and stores. The main RAM is on the usual path, and a call does each other access.

#![expect(
    clippy::wildcard_enum_match_arm,
    reason = "each module does one group of the operations, and `block.rs` refuses unknown ones"
)]

use crate::{
    context::{self, Context, PAGE_BITS, RAM_SIZE, REFUSED},
    emitter::{Emitter, NOT_ALIGNED},
};
use cranelift_codegen::ir::{
    self, BlockArg, InstBuilder, MemFlagsData, Type, Value,
    condcodes::IntCC,
    types::{F32, I8, I16, I32, I64, I128},
};
use psp_core::{
    cpu::{Decoded, Operation, Stored},
    memory::NO_CODE,
    vfpu::{Size, Vector, Vfpu},
};
use std::mem::offset_of;

/// The physical address.
const MAIN_RAM: u32 = 0x0800_0000;

/// The opcodes of `Operation::Part`.
mod part {
    pub const LOAD_LEFT: u32 = 0x22;
    pub const LOAD_RIGHT: u32 = 0x26;
    pub const STORE_LEFT: u32 = 0x2A;
}

impl Emitter<'_, '_> {
    /// Tells if the instruction is an access.
    pub fn memory_access(&mut self, instruction: Decoded) -> bool {
        let rt = instruction.rt.into();
        match instruction.operation {
            Operation::Lb => self.load_register(instruction, I8, true),
            Operation::Lbu => self.load_register(instruction, I8, false),
            Operation::Lh => self.load_register(instruction, I16, true),
            Operation::Lhu => self.load_register(instruction, I16, false),
            Operation::Lw => self.load_register(instruction, I32, false),
            Operation::Sb => self.store_register(instruction, I8),
            Operation::Sh => self.store_register(instruction, I16),
            Operation::Sw => self.store_register(instruction, I32),
            Operation::Lwc1 => {
                let at = self.place(instruction);
                let value = self.load(F32, at);
                self.set_fpu_number(rt, value);
            }
            Operation::Swc1 => {
                let at = self.place(instruction);
                let value = self.fpu_bits(rt);
                self.store(I32, at, value);
            }
            Operation::LvS => {
                let at = self.place(instruction);
                let value = self.load(I32, at);
                self.write_vfpu(instruction.rd, Size::Single, &[value]);
            }
            Operation::SvS => {
                let at = self.place(instruction);
                let value = self.read_vfpu(instruction.rd, Size::Single)[0];
                self.store(I32, at, value);
            }
            Operation::LvQ => self.load_quad(instruction),
            Operation::SvQ => self.store_quad(instruction),
            Operation::Part => self.part(instruction),
            _ => return false,
        }
        true
    }

    fn place(&mut self, instruction: Decoded) -> Value {
        let rs = self.register(instruction.rs.into());
        let distance = self.number(instruction.value);
        self.builder.ins().iadd(rs, distance)
    }

    fn load_register(&mut self, instruction: Decoded, kind: Type, is_signed: bool) {
        let at = self.place(instruction);
        let value = self.load(kind, at);
        let value = if kind == I32 {
            value
        } else if is_signed {
            self.builder.ins().sextend(I32, value)
        } else {
            self.builder.ins().uextend(I32, value)
        };
        self.set(instruction.rt.into(), value);
    }

    fn store_register(&mut self, instruction: Decoded, kind: Type) {
        let at = self.place(instruction);
        let value = self.register(instruction.rt.into());
        self.store(kind, at, value);
    }

    /// `lwl`, `lwr`, `swl` and `swr`. They use the word that contains the address.
    fn part(&mut self, instruction: Decoded) {
        let rs = self.register(instruction.rs.into());
        let distance = i32::from(instruction.value as i16);
        let distance = self.number(distance as u32);
        let at = self.builder.ins().iadd(rs, distance);
        let mask = self.number(!3);
        let word_at = self.builder.ins().band(at, mask);
        let three = self.number(3);
        let byte = self.builder.ins().band(at, three);
        // The distance to the right end, and to the left end.
        let right = self.builder.ins().ishl(byte, three);
        let all = self.number(24);
        let left = self.builder.ins().isub(all, right);
        let rt = self.register(instruction.rt.into());
        let word = self.load(I32, word_at);
        let (low, high) = (self.number(0x00FF_FFFF), self.number(0xFFFF_FF00));
        let ins = &mut *self.builder;
        let opcode = instruction.value >> 26;
        let (mask, old, new) = match opcode {
            part::LOAD_LEFT => (ins.ins().ushr(low, right), rt, ins.ins().ishl(word, left)),
            part::LOAD_RIGHT => (ins.ins().ishl(high, left), rt, ins.ins().ushr(word, right)),
            part::STORE_LEFT => (ins.ins().ishl(high, right), word, ins.ins().ushr(rt, left)),
            _ => (ins.ins().ushr(low, left), word, ins.ins().ishl(rt, right)),
        };
        let kept = ins.ins().band(old, mask);
        let value = ins.ins().bor(kept, new);
        if matches!(opcode, part::LOAD_LEFT | part::LOAD_RIGHT) {
            self.set(instruction.rt.into(), value);
        } else {
            self.store(I32, word_at, value);
        }
    }

    fn load(&mut self, kind: Type, at: Value) -> Value {
        let slow = self.cold();
        let after = self.builder.create_block();
        let result = self.builder.append_block_param(after, kind);
        let place = self.main_ram(kind.bytes(), at, slow);
        let flags = NOT_ALIGNED;
        let value = self.builder.ins().load(kind, flags, place, 0);
        self.builder.ins().jump(after, &[BlockArg::Value(value)]);

        self.builder.switch_to_block(slow);
        let size = self.number(kind.bytes());
        let signature = self.signatures.two;
        let function = context::load as *const () as usize;
        let answer = self.call(signature, function, &[at, size]);
        self.leave_if_refused(answer);
        let value = if kind == F32 {
            let bits = self.builder.ins().ireduce(I32, answer);
            self.builder.ins().bitcast(F32, MemFlagsData::new(), bits)
        } else {
            self.builder.ins().ireduce(kind, answer)
        };
        self.builder.ins().jump(after, &[BlockArg::Value(value)]);

        self.builder.switch_to_block(after);
        result
    }

    /// `value` has 32 bits.
    fn store(&mut self, kind: Type, at: Value, value: Value) {
        let slow = self.cold();
        let after = self.builder.create_block();
        let place = self.main_ram(kind.bytes(), at, slow);
        self.leave_code_pages(at, slow);
        let narrow = if kind == I32 {
            value
        } else {
            self.builder.ins().ireduce(kind, value)
        };
        let flags = NOT_ALIGNED;
        self.builder.ins().store(flags, narrow, place, 0);
        self.builder.ins().jump(after, &[]);

        self.builder.switch_to_block(slow);
        let size = self.number(kind.bytes());
        let signature = self.signatures.three;
        let function = context::store as *const () as usize;
        let answer = self.call(signature, function, &[at, value, size]);
        let refused = self.number(Stored::Refused as u32);
        let is_complete = self.builder.ins().icmp(IntCC::NotEqual, answer, refused);
        self.continue_if(is_complete);
        let done = self.number(Stored::Done as u32);
        let is_done = self.builder.ins().icmp(IntCC::Equal, answer, done);
        let changed = self.cold();
        self.builder.ins().brif(is_done, after, &[], changed, &[]);
        self.builder.switch_to_block(changed);
        self.leave_after();

        self.builder.switch_to_block(after);
    }

    fn leave_if_refused(&mut self, answer: Value) {
        let refused = self.builder.ins().iconst(I64, REFUSED as i64);
        let is_complete = self.builder.ins().icmp(IntCC::NotEqual, answer, refused);
        self.continue_if(is_complete);
    }

    /// The address of the host. The code continues in `slow` if the access is not in the main RAM,
    /// or if the interpreter gives an exception for it.
    fn main_ram(&mut self, size: u32, at: Value, slow: ir::Block) -> Value {
        // The usual second segment of each mode. The others are correct, but slow.
        let segment = if self.is_kernel {
            0x8000_0000
        } else {
            0x4000_0000
        };
        let offsets = RAM_SIZE as u32 - size;
        let fixed = self.number(!(segment | offsets));
        let fixed = self.builder.ins().band(at, fixed);
        let ram = self.number(MAIN_RAM);
        let is_ram = self.builder.ins().icmp(IntCC::Equal, fixed, ram);
        let next = self.builder.create_block();
        self.builder.ins().brif(is_ram, next, &[], slow, &[]);
        self.builder.switch_to_block(next);
        let base = self.read(I64, offset_of!(Context, ram));
        let offset = self.offset(at);
        self.builder.ins().iadd(base, offset)
    }

    fn offset(&mut self, at: Value) -> Value {
        let mask = self.number(RAM_SIZE as u32 - 1);
        let offset = self.builder.ins().band(at, mask);
        self.builder.ins().uextend(I64, offset)
    }

    /// A store into a page with decoded code must remove its entry, so a call does it.
    fn leave_code_pages(&mut self, at: Value, slow: ir::Block) {
        let pages = self.read(I64, offset_of!(Context, pages));
        let offset = self.offset(at);
        let bits = self.number(PAGE_BITS);
        let page = self.builder.ins().ushr(offset, bits);
        let entry = self.builder.ins().iadd(page, page);
        let entry = self.builder.ins().iadd(pages, entry);
        let flags = MemFlagsData::trusted();
        let mark = self.builder.ins().load(I16, flags, entry, 0);
        let mark = self.builder.ins().uextend(I32, mark);
        let none = self.number(NO_CODE.into());
        let has_no_code = self.builder.ins().icmp(IntCC::Equal, mark, none);
        let next = self.builder.create_block();
        self.builder.ins().brif(has_no_code, next, &[], slow, &[]);
        self.builder.switch_to_block(next);
    }

    /// The interpreter does each quad that is not in the main RAM.
    fn load_quad(&mut self, instruction: Decoded) {
        let at = self.place(instruction);
        let place = self.quad_place(at, false);
        let flags = NOT_ALIGNED;
        let vfpu = self.read(I64, offset_of!(Context, vfpu));
        let places = places(instruction.rd, Size::Quad);
        if is_column(&places) {
            let value = self.builder.ins().load(I128, flags, place, 0);
            let first = vfpu_offset(places[0]);
            self.builder.ins().store(flags, value, vfpu, first);
            return;
        }
        for (lane, register) in places.into_iter().enumerate() {
            let value = self.builder.ins().load(I32, flags, place, 4 * lane as i32);
            let offset = vfpu_offset(register);
            self.builder.ins().store(flags, value, vfpu, offset);
        }
    }

    fn store_quad(&mut self, instruction: Decoded) {
        let at = self.place(instruction);
        let place = self.quad_place(at, true);
        let flags = NOT_ALIGNED;
        let vfpu = self.read(I64, offset_of!(Context, vfpu));
        let places = places(instruction.rd, Size::Quad);
        if is_column(&places) {
            let first = vfpu_offset(places[0]);
            let value = self.builder.ins().load(I128, flags, vfpu, first);
            self.builder.ins().store(flags, value, place, 0);
            return;
        }
        for (lane, register) in places.into_iter().enumerate() {
            let offset = vfpu_offset(register);
            let value = self.builder.ins().load(I32, flags, vfpu, offset);
            self.builder
                .ins()
                .store(flags, value, place, 4 * lane as i32);
        }
    }

    fn quad_place(&mut self, at: Value, is_store: bool) -> Value {
        let slow = self.cold();
        let place = self.main_ram(16, at, slow);
        if is_store {
            self.leave_code_pages(at, slow);
        }
        let next = self.builder.create_block();
        self.builder.ins().jump(next, &[]);
        self.builder.switch_to_block(slow);
        self.leave();
        self.builder.switch_to_block(next);
        place
    }

    pub fn read_vfpu(&mut self, number: u8, size: Size) -> Vec<Value> {
        let vfpu = self.read(I64, offset_of!(Context, vfpu));
        let flags = MemFlagsData::trusted();
        let offsets = places(number, size).into_iter().map(vfpu_offset);
        offsets
            .map(|offset| self.builder.ins().load(I32, flags, vfpu, offset))
            .collect()
    }

    pub fn write_vfpu(&mut self, number: u8, size: Size, values: &[Value]) {
        let vfpu = self.read(I64, offset_of!(Context, vfpu));
        let flags = MemFlagsData::trusted();
        let offsets = places(number, size).into_iter().map(vfpu_offset);
        for (offset, value) in offsets.zip(values) {
            self.builder.ins().store(flags, *value, vfpu, offset);
        }
    }

    /// Gives the result of a call, and ends the block if the interpreter must do the instruction.
    pub fn checked_call(&mut self, function: usize, instruction: u32, rt: Value) -> Value {
        let signature = self.signatures.two;
        let word = self.number(instruction);
        let answer = self.call(signature, function, &[word, rt]);
        self.leave_if_refused(answer);
        self.builder.ins().ireduce(I32, answer)
    }
}

fn places(number: u8, size: Size) -> Vec<usize> {
    Vector::new(number.into(), size).places().collect()
}

fn is_column(places: &[usize]) -> bool {
    places.windows(2).all(|pair| pair[1] == pair[0] + 1)
}

fn vfpu_offset(place: usize) -> i32 {
    (Vfpu::REGISTERS + 4 * place) as i32
}
