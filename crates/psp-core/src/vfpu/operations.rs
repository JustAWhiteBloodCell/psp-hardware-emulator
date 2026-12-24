//! Selects the function for a vector instruction.

use super::{
    Unknown, Vfpu, functions, mix,
    number::{
        ONE, add, compare, divide, is_greater_or_equal, is_less, maximum, minimum, multiply, sign,
        subtract,
    },
    pack,
    prefix::{ALL_LANES, Constant, Limit, Prefixes},
};

/// Bits 23 to 31 of the instructions with two operands.
const VADD: u32 = 0x0C0;
const VSUB: u32 = 0x0C1;
const VDIV: u32 = 0x0C7;
const VMUL: u32 = 0x0C8;
const VDOT: u32 = 0x0C9;
const VSBN: u32 = 0x0C2;
const VSCL: u32 = 0x0CA;
const VHDP: u32 = 0x0CC;
const VCRS: u32 = 0x0CD;
const VDET: u32 = 0x0CE;
const VCMP: u32 = 0x0D8;
const VMIN: u32 = 0x0DA;
const VMAX: u32 = 0x0DB;
const VSCMP: u32 = 0x0DD;
const VSGE: u32 = 0x0DE;
const VSLT: u32 = 0x0DF;

/// Bits 16 to 25 of the instructions with one operand.
const VMOV: u32 = 0x000;
const VABS: u32 = 0x001;
const VNEG: u32 = 0x002;
const VIDT: u32 = 0x003;
const VSAT0: u32 = 0x004;
const VSAT1: u32 = 0x005;
const VZERO: u32 = 0x006;
const VONE: u32 = 0x007;
const VRND_FIRST: u32 = 0x020;
const VRND_LAST: u32 = 0x023;
const VSBZ: u32 = 0x036;
const VLGB: u32 = 0x037;
const VOCP: u32 = 0x044;
const VFAD: u32 = 0x046;
const VAVG: u32 = 0x047;
const VSGN: u32 = 0x04A;
const VMFVC: u32 = 0x050;
const VMTVC: u32 = 0x051;
const VCST_FIRST: u32 = 0x060;
const VCST_LAST: u32 = 0x07F;
const VF2I_FIRST: u32 = 0x200;
const VF2I_LAST: u32 = 0x27F;
const VI2F_FIRST: u32 = 0x280;
const VI2F_LAST: u32 = 0x29F;
const VWBN_FIRST: u32 = 0x300;
const VWBN_LAST: u32 = 0x3FF;
const VCMOV_FIRST: u32 = 0x2A0;
const VCMOV_LAST: u32 = 0x2BF;

impl Vfpu {
    pub(super) fn with_two_operands(&mut self, instruction: u32) -> Result<(), Unknown> {
        let prefixes = self.take_prefixes();
        match instruction >> 23 {
            VADD => self.each_lane(instruction, prefixes, add),
            VSUB => self.each_lane(instruction, prefixes, subtract),
            VMUL => self.each_lane(instruction, prefixes, multiply),
            VMIN => self.each_lane(instruction, prefixes, minimum),
            VMAX => self.each_lane(instruction, prefixes, maximum),
            VSCMP => self.each_lane(instruction, prefixes, compare),
            VSGE => self.each_lane(instruction, prefixes, is_greater_or_equal),
            VSLT => self.each_lane(instruction, prefixes, is_less),
            VCMP => return self.compare_vectors(instruction, prefixes),
            VSCL => self.scale(instruction, prefixes),
            VCRS => return self.half_cross_product(instruction, prefixes),
            VDIV => return self.lane_after_lane(instruction, prefixes, divide),
            VSBN => return self.set_exponent(instruction, prefixes),
            VDOT => return self.dot_product(instruction, prefixes),
            VHDP => return self.homogeneous_dot_product(instruction, prefixes),
            VDET => return self.determinant(instruction, prefixes),
            _ => return Err(Unknown),
        }
        Ok(())
    }

    pub(super) fn with_one_operand(&mut self, instruction: u32) -> Result<(), Unknown> {
        let prefixes = self.take_prefixes();
        match instruction >> 16 & 0x3FF {
            VMOV => {
                self.move_vector(instruction, prefixes);
                Ok(())
            }
            VABS | VNEG | VSAT0 | VSAT1 | VOCP | VSGN => {
                self.change_each_lane(instruction, prefixes)
            }
            functions::operation::FIRST..=functions::operation::LAST => {
                self.special_function(instruction, prefixes)
            }
            VRND_FIRST..=VRND_LAST => self.random(instruction, prefixes),
            VSBZ => self.clear_exponent(instruction, prefixes),
            VLGB => self.read_exponent(instruction, prefixes),
            VWBN_FIRST..=VWBN_LAST => self.wrap(instruction, prefixes),
            VFAD => self.sum_of_lanes(instruction, prefixes),
            VAVG => self.average(instruction, prefixes),
            VIDT => self.identity_line(instruction, prefixes),
            VZERO => self.fill(instruction, prefixes, Constant::Zero),
            VONE => self.fill(instruction, prefixes, Constant::One),
            VCST_FIRST..=VCST_LAST => self.load_constant(instruction, prefixes),
            VMFVC => self.move_from_control(instruction, prefixes),
            VMTVC => self.move_to_control(instruction, prefixes),
            VF2I_FIRST..=VF2I_LAST => {
                self.convert_to_integers(instruction, prefixes);
                Ok(())
            }
            VI2F_FIRST..=VI2F_LAST => {
                self.convert_from_integers(instruction, prefixes);
                Ok(())
            }
            VCMOV_FIRST..=VCMOV_LAST => self.move_with_condition(instruction, prefixes),
            pack::operation::FIRST..=pack::operation::LAST
            | pack::operation::VT4444..=pack::operation::VT5650 => {
                self.pack_or_unpack(instruction, prefixes)
            }
            mix::operation::VSOCP => self.complements(instruction, prefixes),
            _ => self.mix_lanes(instruction, prefixes),
        }
    }

    /// Most of these instructions are moves that set some bits of a prefix.
    fn change_each_lane(&mut self, instruction: u32, prefixes: Prefixes) -> Result<(), Unknown> {
        let Prefixes { s, d, .. } = prefixes;
        let keep = |bits| bits;
        match instruction >> 16 & 0x3FF {
            VABS => self.each_lane_of_one(instruction, s.with_absolute(ALL_LANES), d, keep),
            VNEG => self.each_lane_of_one(instruction, s.with_negative(ALL_LANES), d, keep),
            VSAT0 => self.each_lane_of_one(instruction, s, d.with_limit(Limit::From0), keep),
            VSAT1 => self.each_lane_of_one(instruction, s, d.with_limit(Limit::FromMinus1), keep),
            VSGN => self.each_lane_of_one(instruction, s, d, sign),
            VOCP => {
                let negative = s.with_negative(ALL_LANES);
                self.each_lane_of_one(instruction, negative, d, |s| add(ONE, s));
            }
            _ => return Err(Unknown),
        }
        Ok(())
    }
}
