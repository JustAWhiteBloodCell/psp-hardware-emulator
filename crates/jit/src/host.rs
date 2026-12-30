//! Tells if this computer can run the machine code. If it cannot, the interpreter does all the work.

use std::{
    fmt::{self, Display, Formatter},
    panic::{UnwindSafe, catch_unwind},
};

/// The reason why there is no machine code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unavailable(String);

impl Unavailable {
    pub fn memory() -> Self {
        Self("the host refuses executable memory".into())
    }
}

impl Display for Unavailable {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// We compared the results with the interpreter only on this processor. On a different one, the sign
/// of a NaN and the rounding are possibly different.
pub fn examine_processor(name: &str) -> Result<(), Unavailable> {
    match name {
        "x86_64" => Ok(()),
        _ => Err(Unavailable(format!("the processor is {name}, not x86_64"))),
    }
}

/// The control bits of MXCSR: the rounding, the switched-off exceptions and the denormal numbers.
const CONTROL: u32 = 0xFFC0;
/// Rounding to the nearest number, no exceptions, and usual denormal numbers.
const USUAL_CONTROL: u32 = 0x1F80;

/// Tells if the calculations of this thread give the results that the machine code needs. A library
/// can change this for its thread. See docs/jit.md#fpu
pub fn has_usual_numbers() -> bool {
    is_usual(status())
}

fn is_usual(status: u32) -> bool {
    status & CONTROL == USUAL_CONTROL
}

#[cfg(target_arch = "x86_64")]
fn status() -> u32 {
    let mut status = 0_u32;
    // SAFETY: each x86-64 processor has this instruction. It writes only the 4 bytes of `status`.
    unsafe {
        std::arch::asm!(
            "stmxcsr [{}]",
            in(reg) &raw mut status,
            options(nostack, preserves_flags)
        );
    }
    status
}

/// `examine_processor` refuses these processors.
#[cfg(not(target_arch = "x86_64"))]
fn status() -> u32 {
    USUAL_CONTROL
}

/// Cranelift stops with a panic if the host refuses executable memory.
pub fn start<T, E: Display>(
    start: impl FnOnce() -> Result<T, E> + UnwindSafe,
) -> Result<T, Unavailable> {
    match catch_unwind(start) {
        Ok(result) => result.map_err(|error| Unavailable(error.to_string())),
        Err(_) => Err(Unavailable::memory()),
    }
}

#[cfg(test)]
mod tests {
    use super::{examine_processor, has_usual_numbers, is_usual, start};

    #[test]
    fn only_the_usual_rounding_and_denormal_numbers_are_correct() {
        assert!(has_usual_numbers());
        let flags = 0x3F;
        assert!(is_usual(0x1F80 | flags));
        let roundings = [0x2000, 0x4000, 0x6000];
        let [to_zero, operands_are_zero, exceptions] = [0x8000, 0x0040, 0x1F80];
        for changed in roundings
            .into_iter()
            .chain([to_zero, operands_are_zero, exceptions])
        {
            assert!(!is_usual(0x1F80 ^ changed), "{changed:#x}");
        }
    }

    #[test]
    fn only_the_examined_processor_has_machine_code() {
        assert_eq!(examine_processor("x86_64"), Ok(()));
        let reason = examine_processor("aarch64").unwrap_err().to_string();
        assert_eq!(reason, "the processor is aarch64, not x86_64");
    }

    #[test]
    fn a_refusal_of_the_host_is_not_the_end_of_the_program() {
        assert_eq!(start(|| Ok::<_, String>(5)), Ok(5));
        let error = start(|| Err::<(), _>("no")).unwrap_err();
        assert_eq!(error.to_string(), "no");
        let refusal = start::<(), String>(|| panic!("this panic is a part of the test"));
        let reason = refusal.unwrap_err().to_string();
        assert_eq!(reason, "the host refuses executable memory");
    }
}
