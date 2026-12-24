//! Instructions with matrices. See docs/hardware/vfpu.md#matrices.

use super::{
    Unknown, Vfpu,
    dot::dot,
    number::{ONE, multiply},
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

impl Vfpu {
    pub(super) fn matrix_instruction(&mut self, instruction: u32) -> Result<(), Unknown> {
        match instruction >> 23 & 7 {
            VMMUL => self.multiply_matrices(instruction),
            VTFM2 => self.transform(instruction, Size::Pair),
            VTFM3 => self.transform(instruction, Size::Triple),
            VTFM4 => self.transform(instruction, Size::Quad),
            VMSCL => self.scale_matrix(instruction),
            VCRSP => self.cross_or_quaternion_product(instruction),
            OTHERS => self.load_matrix(instruction),
            _ => Err(Unknown),
        }
    }

    /// The number of the first operand is that of the transposed matrix, so its lines are rows.
    fn multiply_matrices(&mut self, instruction: u32) -> Result<(), Unknown> {
        self.take_prefixes().must_have_no_effect()?;
        let size = Size::of(instruction);
        let [d, s, t] = [0, 8, 16].map(|bit| Matrix::new(instruction >> bit, size));
        if d.registers() & (s.registers() | t.registers()) != 0 {
            return Err(Unknown);
        }
        for (column, d) in t.lines().zip(d.lines()) {
            let column = self.read(column);
            let mut results = [None; 4];
            for (row, result) in s.lines().zip(&mut results) {
                *result = Some(dot(self.read(row), column));
            }
            self.write(d, results);
        }
        Ok(())
    }

    fn scale_matrix(&mut self, instruction: u32) -> Result<(), Unknown> {
        self.take_prefixes().must_have_no_effect()?;
        let size = Size::of(instruction);
        let [d, s] = [0, 8].map(|bit| Matrix::new(instruction >> bit, size));
        let t = Vector::new(instruction >> 16, Size::Single);
        let has_overlap = d != s && d.registers() & s.registers() != 0;
        if has_overlap || d.registers() & t.registers() != 0 {
            return Err(Unknown);
        }
        let [factor, ..] = self.read(t);
        for (s, d) in s.lines().zip(d.lines()) {
            let results = self.read(s).map(|value| Some(multiply(value, factor)));
            self.write(d, results);
        }
        Ok(())
    }

    /// `vmmov`, `vmidt`, `vmzero` and `vmone`.
    fn load_matrix(&mut self, instruction: u32) -> Result<(), Unknown> {
        self.take_prefixes().must_have_no_effect()?;
        let size = Size::of(instruction);
        let has_operand = instruction & 0x7F00 != 0;
        let operation = instruction >> 16 & 0x7F;
        if size == Size::Single || has_operand && operation != VMMOV {
            return Err(Unknown);
        }
        let d = Matrix::new(instruction, size);
        match operation {
            VMMOV => return self.move_matrix(Matrix::new(instruction >> 8, size), d),
            VMIDT => {
                for (index, line) in d.lines().enumerate() {
                    let value = |lane| if lane == index { ONE } else { 0 };
                    self.write(line, std::array::from_fn(|lane| Some(value(lane))));
                }
            }
            VMZERO => self.fill_matrix(d, 0),
            VMONE => self.fill_matrix(d, ONE),
            _ => return Err(Unknown),
        }
        Ok(())
    }

    fn move_matrix(&mut self, from: Matrix, to: Matrix) -> Result<(), Unknown> {
        if from != to && from.registers() & to.registers() != 0 {
            return Err(Unknown);
        }
        for (from, to) in from.lines().zip(to.lines()) {
            self.write(to, self.read(from).map(Some));
        }
        Ok(())
    }

    fn fill_matrix(&mut self, matrix: Matrix, value: u32) {
        for line in matrix.lines() {
            self.write(line, [Some(value); 4]);
        }
    }
}
