//! Makes the code of one block. Only the main path changes the values of the registers here.

#![expect(
    clippy::wildcard_enum_match_arm,
    reason = "each module does one group of the operations, and `block.rs` refuses unknown ones"
)]

use crate::{
    block::{Block, End, is_branch},
    context::{Context, TARGETS, Target, exit},
    links::Links,
};
use cranelift_codegen::ir::{
    self, InstBuilder, MemFlagsData, SigRef, Type, Value,
    condcodes::IntCC,
    types::{F32, I32, I64},
};
use cranelift_frontend::FunctionBuilder;
use psp_core::{
    cpu::{Decoded, Operation, Registers},
    fpu::Fpu,
    vfpu::Prefixes,
};
use std::mem::offset_of;

const LINK_REGISTER: usize = 31;
/// The first register of the FPU, after those of the CPU.
const FPU: usize = Registers::WORDS;
const PLACES: usize = FPU + 32;
const CAUSE: u32 = 0x3F << 12;

/// For an access at an address that is possibly not a multiple of its size. `trusted` promises such
/// a multiple. See docs/jit.md#alignment
pub const NOT_ALIGNED: MemFlagsData = MemFlagsData::new().with_notrap();

#[derive(Clone, Copy)]
pub struct Signatures {
    /// A block.
    pub block: SigRef,
    /// A call with the context and two numbers.
    pub two: SigRef,
    /// A call with the context and three numbers.
    pub three: SigRef,
}

/// A register of the guest while the block runs. The two forms have the same bits.
#[derive(Clone, Copy, Default)]
struct Place {
    bits: Option<Value>,
    number: Option<Value>,
    is_changed: bool,
}

/// The status register of the FPU, as two parts without common bits.
#[derive(Clone, Copy)]
pub struct Status {
    pub others: Value,
    pub cause: Value,
}

/// The guest before one instruction.
#[derive(Clone, Copy)]
struct State {
    places: [Place; PLACES],
    status: Option<Status>,
    is_status_changed: bool,
    pc: u32,
    /// The number of complete instructions.
    done: u32,
}

/// Where the CPU continues after a delay slot.
#[derive(Clone, Copy)]
enum Next {
    Jump(u32),
    Register(Value),
    Branch {
        is_taken: Value,
        target: u32,
        other: u32,
    },
}

pub struct Emitter<'a, 'b> {
    pub builder: &'a mut FunctionBuilder<'b>,
    block: &'a Block,
    links: &'a mut Links,
    pub is_kernel: bool,
    pub signatures: Signatures,
    pub context: Value,
    remaining: Value,
    registers: Value,
    fpu: Option<Value>,
    state: State,
    /// In a delay slot, this is the state before the branch. An end of the block then goes back to
    /// the branch, because the block changed nothing in the memory for it.
    before_branch: Option<State>,
    next: Option<Next>,
    /// The prefixes in the memory, if the block knows them.
    pub prefixes: Option<Prefixes>,
}

impl<'a, 'b> Emitter<'a, 'b> {
    pub fn new(
        builder: &'a mut FunctionBuilder<'b>,
        block: &'a Block,
        is_kernel: bool,
        signatures: Signatures,
        links: &'a mut Links,
    ) -> Self {
        let start = builder.current_block();
        let parameters = start.map_or(&[][..], |start| builder.block_params(start));
        let (context, remaining) = (parameters[0], parameters[1]);
        let flags = MemFlagsData::trusted();
        let registers = offset_of!(Context, registers) as i32;
        let registers = builder.ins().load(I64, flags, context, registers);
        Self {
            builder,
            block,
            links,
            is_kernel,
            signatures,
            context,
            remaining,
            registers,
            fpu: None,
            state: State {
                places: [Place::default(); PLACES],
                status: None,
                is_status_changed: false,
                pc: block.pc,
                done: 0,
            },
            before_branch: None,
            next: None,
            prefixes: None,
        }
    }

    pub fn run(&mut self) {
        self.check_start();
        for &instruction in &self.block.instructions {
            if is_branch(instruction) {
                let before = self.state;
                self.branch(instruction);
                self.before_branch = Some(before);
            } else {
                self.usual(instruction);
            }
            self.state.pc = self.state.pc.wrapping_add(4);
            self.state.done += 1;
        }
        self.end();
    }

