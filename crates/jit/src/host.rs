//! Tells if this computer can run the machine code. If it cannot, the interpreter does all the work.

use std::{
    fmt::{self, Display, Formatter},
    panic::{UnwindSafe, catch_unwind},
};

/// The reason why there is no machine code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unavailable(String);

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

/// Cranelift stops with a panic if the host refuses executable memory.
pub fn start<T, E: Display>(
    start: impl FnOnce() -> Result<T, E> + UnwindSafe,
) -> Result<T, Unavailable> {
    match catch_unwind(start) {
        Ok(result) => result.map_err(|error| Unavailable(error.to_string())),
        Err(_) => Err(Unavailable("the host refuses executable memory".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::{examine_processor, start};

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
