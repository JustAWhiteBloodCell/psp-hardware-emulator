//! Instructions with matrices. Only their last step uses the prefixes.
//! See docs/hardware/vfpu.md#matrices.

use super::{
    Unknown, Vfpu,
    dot::dot,
    number::{ONE, multiply},
    prefix::{ALL_LANES, Constant, Prefixes},
    register::{Matrix, Size, Vector},
};

/// Bits 23 to 25 of the instructions.
const VMMUL: u32 = 0;
const VTFM2: u32 = 1;
const VTFM3: u32 = 2;
const VTFM4: u32 = 3;
const VMSCL: u32 = 4;
const VCRSP: u32 = 5;
const OTHERS: u32 = 7;
/// Bits 16 to 22 of the other instructions.
const VMMOV: u32 = 0;
const VMIDT: u32 = 3;
const VMZERO: u32 = 6;
const VMONE: u32 = 7;
const VROT_FIRST: u32 = 0x20;
const VROT_LAST: u32 = 0x3F;

impl Vfpu {
    pub(super) fn matrix_instruction(&mut self, instruction: u32) -> Result<(), Unknown> {
        match instruction >> 23 & 7 {
            VMMUL => self.multiply_matrices(instruction),
            VTFM2 => self.transform(instruction, Size::Pair),
            VTFM3 => self.transform(instruction, Size::Triple),
            VTFM4 => self.transform(instruction, Size::Quad),
            VMSCL => self.scale_matrix(instruction),
            VCRSP => self.cross_or_quaternion_product(instruction),
            OTHERS => match instruction >> 16 & 0x7F {
                VROT_FIRST..=VROT_LAST => self.rotate(instruction),
                _ => self.load_matrix(instruction),
            },
            _ => Err(Unknown),
        }
    }

    /// The number of the first operand is that of the transposed matrix, so its lines are rows.
    fn multiply_matrices(&mut self, instruction: u32) -> Result<(), Unknown> {
        let size = Size::of(instruction);
        let prefixes = self.take_matrix_prefixes(size)?;
        let [d, s, t] = [0, 8, 16].map(|bit| Matrix::new(instruction >> bit, size));
        if d.registers() & (s.registers() | t.registers()) != 0 {
            return Err(Unknown);
        }
        let last = size.lanes() - 1;
        for (index, (column, d)) in t.lines().zip(d.lines()).enumerate() {
            let column = self.read(column);
            let mut results = [None; 4];
            for (lane, row) in s.lines().enumerate() {
                let step = prefixes.only_if((index, lane) == (last, last));
                let (s, t) = step.select_for_dot(self.read(row), column, size)?;
                results[lane] = step.d.apply_to_single(dot(s, t));
            }
            self.write(d, results);
        }
        Ok(())
    }

    fn scale_matrix(&mut self, instruction: u32) -> Result<(), Unknown> {
        let size = Size::of(instruction);
        let prefixes = self.take_matrix_prefixes(size)?;
        let [d, s] = [0, 8].map(|bit| Matrix::new(instruction >> bit, size));
        let t = Vector::new(instruction >> 16, Size::Single);
        let has_overlap = d != s && d.registers() & s.registers() != 0;
        if has_overlap || d.registers() & t.registers() != 0 {
            return Err(Unknown);
        }
        let factor = [self.read(t)[0]; 4];
        for (index, (s, d)) in s.lines().zip(d.lines()).enumerate() {
            let step = prefixes.only_if(index == size.lanes() - 1);
            let values = step.s.apply(self.read(s), size)?;
            let factors = step.t.with_lanes([0; 4]).apply(factor, size)?;
            let results = std::array::from_fn(|lane| multiply(values[lane], factors[lane]));
            self.write(d, step.d.apply(results));
        }
        Ok(())
    }

    /// `vmmov`, `vmidt`, `vmzero` and `vmone`.
    fn load_matrix(&mut self, instruction: u32) -> Result<(), Unknown> {
        let size = Size::of(instruction);
        let prefixes = self.take_matrix_prefixes(size)?;
        let has_operand = instruction & 0x7F00 != 0;
        let operation = instruction >> 16 & 0x7F;
        if size == Size::Single || has_operand && operation != VMMOV {
            return Err(Unknown);
        }
        let d = Matrix::new(instruction, size);
        match operation {
            VMMOV => self.move_matrix(Matrix::new(instruction >> 8, size), d, size, prefixes),
            VMIDT => self.load_identity(d, size, prefixes),
            VMZERO => self.fill_matrix(d, prefixes, 0),
            VMONE => self.fill_matrix(d, prefixes, ONE),
            _ => Err(Unknown),
        }
    }

    fn move_matrix(
        &mut self,
        from: Matrix,
        to: Matrix,
        size: Size,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        if from != to && from.registers() & to.registers() != 0 {
            return Err(Unknown);
        }
        for (index, (from, to)) in from.lines().zip(to.lines()).enumerate() {
            let step = prefixes.only_if(index == size.lanes() - 1);
            let values = step.s.apply(self.read(from), size)?;
            self.write(to, step.d.apply(values));
        }
        Ok(())
    }

    fn load_identity(
        &mut self,
        matrix: Matrix,
        size: Size,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        for (index, line) in matrix.lines().enumerate() {
            let step = prefixes.only_if(index == size.lanes() - 1);
            let constants = step.s.with_constant(ALL_LANES, Constant::Zero);
            let constants = constants.with_constant(1 << index, Constant::One);
            let values = constants.apply([0; 4], size)?;
            self.write(line, step.d.apply(values));
        }
        Ok(())
    }

    fn fill_matrix(
        &mut self,
        matrix: Matrix,
        prefixes: Prefixes,
        value: u32,
    ) -> Result<(), Unknown> {
        prefixes.must_have_no_effect()?;
        for line in matrix.lines() {
            self.write(line, [Some(value); 4]);
        }
        Ok(())
    }

    /// We know the effect of the prefixes only for the largest matrices.
    fn take_matrix_prefixes(&mut self, size: Size) -> Result<Prefixes, Unknown> {
        let prefixes = self.take_prefixes();
        if size != Size::Quad {
            prefixes.must_have_no_effect()?;
        }
        Ok(prefixes)
    }
}