    /// The block starts only if all its instructions can run.
    fn check_start(&mut self) {
        let size = self.number(self.block.size());
        let code = IntCC::UnsignedGreaterThanOrEqual;
        let is_short = self.builder.ins().icmp(code, self.remaining, size);
        self.continue_if(is_short);
        let has_fpu = |operation| {
            matches!(
                operation,
                Operation::Fpu | Operation::Lwc1 | Operation::Swc1
            )
        };
        if self.block.has(has_fpu) {
            self.check_flag(offset_of!(Context, has_usual_fpu));
            self.fpu = Some(self.read(I64, offset_of!(Context, fpu)));
        }
        let has_vfpu = |operation| {
            use Operation::{LvQ, LvS, SvQ, SvS, Vfpu};
            matches!(operation, Vfpu | LvS | SvS | LvQ | SvQ)
        };
        if self.block.has(has_vfpu) {
            self.check_flag(offset_of!(Context, has_vfpu));
        }
    }

    fn check_flag(&mut self, offset: usize) {
        let flag = self.read(I32, offset);
        self.continue_if(flag);
    }

    /// Goes to the interpreter if the condition is false.
    pub fn continue_if(&mut self, condition: Value) {
        let (next, other) = (self.builder.create_block(), self.cold());
        self.builder.ins().brif(condition, next, &[], other, &[]);
        self.builder.switch_to_block(other);
        self.leave();
        self.builder.switch_to_block(next);
    }

    pub fn cold(&mut self) -> ir::Block {
        let block = self.builder.create_block();
        self.builder.set_cold_block(block);
        block
    }

    pub fn number(&mut self, value: u32) -> Value {
        self.builder.ins().iconst(I32, i64::from(value))
    }

    pub fn read(&mut self, kind: Type, offset: usize) -> Value {
        let flags = MemFlagsData::trusted();
        self.builder
            .ins()
            .load(kind, flags, self.context, offset as i32)
    }

    pub fn call(&mut self, signature: SigRef, function: usize, numbers: &[Value]) -> Value {
        let function = self.builder.ins().iconst(I64, function as i64);
        let arguments = [&[self.context], numbers].concat();
        let call = self
            .builder
            .ins()
            .call_indirect(signature, function, &arguments);
        self.builder.inst_results(call)[0]
    }

    pub fn register(&mut self, number: usize) -> Value {
        if number == 0 {
            return self.number(0);
        }
        self.bits(number)
    }

    pub fn set(&mut self, number: usize, value: Value) {
        if number != 0 {
            self.state.places[number] = Place {
                bits: Some(value),
                number: None,
                is_changed: true,
            };
        }
    }

    pub fn fpu_bits(&mut self, number: usize) -> Value {
        self.bits(FPU + number)
    }

    pub fn fpu_number(&mut self, number: usize) -> Value {
        let place = self.state.places[FPU + number];
        if let Some(value) = place.number {
            return value;
        }
        let value = if let Some(bits) = place.bits {
            self.builder.ins().bitcast(F32, MemFlagsData::new(), bits)
        } else {
            self.load_place(F32, FPU + number)
        };
        self.state.places[FPU + number].number = Some(value);
        value
    }

    pub fn set_fpu_bits(&mut self, number: usize, bits: Value) {
        self.set(FPU + number, bits);
    }

    pub fn set_fpu_number(&mut self, number: usize, value: Value) {
        self.state.places[FPU + number] = Place {
            bits: None,
            number: Some(value),
            is_changed: true,
        };
    }

    fn bits(&mut self, place: usize) -> Value {
        let Place { bits, number, .. } = self.state.places[place];
        if let Some(value) = bits {
            return value;
        }
        let value = if let Some(number) = number {
            self.builder.ins().bitcast(I32, MemFlagsData::new(), number)
        } else {
            self.load_place(I32, place)
        };
        self.state.places[place].bits = Some(value);
        value
    }

    /// The pointer and the offset of a register.
    fn address(&mut self, place: usize) -> (Value, i32) {
        if place < FPU {
            return (self.registers, 4 * place as i32);
        }
        let fpu = self.fpu();
        (fpu, (Fpu::REGISTERS + 4 * (place - FPU)) as i32)
    }

    /// `check_start` read it, because each path needs it.
    fn fpu(&mut self) -> Value {
        match self.fpu {
            Some(fpu) => fpu,
            None => self.read(I64, offset_of!(Context, fpu)),
        }
    }

    fn load_place(&mut self, kind: Type, place: usize) -> Value {
        let (pointer, offset) = self.address(place);
        let flags = MemFlagsData::trusted();
        self.builder.ins().load(kind, flags, pointer, offset)
    }

    /// The register in the memory, after a call changed it.
    pub fn load_fpu(&mut self, kind: Type, number: usize) -> Value {
        self.load_place(kind, FPU + number)
    }

    pub fn status(&mut self) -> Status {
        if let Some(status) = self.state.status {
            return status;
        }
        let status = self.load_status();
        self.state.status = Some(status);
        status
    }

