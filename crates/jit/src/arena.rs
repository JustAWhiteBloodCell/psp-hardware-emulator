//! The memory for the machine code. A refusal of the host is an error here, and not a panic.

use cranelift_jit::{ArenaMemoryProvider, BranchProtection, JITMemoryKind, JITMemoryProvider};
use cranelift_module::{ModuleError, ModuleResult};
use std::{
    io,
    panic::{AssertUnwindSafe, catch_unwind},
};

/// The addresses that the arena reserves. The host gives memory only for the used part.
const SIZE: usize = 256 << 20;

/// For the tests: what the host refuses after the first translation.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Memory,
    ExecutableCode,
}

/// Complete code stays correct after a refusal. See docs/jit.md#memory-of-the-machine-code
pub struct Arena {
    host: ArenaMemoryProvider,
    refusal: Option<Refusal>,
    finished: u32,
}

impl Arena {
    pub fn new(refusal: Option<Refusal>) -> Result<Self, String> {
        let host = ArenaMemoryProvider::new_with_size(SIZE).map_err(|error| error.to_string())?;
        Ok(Self {
            host,
            refusal,
            finished: 0,
        })
    }

    /// Cranelift has a panic here if the host refuses.
    fn ask<T>(
        &mut self,
        refusal: Refusal,
        ask: impl FnOnce(&mut ArenaMemoryProvider) -> T,
    ) -> io::Result<T> {
        // The start of the compiler and the first translation finish one time each.
        let is_refused = self.refusal == Some(refusal) && self.finished >= 2;
        let host = &mut self.host;
        let answer = catch_unwind(AssertUnwindSafe(|| {
            assert!(!is_refused, "a part of the test");
            ask(host)
        }));
        answer.map_err(|_| io::Error::other("the host refuses executable memory"))
    }
}

impl JITMemoryProvider for Arena {
    fn allocate(&mut self, size: usize, align: u64, kind: JITMemoryKind) -> io::Result<*mut u8> {
        self.ask(Refusal::Memory, |host| host.allocate(size, align, kind))?
    }

    unsafe fn free_memory(&mut self) {
        // SAFETY: the caller makes the same promise: nothing uses the code after this.
        unsafe { self.host.free_memory() };
    }

    fn finalize(&mut self, branch_protection: BranchProtection) -> ModuleResult<()> {
        let answer = self.ask(Refusal::ExecutableCode, |host| {
            JITMemoryProvider::finalize(host, branch_protection).map_err(Box::new)
        });
        self.finished += 1;
        let result = answer.map_err(|err| ModuleError::Allocation { err })?;
        result.map_err(|error| *error)
    }
}