    pub fn load_status(&mut self) -> Status {
        let fpu = self.fpu();
        let flags = MemFlagsData::trusted();
        let offset = Fpu::STATUS as i32;
        let all = self.builder.ins().load(I32, flags, fpu, offset);
        let (cause, others) = (self.number(CAUSE), self.number(!CAUSE));
        Status {
            others: self.builder.ins().band(all, others),
            cause: self.builder.ins().band(all, cause),
        }
    }

    pub fn set_status(&mut self, status: Status) {
        self.state.status = Some(status);
        self.state.is_status_changed = true;
    }

    /// Writes the changed registers of the FPU, because a call uses them.
    pub fn write_fpu(&mut self) {
        let state = self.state;
        self.write_places(&state, FPU..PLACES);
        self.write_status(&state);
    }

    fn write_state(&mut self, state: &State) {
        self.write_places(state, 1..PLACES);
        self.write_status(state);
    }

    fn write_places(&mut self, state: &State, places: std::ops::Range<usize>) {
        for number in places {
            let place = state.places[number];
            let value = place.bits.or(place.number).filter(|_| place.is_changed);
            if let Some(value) = value {
                let (pointer, offset) = self.address(number);
                let flags = MemFlagsData::trusted();
                self.builder.ins().store(flags, value, pointer, offset);
            }
        }
    }

    fn write_status(&mut self, state: &State) {
        if let Some(status) = state.status.filter(|_| state.is_status_changed) {
            let all = self.builder.ins().bor(status.others, status.cause);
            let fpu = self.fpu();
            let flags = MemFlagsData::trusted();
            self.builder
                .ins()
                .store(flags, all, fpu, Fpu::STATUS as i32);
        }
    }

    /// Ends the block before the present instruction. In a delay slot, it ends before the branch.
    /// The interpreter continues there.
    pub fn leave(&mut self) {
        let state = self.before_branch.unwrap_or(self.state);
        self.write_state(&state);
        let pc = self.number(state.pc);
        self.go_back(state.done, pc, exit::INTERPRET);
    }

    /// Ends the block after the present instruction, because it changed code.
    pub fn leave_after(&mut self) {
        let state = self.state;
        self.write_state(&state);
        let pc = match self.next {
            None => self.number(state.pc.wrapping_add(4)),
            Some(Next::Jump(target)) => self.number(target),
            Some(Next::Register(target)) => target,
            Some(Next::Branch {
                is_taken,
                target,
                other,
            }) => {
                let (target, other) = (self.number(target), self.number(other));
                self.builder.ins().select(is_taken, target, other)
            }
        };
        self.go_back(state.done + 1, pc, exit::FIND);
    }

    fn go_back(&mut self, done: u32, pc: Value, exit: u64) {
        let remaining = self.remaining_after(done);
        let exit = self.builder.ins().iconst(I64, exit as i64);
        for (value, offset) in [
            (remaining, offset_of!(Context, remaining)),
            (pc, offset_of!(Context, pc)),
            (exit, offset_of!(Context, exit)),
        ] {
            let flags = MemFlagsData::trusted();
            let context = self.context;
            self.builder
                .ins()
                .store(flags, value, context, offset as i32);
        }
        self.builder.ins().return_(&[]);
    }

    fn remaining_after(&mut self, done: u32) -> Value {
        let done = self.number(done);
        self.builder.ins().isub(self.remaining, done)
    }

    fn end(&mut self) {
        let next = match (self.block.end, self.next) {
            (End::Interpreter, _) => return self.leave(),
            (_, Some(next)) => next,
            (_, None) => Next::Jump(self.state.pc),
        };
        self.before_branch = None;
        let state = self.state;
        self.write_state(&state);
        match next {
            Next::Jump(target) => self.go_to(target, state.done),
            Next::Register(target) => self.go_to_register(target, state.done),
            Next::Branch {
                is_taken,
                target,
                other,
            } => {
                let [taken, not_taken] = [(); 2].map(|()| self.builder.create_block());
                self.builder
                    .ins()
                    .brif(is_taken, taken, &[], not_taken, &[]);
                self.builder.switch_to_block(taken);
                self.go_to(target, state.done);
                self.builder.switch_to_block(not_taken);
                self.go_to(other, state.done);
            }
        }
    }

    fn go_to(&mut self, pc: u32, done: u32) {
        let link = self.links.add().address();
        let link = self.builder.ins().iconst(I64, link as i64);
        let code = self
            .builder
            .ins()
            .load(I64, MemFlagsData::trusted(), link, 0);
        let pc = self.number(pc);
        self.jump_to_code(code, done, pc, link);
    }

    fn go_to_register(&mut self, pc: Value, done: u32) {
        const { assert!(size_of::<Target>() == 16) };
        let flags = MemFlagsData::trusted();
        let targets = self.read(I64, offset_of!(Context, targets));
        // The index is in bits 2 to 13, and an entry has 16 bytes.
        let mask = self.number((TARGETS as u32 - 1) << 2);
        let offset = self.builder.ins().band(pc, mask);
        let offset = self.builder.ins().uextend(I64, offset);
        let two = self.number(2);
        let offset = self.builder.ins().ishl(offset, two);
        let entry = self.builder.ins().iadd(targets, offset);
        let place = offset_of!(Target, pc) as i32;
        let known = self.builder.ins().load(I32, flags, entry, place);
        let is_known = self.builder.ins().icmp(IntCC::Equal, known, pc);
        let (found, other) = (self.builder.create_block(), self.cold());
        self.builder.ins().brif(is_known, found, &[], other, &[]);
        self.builder.switch_to_block(other);
        self.go_back(done, pc, exit::FIND);
        self.builder.switch_to_block(found);
        let place = offset_of!(Target, code) as i32;
        let code = self.builder.ins().load(I64, flags, entry, place);
        let exit = self.builder.ins().iconst(I64, exit::FIND as i64);
        self.jump_to_code(code, done, pc, exit);
    }

    fn jump_to_code(&mut self, code: Value, done: u32, pc: Value, exit: Value) {
        let remaining = self.remaining_after(done);
        let arguments = [self.context, remaining, pc, exit];
        let signature = self.signatures.block;
        self.builder
            .ins()
            .return_call_indirect(signature, code, &arguments);
    }

    fn branch(&mut self, instruction: Decoded) {
        let rs = self.register(instruction.rs.into());
        let pc = self.state.pc;
        let region = pc.wrapping_add(4) & 0xF000_0000;
        let next = match instruction.operation {
            Operation::J | Operation::Jal => Next::Jump(region | instruction.value),
            Operation::Jr | Operation::Jalr => {
                let mask = self.number(!3);
                Next::Register(self.builder.ins().band(rs, mask))
            }
            Operation::Fpu => {
                let (is_taken, is_likely) = self.fpu_condition(instruction.value);
                let distance = i32::from(instruction.value as i16) << 2;
                let target = pc.wrapping_add(4).wrapping_add(distance as u32);
                self.conditional(is_taken, is_likely, target)
            }
            operation => {
                let rt = self.register(instruction.rt.into());
                let is_taken = self.condition(operation, rs, rt);
                let target = pc.wrapping_add(instruction.value);
                self.conditional(is_taken, instruction.rd != 0, target)
            }
        };
        let link = match instruction.operation {
            Operation::Jal => Some(LINK_REGISTER),
            Operation::Jalr => Some(instruction.rd.into()),
            _ => None,
        };
        if let Some(link) = link {
            let address = self.number(pc.wrapping_add(8));
            self.set(link, address);
        }
        self.next = Some(next);
    }

    fn condition(&mut self, operation: Operation, rs: Value, rt: Value) -> Value {
        let zero = self.number(0);
        let (code, other) = match operation {
            Operation::Beq => (IntCC::Equal, rt),
            Operation::Bne => (IntCC::NotEqual, rt),
            Operation::Blez => (IntCC::SignedLessThanOrEqual, zero),
            Operation::Bgtz => (IntCC::SignedGreaterThan, zero),
            Operation::Bltz => (IntCC::SignedLessThan, zero),
            _ => (IntCC::SignedGreaterThanOrEqual, zero),
        };
        self.builder.ins().icmp(code, rs, other)
    }

    /// A likely branch that is not taken skips its slot, but the slot is also an instruction.
    fn conditional(&mut self, is_taken: Value, is_likely: bool, target: u32) -> Next {
        let other = self.state.pc.wrapping_add(8);
        if !is_likely {
            return Next::Branch {
                is_taken,
                target,
                other,
            };
        }
        let [taken, skipped] = [(); 2].map(|()| self.builder.create_block());
        self.builder.ins().brif(is_taken, taken, &[], skipped, &[]);
        self.builder.switch_to_block(skipped);
        let state = self.state;
        self.write_state(&state);
        self.go_to(other, state.done + 2);
        self.builder.switch_to_block(taken);
        Next::Jump(target)
    }

    fn usual(&mut self, instruction: Decoded) {
        match instruction.operation {
            Operation::Multiplier => self.multiplier(instruction),
            Operation::Bits => self.bit_operation(instruction),
            Operation::Fpu => self.floating(instruction),
            Operation::Vfpu => self.vector(instruction),
            _ => {
                if !self.memory_access(instruction) {
                    self.calculation(instruction);
                }
            }
        }
    }
}
